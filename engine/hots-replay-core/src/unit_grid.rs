//! Unit spatial grid, its running CRC and the per-frame unit list relink (Base98785).
//!
//! [сессия sim-host, 2026-12-03] Transcribed from the machine code of the process image
//! (`big_98785_04/image_r0`, `decomp/scripts/dis_func.py`) and checked on 599 consecutive frames of the
//! original simulation (`snapshot_host.py --sync-records --sync-units`, snapshot_06): grid state, handles,
//! CRC, list order and RNG stream 12 equal the game's after every frame. Saved sample:
//! `testdata/grid_98785_snapshot06.txt` (`decomp/scripts/grid_fixture.py`).
//!
//! Why it matters for `replay.sync`: the game object word `+0xc` hashed into every sync record (`0x985a40`)
//! is `!crc` of this grid (setter `0x986800`, called at the end of the unit tick `0x999550`, `0x99a094`).
//!
//! Game data:
//! - cell heads `u16[128 * 128]` at `0x35a2100` (cell = `y << 7 | x`, [`NONE`] = empty);
//! - buckets of 64 bytes at `0x35b2140` = `{u16 next, u16 count, u32 entries[15]}`; bucket counter
//!   `[0x35aa104]`, high mark `[0x35aa108]`, free list head `[0x35aa10c]`, deferred mode `[0x35aa110]`;
//! - enabled `[0x35b2124]`, largest radius `[0x35b2128]`;
//! - units with radius over [`BIG_RADIUS`]: 12-byte elements, count `[0x2f3d5b8]`, array `[0x2f3d5c8]`;
//! - running CRC `[0x2f3d5b4]` (raw register, no final inversion);
//! - unit handle `unit+0x2b4`: small `slot << 17 | cell << 2 | 1` (slot = bucket ordinal * 15 + position),
//!   big `index << 17 | 0x10003`.
//!
//! Order of grid operations inside one frame (each step checked on the sample):
//! 1. units removed this frame: [`UnitGrid::remove_unit`] (`0x9a9620`), in list order;
//! 2. units created this frame: [`UnitGrid::insert_unit`] (`0x9a8fa0`) in creation order, and each is pushed to
//!    the front of the unit list (`0x990900`);
//! 3. owner changes (`0x9bbf40` writes `unit+0x44`, element bits 14..17) move the unit at once
//!    ([`UnitGrid::move_unit`], `0x9aa2c0` at `0x9bc3fc`), in gameplay order;
//! 4. the unit tick pass (`0x999550` → `0x999fa4`) moves every unit in list order;
//! 5. after the gameplay draws of RNG stream 12, the list relink `0x99a190` ([`UnitList::relink`]).

use crate::random::{EngineRandom, RandomTable};
use crate::sync_checksum::{crc_bytes, crc_words};

/// "No bucket" in cell heads and bucket links.
pub const NONE: u16 = 0x3ff;
/// Units with a larger radius live in the big list, not in cells (`0x9a8e80`).
pub const BIG_RADIUS: u32 = 0x3c00;
/// 128 x 128 cells.
pub const CELLS: usize = 0x4000;
/// Entries per bucket.
pub const BUCKET_ENTRIES: usize = 15;
/// RNG stream drawn by the list relink (`0x99a305`: `0xb61e60(0xc)`).
pub const RELINK_STREAM: usize = 12;
/// Unit indices are 14 bits (`tag >> 22`, element word 0 `& 0x3fff`).
pub const UNIT_INDICES: usize = 0x4000;
/// `[0x2f3d59c]` and `[0x2f3d5d4]` (0x16b000 in the process image): below it a circle search tests element
/// distances ([`CircleSearch::rejects`], `0x7670` cell walk) and the exact unit distance (`0x995260`);
/// `UnitGroupSearch` clamps its radius to it (`0x20ca716`).
pub const SEARCH_LIMIT: i32 = 0x16b000;

/// Grid element (`0x9a8520`): word 0 = unit index `tag >> 22` | packed sub-cell position, owner `unit+0x44`
/// (bits 14..17), radius class and flags; `x`, `y` = cell; `radius`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GridElement {
    pub w0: u32,
    pub x: u16,
    pub y: u16,
    pub radius: u32,
}

impl GridElement {
    pub fn from_bytes(b: [u8; 12]) -> Self {
        Self {
            w0: u32::from_le_bytes([b[0], b[1], b[2], b[3]]),
            x: u16::from_le_bytes([b[4], b[5]]),
            y: u16::from_le_bytes([b[6], b[7]]),
            radius: u32::from_le_bytes([b[8], b[9], b[10], b[11]]),
        }
    }

