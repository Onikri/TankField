//! Absolute-address reads and copy-on-write state for a Base98785 HSNP1 step image.

use std::{
    collections::{HashMap, HashSet},
    fs::File,
    io::{self, Read, Seek, SeekFrom},
    path::Path,
};

use crate::effect_classes::LAUNCH_KIND;
use crate::grid_element::{grid_element, ElementHost};
use crate::random::{EngineRandom, RandomTable, TABLE_LEN, TABLE_RVA_98785};
use crate::sync_checksum::crc_bytes;
use crate::unit_grid::GridElement;
use crate::unit_pass::{unit_address, NO_UNIT};
use crate::unit_timer::{timer_pick, TimerHost};

#[path = "memory_host_grid.rs"]
mod grid;
#[path = "memory_host_step.rs"]
mod step;
#[cfg(test)]
#[path = "memory_host_trace.rs"]
mod trace_check;
pub use grid::GridHost;
pub use step::{run_step_in_memory, StepServices};

const PAGE_SIZE: usize = 0x1000;
const PAGE_MASK: u64 = PAGE_SIZE as u64 - 1;
type Page = [u8; PAGE_SIZE];

#[derive(Default)]
struct PendingWrites {
    pages: HashMap<u64, Option<Box<Page>>>,
    scratch: Vec<u64>,
}

#[derive(Debug)]
struct Region {
    address: u64,
    end: u64,
    file_offset: u64,
}

/// The image file is immutable. Clean pages are loaded on demand, while writes live in a separate overlay.
pub struct Image {
    file: File,
    base: u64,
    game_time: u32,
    regions: Vec<Region>,
    pages: HashMap<u64, Box<Page>>,
    modified: HashMap<u64, Box<Page>>,
    scratch: HashSet<u64>,
    pending: Option<PendingWrites>,
}

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

impl Image {
    pub fn open(path: impl AsRef<Path>) -> io::Result<Self> {
        let mut file = File::open(path)?;
        let length = file.metadata()?.len();
        let mut header = [0; 24];
        file.read_exact(&mut header)?;
        if &header[..8] != b"HSNP1\0\0\0" {
            return Err(invalid("expected an HSNP1 image"));
        }
        let base = u64::from_le_bytes(header[8..16].try_into().unwrap());
        if base.checked_add(u64::from(u32::MAX)).is_none() {
            return Err(invalid("HSNP1 image base overflows the RVA range"));
        }
        let game_time = u32::from_le_bytes(header[16..20].try_into().unwrap());
        let count = u32::from_le_bytes(header[20..24].try_into().unwrap());
        if u64::from(count) > (length - 24) / 32 {
            return Err(invalid("invalid HSNP1 region count"));
        }

        let mut regions = Vec::new();
        let mut pos = 24;
        for _ in 0..count {
            let mut row = [0; 32];
            file.seek(SeekFrom::Start(pos))?;
            file.read_exact(&mut row)?;
            let address = u64::from_le_bytes(row[8..16].try_into().unwrap());
            let size = u64::from_le_bytes(row[16..24].try_into().unwrap());
            if address & PAGE_MASK != 0 || size == 0 || size & PAGE_MASK != 0 {
                return Err(invalid(format!(
                    "invalid HSNP1 region at {address:#x} ({size:#x} bytes)"
                )));
            }
            let end = address
                .checked_add(size)
                .ok_or_else(|| invalid("HSNP1 address overflow"))?;
            let file_offset = pos + 32;
            pos = file_offset
                .checked_add(size)
                .ok_or_else(|| invalid("HSNP1 size overflow"))?;
            if pos > length {
                return Err(invalid(format!("truncated HSNP1 region at {address:#x}")));
            }
            regions.push(Region {
                address,
                end,
                file_offset,
            });
        }
        regions.sort_unstable_by_key(|r| r.address);
        if regions.windows(2).any(|r| r[0].end > r[1].address) {
            return Err(invalid("overlapping HSNP1 regions"));
        }
        Ok(Self {
            file,
            base,
            game_time,
            regions,
            pages: HashMap::new(),
            modified: HashMap::new(),
            scratch: HashSet::new(),
            pending: None,
        })
    }

    pub fn base(&self) -> u64 {
        self.base
    }