    pub fn to_bytes(self) -> [u8; 12] {
        let mut b = [0u8; 12];
        b[0..4].copy_from_slice(&self.w0.to_le_bytes());
        b[4..6].copy_from_slice(&self.x.to_le_bytes());
        b[6..8].copy_from_slice(&self.y.to_le_bytes());
        b[8..12].copy_from_slice(&self.radius.to_le_bytes());
        b
    }

    /// Unit index an entry belongs to (`0x9a9810`: `entry & 0x3fff`, `0x3ff` = none).
    pub fn unit_index(self) -> u16 {
        (self.w0 & 0x3fff) as u16
    }

    fn cell(self) -> usize {
        (usize::from(self.y) << 7) + usize::from(self.x)
    }
}

/// `0x9a89c0`: word 0, u16 x, u16 y, word radius — the element's 12 bytes in order.
fn mix(crc: u32, e: GridElement) -> u32 {
    crc_bytes(crc, &e.to_bytes())
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Bucket {
    pub next: u16,
    pub count: u16,
    pub entries: [u32; BUCKET_ENTRIES],
}

/// Where a bucket index is stored: a cell head or the `next` of a bucket.
#[derive(Clone, Copy)]
enum Link {
    Head(usize),
    Next(usize),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnitGrid {
    pub enabled: bool,
    pub max_radius: u32,
    pub counter: u16,
    pub high: u16,
    pub free: u16,
    pub deferred: u32,
    pub heads: Vec<u16>,
    pub pool: Vec<Bucket>,
    pub big: Vec<GridElement>,
    /// `[0x2f3d5b4]`, raw CRC register.
    pub crc: u32,
    /// `unit+0x2b4` by unit index; 0 = not in the grid.
    pub handles: Vec<u32>,
}

impl UnitGrid {
    pub fn new(enabled: bool) -> Self {
        Self {
            enabled,
            max_radius: 0,
            counter: 0,
            high: 0,
            free: NONE,
            deferred: 0,
            heads: vec![NONE; CELLS],
            pool: Vec::new(),
            big: Vec::new(),
            crc: !0,
            handles: vec![0; UNIT_INDICES],
        }
    }

    /// Game object word `+0xc` (`0x986800`): the inverted running CRC.
    pub fn sync_word(&self) -> u32 {
        !self.crc
    }

    /// 0x9a7b20, full-record +0x2c. Includes the running register, all cell
    /// heads and the whole allocated prefix of the pool, including free buckets.
    pub fn subsystem_crc(&self) -> u32 {
        let mut crc = crc_words(!0, &[u32::from(self.enabled), self.crc]);
        for head in &self.heads {
            crc = crc_bytes(crc, &head.to_le_bytes());
        }
        // 0x9a6ef0
        crc = crc_words(crc, &[self.big.len() as u32]);
        for &element in &self.big {
            crc = mix(crc, element);
        }
        for word in [self.counter, self.high, self.free] {
            crc = crc_bytes(crc, &word.to_le_bytes());
        }
        for bucket in &self.pool[..usize::from(self.high.min(NONE))] {
            crc = crc_bytes(crc, &bucket.next.to_le_bytes());
            crc = crc_bytes(crc, &bucket.count.to_le_bytes());
            crc = crc_words(crc, &bucket.entries); // 0x9a7230, all fifteen
        }
        !crc_words(crc, &[self.max_radius, self.deferred])
    }

    /// The order of the region query (0x9a9260 / 0x9a7980). It visits
    /// cells by row, walks each bucket chain, then visits the large elements.
    pub fn indices_in_query_order(&self) -> impl Iterator<Item = u16> + '_ {
        self.heads.iter().copied().flat_map(|head| {
            std::iter::successors((head != NONE).then_some(head), |&index| {
                let next = self.pool[usize::from(index)].next;
                (next != NONE).then_some(next)
            }).flat_map(|index| {
                let bucket = &self.pool[usize::from(index)];
                bucket.entries[..usize::from(bucket.count)].iter().map(|&word| (word & 0x3fff) as u16)
            })
        }).chain(self.big.iter().map(|element| element.unit_index()))
            .filter(|&index| index != NONE)
    }

    fn bucket(&mut self, i: u16) -> &mut Bucket {
        let i = usize::from(i);
        if self.pool.len() <= i {
            self.pool.resize(i + 1, Bucket::default());
        }
        &mut self.pool[i]
    }

    fn get(&self, link: Link) -> u16 {
        match link {
            Link::Head(c) => self.heads[c],
            Link::Next(b) => self.pool[b].next,
        }
    }

    fn set(&mut self, link: Link, v: u16) {
        match link {
            Link::Head(c) => self.heads[c] = v,
            Link::Next(b) => self.pool[b].next = v,
        }
    }

    /// `0x9a8880`: first bucket of the cell chain with room, else a free or new bucket at the chain end.
    fn cell_insert(&mut self, e: GridElement) -> u32 {
        let cell = e.cell();
        let mut link = Link::Head(cell);
        let mut at = self.heads[cell];
        let mut ordinal = 0u32;
        while at != NONE {
            if usize::from(self.bucket(at).count) < BUCKET_ENTRIES {
                break;
            }
            link = Link::Next(usize::from(at));
            at = self.pool[usize::from(at)].next;
            ordinal += 1;
        }
        if at == NONE {
            if self.free == NONE {
                at = self.counter;
                self.counter = self.counter.wrapping_add(1);
                self.high = self.high.max(self.counter);
            } else {
                at = self.free;
                self.free = self.bucket(at).next;
            }
            self.bucket(at).next = NONE;
            self.set(link, at);
        }
        let b = self.bucket(at);
        let pos = u32::from(b.count);
        b.count += 1;
        b.entries[pos as usize] = e.w0;
        (((ordinal * BUCKET_ENTRIES as u32 + pos) << 17) & 0x7ffe_0000) | ((cell as u32 & 0x7fff) << 2) | 1
    }

    /// `0x9a9810`: the chain's last entry fills the hole (its unit's handle is rewritten); an emptied last
    /// bucket goes to the free list.
    fn cell_remove(&mut self, cell: usize, slot: u32) {
        let (ordinal, pos) = (slot / BUCKET_ENTRIES as u32, (slot % BUCKET_ENTRIES as u32) as usize);
        let mut link = Link::Head(cell);
        for _ in 0..ordinal {
            link = Link::Next(usize::from(self.get(link)));
        }
        let target = usize::from(self.get(link));
        let mut last = target;
        while self.pool[last].next != NONE {
            link = Link::Next(last);
            last = usize::from(self.pool[last].next);
        }
        let last_pos = usize::from(self.pool[last].count) - 1;
        if !(last == target && last_pos == pos) {
            let moved = self.pool[last].entries[last_pos];
            if moved & 0x3fff != u32::from(NONE) {
                self.handles[(moved & 0x3fff) as usize] = ((slot & 0x3fff) << 17) | ((cell as u32 & 0x7fff) << 2) | 1;
            }
            self.pool[target].entries[pos] = moved;
        }
        self.pool[last].entries[last_pos] = 0;
        self.pool[last].count -= 1;
        if self.pool[last].count == 0 {
            let emptied = self.get(link);
            self.pool[usize::from(emptied)] = Bucket { next: self.free, ..Bucket::default() };
            self.free = emptied;
            self.set(link, NONE);
        }
    }

    /// `0x9a9710`: the last big element fills the hole.
    fn big_remove(&mut self, index: usize) {
        let n = self.big.len();
        if index + 1 < n {
            let moved = self.big[n - 1];
            self.big[index] = moved;
            self.handles[usize::from(moved.unit_index())] = ((index as u32 & 0x3fff) << 17) | 0x10003;
        }
        self.big.pop();
    }

    /// `0x9a8e80`.
    fn insert(&mut self, e: GridElement) -> u32 {
        if !self.enabled {
            return 0;
        }
        if e.radius > BIG_RADIUS {
            let index = self.big.len() as u32;
            self.big.push(e);
            return ((index & 0x3fff) << 17) | 0x10003;
        }
        self.max_radius = self.max_radius.max(e.radius);
        // Deferred mode ([0x35aa110] != 0) takes another path; it is 0 in every frame sampled so far.
        assert_eq!(self.deferred, 0, "deferred grid mode is not transcribed");
        self.cell_insert(e)
    }

    /// `0x9a95c0` body.
    fn remove(&mut self, handle: u32) {
        if !self.enabled || handle == 0 {
            return;
        }
        let (cell, slot) = (((handle >> 2) & 0x7fff) as usize, (handle >> 17) & 0x3fff);
        if handle & 2 != 0 {
            self.big_remove(slot as usize);
        } else {
            self.cell_remove(cell, slot);
        }
    }

    /// `0x9aa0c0`: same cell (or big stays big) rewrites in place, otherwise remove and insert.
    fn update(&mut self, handle: u32, e: GridElement) -> u32 {
        if !self.enabled || handle == 0 {
            return 0;
        }
        let cell = ((handle >> 2) & 0x7fff) as usize;
        let slot = (handle >> 17) & 0x3fff;
        if cell == CELLS {
            if handle & 2 != 0 && e.radius > BIG_RADIUS {
                self.big[slot as usize] = e;
                return handle;
            }
        } else if e.radius <= BIG_RADIUS && e.cell() == cell {
            self.max_radius = self.max_radius.max(e.radius);
            let mut b = self.heads[cell];
            for _ in 0..slot / BUCKET_ENTRIES as u32 {
                b = self.pool[usize::from(b)].next;
            }
            self.pool[usize::from(b)].entries[(slot % BUCKET_ENTRIES as u32) as usize] = e.w0;
            return handle;
        }
        self.remove(handle);
        self.insert(e)
    }

    /// `0x9a8fa0`: crc = W(mix(crc, e), new handle).
    pub fn insert_unit(&mut self, index: u16, e: GridElement) {
        let handle = self.insert(e);
        self.crc = crc_words(mix(self.crc, e), &[handle]);
        self.handles[usize::from(index)] = handle;
    }

    /// `0x9aa2c0`: crc = W(W(mix(crc, e), old), new).
    pub fn move_unit(&mut self, index: u16, e: GridElement) {
        let old = self.handles[usize::from(index)];
        let new = self.update(old, e);
        self.crc = crc_words(mix(self.crc, e), &[old, new]);
        self.handles[usize::from(index)] = new;
    }

    /// `0x9a9620`: crc = W(crc, old), then removal; the handle becomes 0.
    pub fn remove_unit(&mut self, index: u16) {
        let old = self.handles[usize::from(index)];
        self.crc = crc_words(self.crc, &[old]);
        self.remove(old);
        self.handles[usize::from(index)] = 0;
    }

    /// The grid elements a circle search ([`CircleSearch`]) visits, in its order, each passing
    /// [`CircleSearch::rejects`] on the stored entry: `0x9a8b10` (the box), `0x9a9170` / `0x9a9260` (cells,
    /// bucket chains, entries `index != 0x3ff`; a cell entry is tested as `{w0, cell x, cell y, radius
    /// class << 10}`), `0x9a7670` (`reach < limit`: next non-empty cell whose centre is within `reach_sq`, a
    /// cell right of the centre that is not ends its row) or `0x9a7980` (any non-empty cell), then
    /// `0x9a91e0` (the big elements, count `[0x2f3d5b8] - [0x35aa100]`; `[0x35aa100]` grows only in
    /// deferred mode, which this grid never enters). `map_size` is `0x97ac40()`: the map object's `+0xc8`.
    pub fn circle_candidates(&self, search: &CircleSearch, map_size: [i32; 2], limit: i32) -> Vec<GridElement> {
        let [cx, cy] = search.center;
        // 0x9a84f0..0x9a8508: the box is the centre +- ([0x35b2128] + reach).
        let half = (self.max_radius as i32).wrapping_add(search.reach);
        let bounds = [cx.wrapping_sub(half), cy.wrapping_sub(half), cx.wrapping_add(half), cy.wrapping_add(half)];
        self.box_candidates(search, bounds, map_size, limit)
    }

    /// A rectangle search (`0x9a8370(search, &min, &max)`): the centre is the middle of the rectangle, `+8` and
    /// `+0xc` the limit `[0x2f3d59c]` (so every non-empty cell is visited and no distance is tested), and
    /// `0x9a8b10` gets the rectangle grown by `[0x35b2128] + 0x2d5` on every side.
    pub fn rect_search(&self, [min_x, min_y]: [i32; 2], [max_x, max_y]: [i32; 2], limit: i32) -> (CircleSearch, [i32; 4]) {
        let search = CircleSearch {
            center: [(min_x.wrapping_add(max_x)) / 2, (min_y.wrapping_add(max_y)) / 2],
            reach: limit,
            reach_sq: limit,
            owners: u32::MAX,
            flag_mask: 0x8000_0000,
            flag_value: 0,
        };
        let grow = (self.max_radius as i32).wrapping_add(0x2d5);
        let bounds = [
            min_x.wrapping_sub(grow),
            min_y.wrapping_sub(grow),
            max_x.wrapping_add(grow),
            max_y.wrapping_add(grow),
        ];
        (search, bounds)
    }

    /// The cell walk of [`Self::circle_candidates`] over an explicit box (`0x9a8b10`'s four bounds).
    pub fn box_candidates(
        &self,
        search: &CircleSearch,
        [min_x, min_y, max_x, max_y]: [i32; 4],
        map_size: [i32; 2],
        limit: i32,
    ) -> Vec<GridElement> {
        let mut out = Vec::new();
        if !self.enabled {
            return out;
        }
        let cx = search.center[0];
        let [width, height] = map_size;
        let cells = min_x <= max_x
            && min_y <= max_y
            && width >= min_x
            && height >= min_y
            && max_x >= 0
            && max_y >= 0;
        if cells {
            // 0x9a8bd0..0x9a8c47: signed halves, then the cell (>> 12); the far edge rounds up.
            let cell = |v: i32| ((v / 2) as u32 >> 12) as i32;
            let cell_up = |v: i32| (((v / 2) + 0xfff) as u32 >> 12) as i32;
            let (x0, y0) = (cell(min_x.max(0)), cell(min_y.max(0)));
            let (x1, y1) = (cell_up(max_x.min(width)), cell_up(max_y.min(height)));
            let head = |x: i32, y: i32| self.heads[((y << 7) + x) as usize];
            let (mut x, mut y) = (x0, y0);
            let mut bucket = head(x, y);
            loop {
                if bucket == NONE {
                    // 0x9a7670 / 0x9a7980: the next cell to visit.
                    loop {
                        x += 1;
                        if x >= x1 {
                            y += 1;
                            if y >= y1 {
                                break;
                            }
                            x = x0;
                        }
                        let h = head(x, y);
                        if h == NONE {
                            continue;
                        }
                        if search.reach >= limit {
                            bucket = h;
                            break;
                        }
                        let centre_x = (x << 13).wrapping_add(0x1000);
                        let dx = i64::from(centre_x.wrapping_sub(cx));
                        let dy = i64::from((y << 13).wrapping_sub(search.center[1]).wrapping_add(0x1000));
                        let d = ((dx * dx) >> 12) as i32;
                        let d = d.wrapping_add(((dy * dy) >> 12) as i32);
                        if d <= search.reach_sq {
                            bucket = h;
                            break;
                        }
                        if centre_x > cx {
                            x = x1;
                        }
                    }
                    if bucket == NONE {
                        break;
                    }
                }
                let b = &self.pool[usize::from(bucket)];
                for &entry in &b.entries[..usize::from(b.count)] {
                    if entry & 0x3fff == u32::from(NONE) {
                        continue;
                    }
                    let e = GridElement { w0: entry, x: x as u16, y: y as u16, radius: (entry >> 14) & 0x3c00 };
                    if !search.rejects(e, limit) {
                        out.push(e);
                    }
                }
                bucket = b.next;
            }
        }
        for &e in &self.big {
            if e.w0 & 0x3fff != u32::from(NONE) && !search.rejects(e, limit) {
                out.push(e);
            }
        }
        out
    }
}

/// A grid search around a point (`0x9a8450(search, &centre, radius)` and the fields a caller sets after it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CircleSearch {
    /// `+0`: the centre.
    pub center: [i32; 2],
    /// `+8`: the radius + `0x2d5`.
    pub reach: i32,
    /// `+0xc`: `(([0x35b2128] + 0x16a1 + reach)^2 >> 12)`, the cell test bound.
    pub reach_sq: i32,
    /// `+0x28`: the owners (element bits 14..17) that pass.
    pub owners: u32,
    /// `+0x2c` / `+0x30`: an element passes when `(w0 ^ value) & mask == 0`.
    pub flag_mask: u32,
    pub flag_value: u32,
}

impl CircleSearch {
    /// `0x9a8450` with `0x9a8b10`'s `+0x2c = 0x80000000`, `+0x30 = 0` (the element's bit 31 rejects); the
    /// excluded indices `+0x34..+0x40` stay `0x3ff` and `+0x44` stays 0.
    pub fn new(center: [i32; 2], radius: i32, max_radius: u32) -> Self {
        let reach = radius.wrapping_add(0x2d5);
        let r = i64::from((max_radius as i32).wrapping_add(0x16a1).wrapping_add(reach));
        Self {
            center,
            reach,
            reach_sq: ((r * r) >> 12) as i32,
            owners: u32::MAX,
            flag_mask: 0x8000_0000,
            flag_value: 0,
        }
    }

    /// `0x9a9050(search, &element)`: true = the element is rejected. The owner must be in `owners`, the flags
    /// must match, and below `limit` (`[0x2f3d59c]`) its quantised point (cell `<< 13` + sub-cell `* 0x400` +
    /// `0x200`) must be within `radius + reach` (`(dx^2 >> 12) + (dy^2 >> 12) <= (r^2 >> 12)`, 32-bit sums).
    pub fn rejects(&self, e: GridElement, limit: i32) -> bool {
        let w0 = e.w0;
        if self.owners >> ((w0 >> 14) & 0xf) & 1 == 0 || (self.flag_value ^ w0) & self.flag_mask != 0 {
            return true;
        }
        if self.reach >= limit {
            return false;
        }
        let r = i64::from((e.radius as i32).wrapping_add(self.reach));
        self.distance_key(e) > ((r * r) >> 12) as i32
    }