    pub fn game_time(&self) -> u32 {
        self.game_time
    }

    pub fn address(&self, rva: u32) -> u64 {
        self.base + u64::from(rva)
    }

    pub fn rva(&self, address: u64) -> Option<u32> {
        u32::try_from(address.checked_sub(self.base)?).ok()
    }

    fn region(&self, address: u64) -> Option<&Region> {
        let index = self.regions.partition_point(|r| r.address <= address);
        self.regions
            .get(index.checked_sub(1)?)
            .filter(|r| address < r.end)
    }

    pub fn contains(&self, address: u64) -> bool {
        self.region(address).is_some() || self.scratch.contains(&(address & !PAGE_MASK))
    }

    /// Declare pages for stack locals supplied by the caller when they are outside the saved game mappings.
    pub fn map_scratch(&mut self, address: u64, size: usize) -> io::Result<()> {
        if size == 0 {
            return Ok(());
        }
        let end = address
            .checked_add(size as u64 - 1)
            .ok_or_else(|| invalid("scratch address overflow"))?;
        for page in ((address & !PAGE_MASK)..=end).step_by(PAGE_SIZE) {
            if self.region(page).is_none() && self.scratch.insert(page) {
                if let Some(pending) = &mut self.pending {
                    pending.scratch.push(page);
                }
            }
        }
        Ok(())
    }

    fn backing_page(&mut self, address: u64) -> io::Result<&Page> {
        if !self.pages.contains_key(&address) {
            let mut page = Box::new([0; PAGE_SIZE]);
            if let Some(region) = self.region(address) {
                let offset = region.file_offset + address - region.address;
                self.file.seek(SeekFrom::Start(offset))?;
                self.file.read_exact(page.as_mut())?;
            } else if !self.scratch.contains(&address) {
                return Err(invalid(format!(
                    "address {address:#x} is outside the image"
                )));
            }
            self.pages.insert(address, page);
        }
        Ok(&self.pages[&address])
    }

    pub fn read<const N: usize>(&mut self, address: u64) -> io::Result<[u8; N]> {
        let mut bytes = [0; N];
        self.read_into(address, &mut bytes)?;
        Ok(bytes)
    }

    pub fn read_into(&mut self, mut address: u64, mut bytes: &mut [u8]) -> io::Result<()> {
        address
            .checked_add(bytes.len() as u64)
            .ok_or_else(|| invalid("read address overflow"))?;
        while !bytes.is_empty() {
            let page_address = address & !PAGE_MASK;
            let offset = (address & PAGE_MASK) as usize;
            let count = bytes.len().min(PAGE_SIZE - offset);
            let page = if self.modified.contains_key(&page_address) {
                &self.modified[&page_address]
            } else {
                self.backing_page(page_address)?
            };
            bytes[..count].copy_from_slice(&page[offset..offset + count]);
            address += count as u64;
            bytes = &mut bytes[count..];
        }
        Ok(())
    }

    pub fn write(&mut self, mut address: u64, mut bytes: &[u8]) -> io::Result<()> {
        let end = address
            .checked_add(bytes.len() as u64)
            .ok_or_else(|| invalid("write address overflow"))?;
        // Load all backing pages first, so an unmapped tail cannot leave a partial write in the overlay.
        if !bytes.is_empty() {
            for page_address in ((address & !PAGE_MASK)..end).step_by(PAGE_SIZE) {
                self.backing_page(page_address)?;
            }
        }
        while !bytes.is_empty() {
            let page_address = address & !PAGE_MASK;
            let offset = (address & PAGE_MASK) as usize;
            let count = bytes.len().min(PAGE_SIZE - offset);
            if let Some(pending) = &mut self.pending {
                pending
                    .pages
                    .entry(page_address)
                    .or_insert_with(|| self.modified.get(&page_address).cloned());
            }
            let page = self
                .modified
                .entry(page_address)
                .or_insert_with(|| self.pages[&page_address].clone());
            page[offset..offset + count].copy_from_slice(&bytes[..count]);
            address += count as u64;
            bytes = &bytes[count..];
        }
        Ok(())
    }

    pub fn read_u32(&mut self, address: u64) -> io::Result<u32> {
        self.read(address).map(u32::from_le_bytes)
    }