    /// Quantised squared distance used by the ordered search (0x9a9bd0).
    pub fn distance_key(&self, e: GridElement) -> i32 {
        let w0 = e.w0;
        let dx = (i32::from(e.x) << 13)
            .wrapping_add(((w0 >> 8) & 0x1c00) as i32)
            .wrapping_sub(self.center[0])
            .wrapping_add(0x200);
        let dy = (i32::from(e.y) << 13)
            .wrapping_add(((w0 >> 11) & 0x1c00) as i32)
            .wrapping_sub(self.center[1])
            .wrapping_add(0x200);
        let (dx, dy) = (i64::from(dx), i64::from(dy));
        (((dx * dx) >> 12) as i32).wrapping_add(((dy * dy) >> 12) as i32)
    }
}

/// The unit list (head `[0x2f3d470]`, count `[0x2f3d47c]`, links `unit+0x14` next / `unit+0x16` prev).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnitList {
    pub head: u16,
    pub count: u16,
    next: Vec<u16>,
    prev: Vec<u16>,
}

const END: u16 = 0xffff;

impl UnitList {
    pub fn new() -> Self {
        Self { head: END, count: 0, next: vec![END; UNIT_INDICES], prev: vec![END; UNIT_INDICES] }
    }

    pub fn from_order(order: &[u16]) -> Self {
        let mut list = Self::new();
        for &i in order.iter().rev() {
            list.push_front(i);
        }
        list
    }