    pub fn read_u64(&mut self, address: u64) -> io::Result<u64> {
        self.read(address).map(u64::from_le_bytes)
    }

    pub fn write_u32(&mut self, address: u64, value: u32) -> io::Result<()> {
        self.write(address, &value.to_le_bytes())
    }

    fn with_step_writes<T>(
        &mut self,
        run: impl FnOnce(&mut Self) -> io::Result<T>,
    ) -> io::Result<T> {
        if self.pending.is_some() {
            return Err(invalid("nested simulation step"));
        }
        self.pending = Some(PendingWrites::default());
        let result = run(self);
        let pending = self.pending.take().unwrap();
        if result.is_err() {
            for (address, previous) in pending.pages {
                if let Some(previous) = previous {
                    self.modified.insert(address, previous);
                } else {
                    self.modified.remove(&address);
                }
            }
            for address in pending.scratch {
                self.scratch.remove(&address);
                self.pages.remove(&address);
            }
        }
        result
    }
}

// [сессия sim-host, 2026-12-04] Variant 14 uses the same lookup table and key for
// point decoding (0x316030) and player-pointer decoding (0x31ba10).
fn codec_word(image: &mut Image, index: u32) -> io::Result<u32> {
    image.read_u32(image.address(0x32c1c90 + (index & 0xfff) * 4))
}

fn codec_key(image: &mut Image) -> io::Result<u32> {
    let address = image.read_u64(image.address(0x3388ae0))?;
    image.read_u32(address)
}

fn interleave_codec_words(even: u32, odd: u32) -> [u32; 2] {
    let mask = 0x5555_5555;
    [(even & mask) | (odd & !mask), (odd & mask) | (even & !mask)]
}

/// The gameplay result of the variant-14 point decoder (0x316030).
pub fn decode_point_in_memory(image: &mut Image, out: u64, point: u64) -> io::Result<()> {
    let a = image.read_u32(point)?;
    let b = image.read_u32(point + 4)?;
    let key = codec_key(image)?;
    let b = !b.wrapping_sub(codec_word(image, (!a).wrapping_sub(a >> 12))?) ^ key;
    let a = a.wrapping_add(codec_word(image, b.wrapping_add(b >> 12))?);
    let [x, y] = interleave_codec_words(b, a);
    image.write(out, &(u64::from(x) | u64::from(y) << 32).to_le_bytes())?;
    // Keep the call counter. The client also checks caller integrity on selected counts.
    let count = image.address(0x3388a70);
    let next = image.read_u32(count)?.wrapping_add(1);
    image.write_u32(count, next)
}

fn clock_parent(image: &mut Image, player: u8) -> io::Result<u64> {
    if player >= 16 {
        return Ok(0);
    }
    let variant = image.read_u32(image.address(0x3366118))?;
    if variant != 14 {
        return Err(invalid(format!(
            "unsupported player pointer codec variant {variant}"
        )));
    }
    // 0x9d4d50, with its second argument null: decode the address of the table
    // pointer, then decode the selected encoded entry via 0x31ba10.
    let lo = image
        .read_u32(image.address(0x35c8cb0))?
        .wrapping_sub(image.read_u32(image.address(0x32c1ed0))?);
    let hi = image
        .read_u32(image.address(0x35c8cb4))?
        .wrapping_sub(image.read_u32(image.address(0x32c4cf4))?);
    let entry = image.read_u64(u64::from(lo) | u64::from(hi) << 32)? + u64::from(player) * 8;
    let a = image.read_u32(entry)?;
    let b = image.read_u32(entry + 4)?;
    let b = b.wrapping_add(codec_word(image, a.wrapping_add(a >> 12))?) ^ codec_key(image)?;
    let a = a.wrapping_add(codec_word(image, b.wrapping_sub(b >> 12))?);
    let [lo, hi] = interleave_codec_words(b, a);
    Ok(u64::from(lo) | u64::from(hi) << 32)
}

fn game_object_address(image: &mut Image) -> io::Result<u64> {
    // Pointer decode shared by 0x9884a0 and 0x986800.
    let lo =
        image.read_u32(image.address(0x34f01c0))? ^ image.read_u32(image.address(0x32c4880))?;
    let hi = image
        .read_u32(image.address(0x34f01c4))?
        .wrapping_add(0x6d6afafc)
        .wrapping_add(image.read_u32(image.address(0x32c2130))?);
    Ok(u64::from(lo) | u64::from(hi) << 32)
}

fn unit_address_in_memory(image: &mut Image, index: u16) -> io::Result<Option<u64>> {
    if index == NO_UNIT {
        return Ok(None);
    }
    let entry = image.address(0x34f02c8 + (u32::from(index) >> 4) * 8);
    let lo = image.read_u32(entry)?;
    let hi = image.read_u32(entry + 4)?;
    let xor_key = image.read_u32(image.address(0x32c38b4))?;
    let add_key = image.read_u32(image.address(0x32c55d0))?;
    Ok(unit_address(lo, hi, xor_key, add_key, index))
}

/// Resolve a tagged unit handle as in 0x64bfe0, including the generation check on the slot.
pub fn resolve_unit_handle(image: &mut Image, tag: u32) -> io::Result<Option<u64>> {
    if tag == 0 || tag == u32::MAX {
        return Ok(None);
    }
    let index = tag >> 22;
    if index >= image.read_u32(image.address(0x34f02c4))? {
        return Ok(None);
    }
    let address = unit_address_in_memory(image, index as u16)?
        .expect("unit tags contain at most 14 bits of index");
    Ok((image.read_u32(address + 0x10)? == tag).then_some(address))
}

/// Compute the step time of 0xb17a60, following player scales back to the game clock.
pub fn clock_in_memory(image: &mut Image, mut clock: u64, out: u64) -> io::Result<u64> {
    let mut scales = Vec::new();
    let mut visited = HashSet::new();
    let player_clocks = image.read::<1>(image.address(0x35c8cd9))?[0] != 0;
    loop {
        if !visited.insert(clock) {
            return Err(invalid("cyclic player clock"));
        }
        scales.push(image.read_u32(clock)? as i32);
        if !player_clocks {
            break;
        }
        let player = image.read::<1>(clock + 4)?[0];
        let parent = clock_parent(image, player)?;
        if parent == 0 {
            break;
        }
        clock = parent + 0x198;
    }
    let game = game_object_address(image)?;
    let mut step = image.read_u32(game + 0xa0)? as i32;
    for scale in scales.into_iter().rev() {
        step = (((i64::from(step) * i64::from(scale)) >> 12) as i32).max(0);
    }
    image.write_u32(out, step as u32)?;
    Ok(out)
}

/// Stream lookup and draws operating directly on the game's generator state.
pub struct RandomHost {
    table: RandomTable,
}

impl RandomHost {
    pub const BLOCK_RVA: u32 = 0x37613d0;
    pub const BLOCK_SIZE: usize = 0xf8;

    pub fn new(image: &mut Image) -> io::Result<Self> {
        // 0x1f1cf5b (lea r15, [rip + ...]); four dword lookups at 0x1f1cfb8..0x1f1d00b.
        let table = image.read::<{ TABLE_LEN * 4 }>(image.address(TABLE_RVA_98785))?;
        let words = std::array::from_fn(|i| {
            u32::from_le_bytes(table[i * 4..i * 4 + 4].try_into().unwrap())
        });
        Ok(Self {
            table: RandomTable::from_words(words),
        })
    }

    /// `0xb61e60`, with the original pointer arithmetic on the selected array.
    pub fn stream(&self, image: &mut Image, index: u32) -> io::Result<u64> {
        // 0xb61e60 compares [37613d4]; 0xb61e67 / 0xb61e78 take the two array addresses.
        let bank = if image.read_u32(image.address(0x37613d4))? == 0 {
            0x37613d8
        } else {
            0x3761450
        };
        // 0xb61e6e..0xb61e86 zero-extend the index and add index * 8.
        Ok(image.address(bank) + u64::from(index) * 8)
    }