    /// `0x990900`.
    pub fn push_front(&mut self, i: u16) {
        if self.head != END {
            self.prev[usize::from(self.head)] = i;
        }
        self.next[usize::from(i)] = self.head;
        self.prev[usize::from(i)] = END;
        self.head = i;
        self.count = self.count.wrapping_add(1);
    }

    /// `0x997a40` (same list: the tag is not touched).
    pub fn unlink(&mut self, i: u16) {
        let (n, p) = (self.next[usize::from(i)], self.prev[usize::from(i)]);
        if n != END {
            self.prev[usize::from(n)] = p;
        }
        if p != END {
            self.next[usize::from(p)] = n;
        } else {
            self.head = n;
        }
        self.next[usize::from(i)] = END;
        self.prev[usize::from(i)] = END;
        self.count = self.count.wrapping_sub(1);
    }

    /// Live allocator links of slot `i` (`unit+0x14` next, `unit+0x16` previous).
    /// Both are `0xffff` for a slot that is on no list.
    pub fn crc_links(&self, i: u16) -> (u16, u16) {
        (self.next[usize::from(i)], self.prev[usize::from(i)])
    }

    pub fn order(&self) -> Vec<u16> {
        let mut out = Vec::with_capacity(usize::from(self.count));
        let mut at = self.head;
        while at != END {
            out.push(at);
            at = self.next[usize::from(at)];
        }
        out
    }