    /// `0x1f1cf40`.
    pub fn step(&self, image: &mut Image, stream: u64) -> io::Result<u32> {
        // 0x1f1cf62 reads the accumulator at +0; 0x1f1cf58 reads the packed indices at +4.
        let bytes = image.read::<8>(stream)?;
        let mut state = EngineRandom {
            acc: u32::from_le_bytes(bytes[..4].try_into().unwrap()),
            packed: u32::from_le_bytes(bytes[4..].try_into().unwrap()),
        };
        let draw = state.next(&self.table);
        // 0x1f1d017 and 0x1f1d01a write the updated dwords.
        let mut bytes = [0; 8];
        bytes[..4].copy_from_slice(&state.acc.to_le_bytes());
        bytes[4..].copy_from_slice(&state.packed.to_le_bytes());
        image.write(stream, &bytes)?;
        Ok(draw)
    }

    /// `0x1f1d4e0`. The callee writes through the first argument and returns that pointer.
    pub fn fixed(
        &self,
        image: &mut Image,
        out: u64,
        min: i32,
        max: i32,
        stream: u64,
    ) -> io::Result<u64> {
        image.read::<4>(out)?;
        let draw = self.step(image, stream)?;
        let result = crate::random::fixed_from_draw(draw, min, max);
        // 0x1f1d518 stores a dword to the saved first argument, 0x1f1d51a returns its pointer.
        image.write_u32(out, result as u32)?;
        Ok(out)
    }
}

/// Run 0x978e70 using an engine stack address and the four Win64 arguments.
///
/// The callback observes the calls as (return RVA, target RVA, arguments).
/// The caller supplies mapped arguments and scratch memory for its output.
pub fn timer_pick_in_memory(
    image: &mut Image,
    random: &RandomHost,
    entry_rsp: u64,
    [config, clock, timer, out]: [u64; 4],
    dispatch: impl FnMut(&mut Image, u32, u32, &[u64]),
) -> bool {
    // Both branches use [rsp+0x40] (0x978eac / 0x978ed6), after three pushes and sub rsp, 0x20.
    let local = entry_rsp
        .checked_add(8)
        .expect("timer frame address overflow");
    image
        .map_scratch(local, 4)
        .expect("timer frame is addressable");
    let mut host = TimerMemory {
        image,
        random,
        local,
        clock_called: false,
        dispatch,
    };
    timer_pick(&mut host, config, clock, timer, out)
}

struct TimerMemory<'a, F> {
    image: &'a mut Image,
    random: &'a RandomHost,
    local: u64,
    clock_called: bool,
    dispatch: F,
}

impl<F: FnMut(&mut Image, u32, u32, &[u64])> TimerHost for TimerMemory<'_, F> {
    fn read_u8(&mut self, at: u64) -> u8 {
        self.image.read::<1>(at).expect("mapped timer byte")[0]
    }

    fn read_u32(&mut self, at: u64) -> u32 {
        self.image.read_u32(at).expect("mapped timer word")
    }

    fn write_u32(&mut self, at: u64, value: u32) {
        self.image
            .write_u32(at, value)
            .expect("mapped timer output");
    }

    fn local(&mut self, bytes: u32) -> u64 {
        assert_eq!(bytes, 4);
        self.local
    }

    fn fb61e60(&mut self, stream: u32) -> u64 {
        let site = if self.clock_called {
            0x978f0f
        } else {
            0x978ea9
        };
        (self.dispatch)(self.image, site, 0xb61e60, &[u64::from(stream)]);
        self.random
            .stream(self.image, stream)
            .expect("mapped stream table")
    }

    fn f1f1d4e0(&mut self, out: u64, min: u32, max: u32, stream: u64) -> u64 {
        (self.dispatch)(
            self.image,
            0x978ebb,
            0x1f1d4e0,
            &[out, u64::from(min), u64::from(max), stream],
        );
        self.random
            .fixed(self.image, out, min as i32, max as i32, stream)
            .expect("mapped fixed draw")
    }

    fn f1f1cf40(&mut self, stream: u64) -> u32 {
        (self.dispatch)(self.image, 0x978f17, 0x1f1cf40, &[stream]);
        self.random.step(self.image, stream).expect("mapped stream")
    }

    fn fb17a60(&mut self, clock: u64, out: u64) -> u64 {
        self.clock_called = true;
        let result = clock_in_memory(self.image, clock, out).expect("mapped timer clock");
        (self.dispatch)(self.image, 0x978ee3, 0xb17a60, &[clock, out]);
        result
    }
}

/// Run 0x9a8520 on the image. Variant 14 runs from memory before calling the observer.
/// The callback supplies the result for other variants. The caller maps the output element.
pub fn grid_element_in_memory(
    image: &mut Image,
    entry_rsp: u64,
    out: u64,
    unit: u64,
    decode: impl FnMut(&mut Image, u32, u32, u64, u64),
) -> GridElement {
    // The jump table's branches use [rsp+0x30] after push rdi and sub rsp, 0x20.
    let local = entry_rsp
        .checked_add(8)
        .expect("element frame address overflow");
    image
        .map_scratch(local, 8)
        .expect("element frame is addressable");
    grid_element(
        &mut GridMemory {
            image,
            local,
            decode,
        },
        out,
        unit,
    )
}

/// 0x9a89c0 mixes one element into the CRC word passed in the second argument.
pub fn mix_grid_element_crc(image: &mut Image, element: u64, crc: u64) -> io::Result<u32> {
    // 0x9a89ca reads the CRC dword; 0x9a89d4, 0x9a8a21, 0x9a8a53 and 0x9a8a7f read the element.
    let element = image.read::<12>(element)?;
    let mixed = crc_bytes(image.read_u32(crc)?, &element);
    // 0x9a8ac6 stores the last of the intermediate CRCs.
    image.write_u32(crc, mixed)?;
    Ok(mixed)
}

struct GridMemory<'a, F> {
    image: &'a mut Image,
    local: u64,
    decode: F,
}

impl<F: FnMut(&mut Image, u32, u32, u64, u64)> ElementHost for GridMemory<'_, F> {
    fn read_u8(&mut self, at: u64) -> u8 {
        self.image.read::<1>(at).expect("mapped element byte")[0]
    }

    fn read_u32(&mut self, at: u64) -> u32 {
        self.image.read_u32(at).expect("mapped element word")
    }

    fn read_u64(&mut self, at: u64) -> u64 {
        u64::from_le_bytes(self.image.read(at).expect("mapped element pointer"))
    }

    fn write_u16(&mut self, at: u64, value: u16) {
        self.image
            .write(at, &value.to_le_bytes())
            .expect("mapped element coordinate");
    }

    fn write_u32(&mut self, at: u64, value: u32) {
        self.image
            .write_u32(at, value)
            .expect("mapped element word");
    }

    fn local(&mut self, bytes: u32) -> u64 {
        assert_eq!(bytes, 8);
        self.local
    }

    fn global(&mut self, rva: u32) -> u64 {
        self.image.address(rva)
    }

    fn launch_kind(&mut self, function: u32, out: u64, at: u64) {
        // The call sites in the jump table of 0x9a8520 (0x9a87a4).
        const RETURNS: [u32; 16] = [
            0x9a8572, 0x9a8581, 0x9a8590, 0x9a859f, 0x9a85ae, 0x9a85bd, 0x9a85c9, 0x9a85d5,
            0x9a85e1, 0x9a85ed, 0x9a85f9, 0x9a8605, 0x9a8611, 0x9a861d, 0x9a8629, 0x9a8635,
        ];
        let variant = LAUNCH_KIND
            .iter()
            .position(|&target| target == function)
            .unwrap();
        if function == 0x316030 {
            decode_point_in_memory(self.image, out, at).expect("mapped encoded point");
        }
        (self.decode)(self.image, RETURNS[variant], function, out, at);
    }
}

// SPDX-License-Identifier: CPAL-1.0
// The contents of this file are subject to the Common Public Attribution License Version 1.0 (the
// "License"); you may not use this file except in compliance with the License. You may obtain a
// copy of the License at https://github.com/Onikri/TankField/blob/main/LICENSE. The License is
// based on the Mozilla Public License Version 1.1 but Sections 14 and 15 have been added to cover
// use of software over a computer network and provide for limited attribution for the Original
// Developer. In addition, Exhibit A has been modified to be consistent with Exhibit B.
// Software distributed under the License is distributed on an "AS IS" basis, WITHOUT WARRANTY OF
// ANY KIND, either express or implied. See the License for the specific language governing rights
// and limitations under the License.
// The Original Code is Tank Field (the original project code by Onikri).
// The Initial Developer of the Original Code is Onikri.
// All portions of the code written by Onikri are Copyright (c) 2026-2027 Onikri.
// All Rights Reserved.