    /// `0x99a190`: walk the list (the next unit is read before the move); a unit whose decision is true is
    /// unlinked and pushed to the front.
    pub fn relink_with(&mut self, mut decide: impl FnMut() -> bool) {
        let mut at = self.head;
        while at != END {
            let next = self.next[usize::from(at)];
            if decide() {
                self.unlink(at);
                self.push_front(at);
            }
            at = next;
        }
    }

    /// [`Self::relink_with`] with the game's decision: one draw of stream [`RELINK_STREAM`] per unit, odd = move.
    pub fn relink(&mut self, stream: &mut EngineRandom, table: &RandomTable) {
        self.relink_with(|| stream.next(table) & 1 != 0);
    }
}

impl Default for UnitList {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = include_str!("../testdata/grid_98785_snapshot06.txt");

    fn hex(s: &str) -> u32 {
        u32::from_str_radix(s, 16).unwrap()
    }

    fn element(s: &str) -> GridElement {
        let v: Vec<u8> = (0..12).map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap()).collect();
        GridElement::from_bytes(v.try_into().unwrap())
    }

    fn pairs(rest: &[&str]) -> Vec<(u16, GridElement)> {
        rest.iter()
            .map(|p| {
                let (i, e) = p.split_once(':').unwrap();
                (i.parse().unwrap(), element(e))
            })
            .collect()
    }

    /// Grid from the `grid` / `heads` / `bucket` / `big` lines.
    fn read_grid<'a>(lines: &mut impl Iterator<Item = &'a str>) -> UnitGrid {
        let head: Vec<u32> = lines.next().unwrap().split(' ').skip(1).map(|v| v.parse().unwrap()).collect();
        let mut g = UnitGrid::new(head[0] != 0);
        g.max_radius = head[1];
        g.counter = head[2] as u16;
        g.high = head[3] as u16;
        g.free = head[4] as u16;
        g.deferred = head[5];
        for cv in lines.next().unwrap().split(' ').skip(1) {
            let (c, v) = cv.split_once(':').unwrap();
            g.heads[c.parse::<usize>().unwrap()] = v.parse().unwrap();
        }
        for _ in 0..g.high {
            let f: Vec<&str> = lines.next().unwrap().split(' ').filter(|s| !s.is_empty()).collect();
            assert_eq!(f[0], "bucket");
            let mut b = Bucket { next: f[2].parse().unwrap(), ..Bucket::default() };
            for (k, e) in f[3..].iter().enumerate() {
                b.entries[k] = hex(e);
            }
            b.count = (f.len() - 3) as u16;
            g.pool.push(b);
        }
        for e in lines.next().unwrap().split(' ').skip(1).filter(|s| !s.is_empty()) {
            let v: Vec<u32> = e.split(',').map(hex).collect();
            g.big.push(GridElement { w0: v[0], x: v[1] as u16, y: v[2] as u16, radius: v[3] });
        }
        g
    }

    fn handles_crc(g: &UnitGrid, alive: &[u16]) -> u32 {
        let mut sorted = alive.to_vec();
        sorted.sort_unstable();
        let mut bytes = Vec::new();
        for i in sorted {
            bytes.extend_from_slice(&i.to_le_bytes());
            bytes.extend_from_slice(&g.handles[usize::from(i)].to_le_bytes());
        }
        crate::sync_checksum::crc32(&bytes)
    }

    fn table() -> Option<RandomTable> {
        let path = std::env::var("HOTS_EXE").unwrap_or_else(|_| {
            r"D:\BattleNet\Heroes of the Storm\Versions\Base98785\HeroesOfTheStorm_x64.exe".to_string()
        });
        let bytes = std::fs::read(&path).ok()?;
        RandomTable::from_executable(&bytes, crate::random::TABLE_RVA_98785).ok()
    }

    /// Replays the sample: every frame's grid CRC, handles and list order equal the game's, and the final grid
    /// state equals the game's byte for byte. With the installed executable the relink decisions come from
    /// RNG stream 12 (and its state is checked every frame); without it, from the recorded decisions.
    #[test]
    fn grid_and_list_follow_the_game_frame_by_frame() {
        assert_eq!(replay(SAMPLE), 100);
    }

    /// Every frame of a whole capture: `GRID_FIXTURE=<grid_fixture.py --frames 1000000 output>`.
    #[test]
    #[ignore]
    fn whole_grid_capture() {
        let path = std::env::var("GRID_FIXTURE").expect("GRID_FIXTURE");
        let frames = replay(&std::fs::read_to_string(path).unwrap());
        eprintln!("whole capture: {frames} frames");
    }

    fn replay(text: &str) -> usize {
        let rng = table();
        let mut lines = text.lines().filter(|l| !l.starts_with('#')).peekable();
        let mut grid = read_grid(&mut lines);
        grid.crc = hex(lines.next().unwrap().split(' ').nth(1).unwrap());
        let mut elements = vec![GridElement::default(); UNIT_INDICES];
        let mut order = Vec::new();
        for u in lines.next().unwrap().split(' ').skip(1) {
            let f: Vec<&str> = u.split(':').collect();
            let i: u16 = f[0].parse().unwrap();
            grid.handles[usize::from(i)] = hex(f[1]);
            elements[usize::from(i)] = element(f[2]);
            order.push(i);
        }
        let mut list = UnitList::from_order(&order);
        let s: Vec<&str> = lines.next().unwrap().split(' ').collect();
        let mut stream = EngineRandom { acc: hex(s[1]), packed: hex(s[2]) };
        let (mut frames, mut relinked_by_rng) = (0, 0);
        while let Some(line) = lines.next() {
            if line == "end" {
                break;
            }
            let f: Vec<&str> = line.split(' ').collect();
            assert_eq!(f[0], "frame");
            let (loop_, crc, draws) = (f[1], hex(f[3]), f[8].parse::<u32>().unwrap());
            let expected_stream = EngineRandom { acc: hex(f[5]), packed: hex(f[6]) };
            let moved: Vec<bool> = {
                let digits: Vec<u32> = f[10].chars().rev().map(|c| c.to_digit(16).unwrap()).collect();
                (0..digits.len() * 4).map(|b| digits[b / 4] >> (b % 4) & 1 != 0).collect()
            };
            let (mut removed, mut created, mut owners, mut changed) = (vec![], vec![], vec![], vec![]);
            let handles_expected;
            loop {
                let l = lines.next().unwrap();
                let p: Vec<&str> = l.split(' ').collect();
                match p[0] {
                    "remove" => removed = p[1..].iter().map(|v| v.parse::<u16>().unwrap()).collect(),
                    "create" => created = pairs(&p[1..]),
                    "owner" => owners = pairs(&p[1..]),
                    "change" => changed = pairs(&p[1..]),
                    "handles" => {
                        handles_expected = hex(p[1]);
                        break;
                    }
                    other => panic!("unexpected line {other}"),
                }
            }
            for &i in &removed {
                grid.remove_unit(i);
                list.unlink(i);
            }
            for &(i, e) in &created {
                grid.insert_unit(i, e);
                list.push_front(i);
                elements[usize::from(i)] = e;
            }
            for &(i, e) in &owners {
                grid.move_unit(i, e);
                elements[usize::from(i)] = e;
            }
            for &(i, e) in &changed {
                elements[usize::from(i)] = e;
            }
            for i in list.order() {
                grid.move_unit(i, elements[usize::from(i)]);
            }
            assert_eq!(grid.crc, crc, "grid crc, frame {loop_}");
            let before = list.order();
            assert_eq!(handles_crc(&grid, &before), handles_expected, "handles, frame {loop_}");
            if let Some(table) = &rng {
                for _ in 0..draws {
                    stream.next(table);
                }
                let mut decisions = Vec::new();
                list.relink_with(|| {
                    let d = stream.next(table) & 1 != 0;
                    decisions.push(d);
                    d
                });
                let recorded: Vec<bool> = (0..decisions.len()).map(|k| moved.get(k).copied().unwrap_or(false)).collect();
                assert_eq!(decisions, recorded, "relink draws, frame {loop_}");
                assert_eq!(stream, expected_stream, "stream 12, frame {loop_}");
                relinked_by_rng += 1;
            } else {
                let mut k = 0;
                list.relink_with(|| {
                    k += 1;
                    moved.get(k - 1).copied().unwrap_or(false)
                });
            }
            assert_eq!(list.count as usize, before.len());
            frames += 1;
        }
        let expected = read_grid(&mut lines);
        assert_eq!(
            (&grid.heads, &grid.pool, &grid.big, grid.max_radius, grid.counter, grid.high, grid.free),
            (&expected.heads, &expected.pool, &expected.big, expected.max_radius, expected.counter, expected.high, expected.free)
        );
        eprintln!("grid frames {frames}, relink checked against RNG stream 12 on {relinked_by_rng}");
        frames
    }

    #[test]
    fn full_grid_crc_covers_unused_entries_and_excludes_handle_cache() {
        let mut grid = UnitGrid::new(true);
        grid.pool.push(Bucket::default());
        let initial = grid.subsystem_crc();
        grid.handles[1] = 9;
        grid.pool[0].entries[14] = 17;
        assert_eq!(grid.subsystem_crc(), initial);
        grid.high = 1;
        let allocated = grid.subsystem_crc();
        assert_ne!(allocated, initial);
        grid.pool[0].entries[14] = 0;
        assert_ne!(grid.subsystem_crc(), allocated);
    }

    #[test]
    fn removing_from_the_middle_moves_the_last_entry_and_rewrites_its_handle() {
        let mut g = UnitGrid::new(true);
        let at = |i: u32| GridElement { w0: i, x: 3, y: 5, radius: 0x800 };
        for i in 1..=17u16 {
            g.insert_unit(i, at(u32::from(i)));
        }
        // 17 entries in one cell: bucket 0 holds 15, bucket 1 holds 2.
        assert_eq!(g.heads[5 << 7 | 3], 0);
        assert_eq!(g.pool[0].next, 1);
        assert_eq!(g.handles[16], (15 << 17) | ((5 << 7 | 3) << 2) | 1);
        g.remove_unit(2);
        // unit 17 (last entry of the chain) takes slot 1 of bucket 0.
        assert_eq!(g.pool[0].entries[1], 17);
        assert_eq!(g.handles[17], (1 << 17) | ((5 << 7 | 3) << 2) | 1);
        assert_eq!(g.pool[1].count, 1);
        g.remove_unit(16);
        // bucket 1 emptied: back on the free list, chain ends at bucket 0.
        assert_eq!(g.free, 1);
        assert_eq!(g.pool[0].next, NONE);
    }

    #[test]
    fn relink_moves_chosen_units_to_the_front_in_reverse_walk_order() {
        let mut list = UnitList::from_order(&[1, 2, 3, 4, 5]);
        let mut pick = [true, false, true, true, false].into_iter();
        list.relink_with(|| pick.next().unwrap());
        assert_eq!(list.order(), vec![4, 3, 1, 2, 5]);
        assert_eq!(list.count, 5);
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
