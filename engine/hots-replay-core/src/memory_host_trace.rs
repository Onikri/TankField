//! Tests on the Base98785 --trace-memory window. See decomp/scripts/memory_host_fixture.py.

use super::*;

const LOOKUP: u32 = 0xb61e60;
const STEP: u32 = 0x1f1cf40;
const FIXED: u32 = 0x1f1d4e0;
const TIMER: u32 = 0x978e70;
const CLOCK: u32 = 0xb17a60;

#[derive(Debug)]
struct Enter {
    target: u32,
    site: u32,
    rsp: u64,
    args: [u64; 4],
    grid: u32,
    data: Vec<u8>,
}

#[derive(Debug)]
struct Return {
    target: u32,
    site: u32,
    rsp: u64,
    rax: u64,
    grid: u32,
    data: Vec<u8>,
}

struct GridSample {
    site: u32,
    rsp: u64,
    out: u64,
    unit: u64,
    decoder: (u32, u32, u64),
    grid_before: u32,
    grid_after: u32,
    rax: u64,
    position: [u8; 8],
    input: Vec<(u64, Vec<u8>)>,
    output: [u8; 12],
}

type Spans = Vec<(u64, Vec<u8>)>;

enum Event {
    Frame {
        time: u32,
        base: u64,
        grid: u32,
    },
    Block {
        bytes: [u8; RandomHost::BLOCK_SIZE],
        grid: Option<u32>,
    },
    Enter(Enter),
    Return(Return),
    AuxiliaryDraw {
        rsp: u64,
        stream: u64,
        rax: u64,
        grid: u32,
        bytes: [u8; 8],
    },
    Grid(GridSample),
    GridCrc {
        site: u32,
        element: u64,
        address: u64,
        before: u32,
        after: u32,
    },
    GridRemoval {
        unit: u64,
        crc: u32,
        handle: u32,
    },
    GridState {
        crc: u32,
        regions: [(u32, Vec<u8>); 6],
        handles: Spans,
    },
    GridSync {
        word: u32,
        crc: u32,
    },
}

fn parse(text: &str) -> Vec<Event> {
    fn hex(s: &str) -> u64 {
        u64::from_str_radix(s, 16).unwrap()
    }
    fn bytes(s: &str) -> Vec<u8> {
        if s == "-" {
            return Vec::new();
        }
        assert_eq!(s.len() % 2, 0);
        (0..s.len())
            .step_by(2)
            .map(|i| hex(&s[i..i + 2]) as u8)
            .collect()
    }
    fn spans(s: &str) -> Spans {
        if s == "-" {
            return Vec::new();
        }
        s.split(';')
            .map(|part| {
                let (at, data) = part.split_once(':').unwrap();
                (hex(at), bytes(data))
            })
            .collect()
    }
    text.lines()
        .map(
            |line| match line.split_ascii_whitespace().collect::<Vec<_>>().as_slice() {
                ["L", time, base, grid] => Event::Frame {
                    time: hex(time) as u32,
                    base: hex(base),
                    grid: hex(grid) as u32,
                },
                ["B", block, grid] => Event::Block {
                    bytes: bytes(block).try_into().unwrap(),
                    grid: (*grid != "-").then(|| hex(grid) as u32),
                },
                ["E", target, site, rsp, rcx, rdx, r8, r9, grid, data] => Event::Enter(Enter {
                    target: hex(target) as u32,
                    site: hex(site) as u32,
                    rsp: hex(rsp),
                    args: [hex(rcx), hex(rdx), hex(r8), hex(r9)],
                    grid: hex(grid) as u32,
                    data: bytes(data),
                }),
                ["Q", target, site, rsp, rax, grid, data] => Event::Return(Return {
                    target: hex(target) as u32,
                    site: hex(site) as u32,
                    rsp: hex(rsp),
                    rax: hex(rax),
                    grid: hex(grid) as u32,
                    data: bytes(data),
                }),
                ["N", rsp, stream, rax, grid, state] => Event::AuxiliaryDraw {
                    rsp: hex(rsp),
                    stream: hex(stream),
                    rax: hex(rax),
                    grid: hex(grid) as u32,
                    bytes: bytes(state).try_into().unwrap(),
                },
                [
                    "Y",
                    site,
                    rsp,
                    out,
                    unit,
                    decoder_site,
                    target,
                    scratch,
                    before,
                    _,
                    rax,
                    after,
                    point,
                    inputs,
                    output,
                ] => Event::Grid(GridSample {
                    site: hex(site) as u32,
                    rsp: hex(rsp),
                    out: hex(out),
                    unit: hex(unit),
                    decoder: (hex(decoder_site) as u32, hex(target) as u32, hex(scratch)),
                    grid_before: hex(before) as u32,
                    grid_after: hex(after) as u32,
                    rax: hex(rax),
                    position: bytes(point).try_into().unwrap(),
                    input: spans(inputs),
                    output: bytes(output).try_into().unwrap(),
                }),
                ["C", site, element, address, before, after] => Event::GridCrc {
                    site: hex(site) as u32,
                    element: hex(element),
                    address: hex(address),
                    before: hex(before) as u32,
                    after: hex(after) as u32,
                },
                ["D", unit, crc, handle] => Event::GridRemoval {
                    unit: hex(unit),
                    crc: hex(crc) as u32,
                    handle: u32::from_le_bytes(bytes(handle).try_into().unwrap()),
                },
                ["S", word, crc] => Event::GridSync {
                    word: hex(word) as u32,
                    crc: hex(crc) as u32,
                },
                ["G", crc, settings, pool, heads, buckets, large, large_data, handles] => Event::GridState {
                    crc: hex(crc) as u32,
                    regions: [
                        (0x35b2120, bytes(settings)),
                        (0x35aa100, bytes(pool)),
                        (0x35a2100, bytes(heads)),
                        (0x35b2140, bytes(buckets)),
                        (0x2f3d5b8, bytes(large)),
                        (0, bytes(large_data)),
                    ],
                    handles: spans(handles),
                },
                _ => panic!("invalid memory fixture row: {line}"),
            },
        )
        .collect()
}

fn fixture() -> Option<(Image, Vec<Event>)> {
    let path = std::env::var_os("SIM_MEMORY_IMAGE");
    let trace = std::env::var_os("SIM_MEMORY_FIXTURE");
    match (path, trace) {
        (Some(path), Some(trace)) => Some((
            Image::open(path).unwrap(),
            parse(&std::fs::read_to_string(trace).unwrap()),
        )),
        (None, None) => {
            eprintln!("memory trace check skipped (set SIM_MEMORY_IMAGE and SIM_MEMORY_FIXTURE)");
            None
        }
        _ => panic!("set both SIM_MEMORY_IMAGE and SIM_MEMORY_FIXTURE"),
    }
}

#[test]
fn rng_memory_trace_check() {
    let Some((mut image, events)) = fixture() else {
        return;
    };
    let random = RandomHost::new(&mut image).unwrap();
    let rng_at = image.address(RandomHost::BLOCK_RVA);
    let mut time = 0;
    let mut frames = 0;
    let mut steps = 0;
    let mut blocks = 0;
    let mut other_steps = 0;
    let mut lookups = 0;
    let mut lookup_returns = 0;
    let mut fixed_calls = 0;
    let mut fixed_returns = 0;
    let mut step_returns = 0;
    let mut awaiting_step = None;
    let mut awaiting_block = None;
    let mut auxiliary = HashMap::new();
    let mut returns = HashMap::new();

    for event in events {
        match event {
            Event::Frame {
                time: next,
                base,
                grid,
            } => {
                let expected = if frames == 0 {
                    image.game_time() >> 8
                } else {
                    time + 1
                };
                assert_eq!((next, base), (expected, image.base()));
                if frames == 0 {
                    assert_eq!(image.read_u32(image.address(0x2f3d5b4)).unwrap(), grid);
                }
                assert!(awaiting_step.is_none() && awaiting_block.is_none());
                assert!(auxiliary.is_empty());
                frames += 1;
                time = next;
            }
            Event::Block { bytes, grid } => {
                assert_eq!(
                    image.read::<{ RandomHost::BLOCK_SIZE }>(rng_at).unwrap(),
                    bytes,
                    "step {steps}, loop {time}"
                );
                if let Some(grid) = grid {
                    assert_eq!(
                        awaiting_block.take(),
                        Some(grid),
                        "grid at RNG step {steps}"
                    );
                    blocks += 1;
                }
            }
            Event::Enter(entry) => {
                let rcx = entry.args[0];
                let ret = match entry.target {
                    LOOKUP => {
                        lookups += 1;
                        random.stream(&mut image, rcx as u32).unwrap()
                    }
                    FIXED => {
                        fixed_calls += 1;
                        assert!(awaiting_step.replace(entry).is_none());
                        continue;
                    }
                    STEP => {
                        steps += 1;
                        assert_eq!(entry.data.len(), 8);
                        let synchronized =
                            (rng_at..rng_at + RandomHost::BLOCK_SIZE as u64).contains(&rcx);
                        if synchronized {
                            assert!(
                                awaiting_block.replace(entry.grid).is_none(),
                                "multiple draws before a B row"
                            );
                            assert_eq!(
                                image.read::<8>(rcx).unwrap().as_slice(),
                                entry.data,
                                "input for draw {steps}"
                            );
                        } else {
                            image.map_scratch(rcx, 8).unwrap();
                            image.write(rcx, &entry.data).unwrap();
                        }
                        let draw = if let Some(fixed) = awaiting_step.take() {
                            let [out, min, max, stream] = fixed.args;
                            // 0x1f1d4fa calls the step with the fourth argument of RandomFixed as rcx.
                            assert_eq!((entry.site, rcx), (0x1f1d4ff, stream));
                            image.map_scratch(out, 4).unwrap();
                            let result = random
                                .fixed(&mut image, out, min as i32, max as i32, stream)
                                .unwrap();
                            returns.insert(
                                (FIXED, fixed.site, fixed.rsp + 8),
                                (result, fixed.grid, out),
                            );
                            image.read_u32(stream).unwrap()
                        } else {
                            random.step(&mut image, rcx).unwrap()
                        };
                        if !synchronized {
                            auxiliary.insert(
                                entry.rsp + 8,
                                (
                                    rcx,
                                    u64::from(draw),
                                    entry.grid,
                                    image.read::<8>(rcx).unwrap(),
                                ),
                            );
                        }
                        u64::from(draw)
                    }
                    _ => continue,
                };
                returns.insert(
                    (entry.target, entry.site, entry.rsp + 8),
                    (ret, entry.grid, rcx),
                );
            }
            Event::Return(ret) if matches!(ret.target, LOOKUP | FIXED | STEP) => {
                let (rax, grid, out) = returns.remove(&(ret.target, ret.site, ret.rsp)).unwrap();
                assert_eq!((ret.rax, ret.grid), (rax, grid), "{ret:?} at loop {time}");
                match ret.target {
                    LOOKUP => lookup_returns += 1,
                    STEP => step_returns += 1,
                    _ => {
                        assert_eq!(image.read::<4>(out).unwrap().as_slice(), ret.data);
                        fixed_returns += 1;
                    }
                }
            }
            Event::AuxiliaryDraw {
                rsp,
                stream,
                rax,
                grid,
                bytes,
            } => {
                assert_eq!(
                    auxiliary.remove(&rsp),
                    Some((stream, rax, grid, bytes)),
                    "auxiliary draw {steps}"
                );
                other_steps += 1;
            }
            _ => {}
        }
    }

    assert!(awaiting_step.is_none() && awaiting_block.is_none());
    assert!(auxiliary.is_empty());
    assert_eq!(
        (time, frames, blocks, fixed_calls, fixed_returns),
        (1019, 20, 3115, 84, 84)
    );
    assert_eq!(steps, blocks + other_steps);
    assert_ne!(lookups, 0);
    assert_eq!(lookup_returns, lookups);
    println!(
        "RNG memory: {steps}/{steps} draws ({blocks} synchronized blocks and {other_steps} auxiliary streams), {lookups}/{lookups} lookups, {fixed_returns}/{fixed_calls} fixed outputs, {step_returns} visible step returns"
    );
}

#[test]
fn timer_memory_trace_check() {
    let Some((mut image, events)) = fixture() else {
        return;
    };
    let random = RandomHost::new(&mut image).unwrap();
    let block_at = image.address(RandomHost::BLOCK_RVA);
    let grid_at = image.address(0x2f3d5b4);
    let first = image.game_time() >> 8;
    let mut time = 0;
    let mut block = None;
    let mut count = 0;
    let mut mapped_first = 0;
    let mut picks = 0;
    let mut draws = 0;
    let mut clocks = 0;
    let mut entry_updates = [0; 2];

    for (index, event) in events.iter().enumerate() {
        let entry = match event {
            Event::Frame { time: next, .. } => {
                time = *next;
                continue;
            }
            Event::Block { bytes, .. } => {
                block = Some(bytes);
                continue;
            }
            Event::Enter(entry) if entry.target == TIMER => entry,
            _ => continue,
        };
        count += 1;
        let [config, clock, timer, out] = entry.args;
        if time == first
            && [config, clock, timer]
                .into_iter()
                .all(|at| image.region(at).is_some())
        {
            mapped_first += 1;
        }
        let (body, expected) = &events[index + 1..]
            .split_at(events[index + 1..].iter().position(|event| matches!(event,
                Event::Return(ret) if ret.target == TIMER && ret.site == entry.site && ret.rsp == entry.rsp + 8
            )).expect("timer return"));
        let Event::Return(expected) = &expected[0] else {
            unreachable!()
        };
        let before = block.expect("RNG block at timer entry");
        let after = body
            .iter()
            .rev()
            .find_map(|event| match event {
                Event::Block { bytes, .. } => Some(bytes),
                _ => None,
            })
            .unwrap_or(before);
        draws += usize::from(before != after);
        image.write(block_at, before).unwrap();
        image.write_u32(grid_at, entry.grid).unwrap();

        assert_eq!(entry.data.len(), 20);
        // The surrounding, unported callers can update the config or countdown between timer runs.
        // Apply only their observed entry bytes when the image/overlay differs.
        for (i, (at, bytes)) in [(config, &entry.data[..12]), (timer, &entry.data[12..16])]
            .into_iter()
            .enumerate()
        {
            image.map_scratch(at, bytes.len()).unwrap();
            let mut have = [0; 12];
            image.read_into(at, &mut have[..bytes.len()]).unwrap();
            if &have[..bytes.len()] != bytes {
                entry_updates[i] += 1;
                image.write(at, bytes).unwrap();
            }
        }
        image.map_scratch(out, 4).unwrap();
        image.write(out, &entry.data[16..20]).unwrap();

        for event in *body {
            if let Event::Enter(call) = event {
                if call.target == CLOCK && !call.data.is_empty() {
                    assert_eq!(call.data.len(), 9);
                    image.map_scratch(call.args[0], 5).unwrap();
                    image.write(call.args[0], &call.data[..5]).unwrap();
                    let base = game_object_address(&mut image).unwrap() + 0xa0;
                    image.write(base, &call.data[5..]).unwrap();
                }
            }
        }
        let mut calls = body.iter().filter_map(|event| match event {
            Event::Enter(call)
                if matches!(
                    call.site,
                    0x978ea9 | 0x978ebb | 0x978ee3 | 0x978f0f | 0x978f17
                ) =>
            {
                Some(call)
            }
            _ => None,
        });
        let picked = timer_pick_in_memory(
            &mut image,
            &random,
            entry.rsp,
            entry.args,
            |memory, site, target, args| {
                let call = calls.next().expect("unexpected timer call");
                assert_eq!(
                    (site, target, args),
                    (call.site, call.target, &call.args[..args.len()]),
                    "timer {count}, loop {time}"
                );
                if target == CLOCK {
                    clocks += 1;
                    let result = body
                        .iter()
                        .find_map(|event| match event {
                            Event::Return(ret)
                                if ret.target == target
                                    && ret.site == site
                                    && ret.rsp == call.rsp + 8 =>
                            {
                                Some(ret)
                            }
                            _ => None,
                        })
                        .expect("clock return");
                    assert_eq!(result.rax, args[1]);
                    assert_eq!(
                        memory.read::<4>(result.rax).unwrap(),
                        result.data.as_slice(),
                        "clock of timer {count}, loop {time}"
                    );
                }
            },
        );
        assert!(calls.next().is_none(), "missing timer calls");
        assert_eq!(
            u8::from(picked),
            expected.rax as u8,
            "timer {count}, loop {time}"
        );
        assert_eq!(
            image.read::<4>(timer).unwrap(),
            expected.data[..4],
            "timer value {count}"
        );
        assert_eq!(
            image.read::<4>(out).unwrap(),
            expected.data[4..],
            "timer output {count}"
        );
        assert_eq!(image.read::<12>(config).unwrap(), entry.data[..12]);
        assert_eq!(
            image.read::<{ RandomHost::BLOCK_SIZE }>(block_at).unwrap(),
            *after
        );
        assert_eq!(image.read_u32(grid_at).unwrap(), expected.grid);
        picks += usize::from(picked);
    }

    assert_eq!((count, clocks, draws), (2739, 2614, 14));
    println!(
        "timer memory: {count}/{count} calls, {clocks} clock leaves, {draws} draws, {picks} picks; {mapped_first} first-frame calls mapped, entry changes {entry_updates:?}"
    );
}

#[test]
fn grid_element_memory_trace_check() {
    let Some((mut image, events)) = fixture() else {
        return;
    };
    let base = image.base();
    let grid_at = image.address(0x2f3d5b4);
    let rng_at = image.address(RandomHost::BLOCK_RVA);
    let mut time = 0;
    let mut count = 0;
    let mut decoder_calls = 0;
    let mut edits = 0;
    let mut crc_moves = 0;
    let mut crc_inserts = 0;
    let mut caller_sites = std::collections::BTreeSet::new();
    let mut frames = 0;

    for event in events {
        let sample = match event {
            Event::Frame {
                time: next,
                base: expected,
                ..
            } => {
                assert_eq!(base, expected);
                time = next;
                frames += 1;
                continue;
            }
            Event::Block { bytes, .. } => {
                image.write(rng_at, &bytes).unwrap();
                continue;
            }
            Event::Grid(sample) => sample,
            Event::GridCrc {
                site,
                element,
                address,
                before,
                after,
            } => {
                assert_eq!(address, grid_at);
                image.write_u32(address, before).unwrap();
                assert_eq!(
                    mix_grid_element_crc(&mut image, element, address).unwrap(),
                    after,
                    "element mix at {site:#x}, loop {time}"
                );
                assert_eq!(image.read_u32(address).unwrap(), after);
                match site {
                    0x9aa312 => crc_moves += 1,
                    0x9a8fe5 => crc_inserts += 1,
                    _ => panic!("unexpected grid mix site {site:#x}"),
                }
                continue;
            }
            _ => continue,
        };
        count += 1;
        caller_sites.insert(sample.site);
        for (at, data) in sample.input {
            image.map_scratch(at, data.len()).unwrap();
            let mut have = vec![0; data.len()];
            image.read_into(at, &mut have).unwrap();
            if have != data {
                edits += 1;
                image.write(at, &data).unwrap();
            }
        }
        let tag = image.read_u32(sample.unit + 0x10).unwrap();
        assert_eq!(
            resolve_unit_handle(&mut image, tag).unwrap(),
            Some(sample.unit)
        );
        assert_eq!(resolve_unit_handle(&mut image, tag ^ 1).unwrap(), None);
        image.map_scratch(sample.out, 12).unwrap();
        image.write_u32(grid_at, sample.grid_before).unwrap();
        let rng_before = image.read::<{ RandomHost::BLOCK_SIZE }>(rng_at).unwrap();
        let element = grid_element_in_memory(
            &mut image,
            sample.rsp,
            sample.out,
            sample.unit,
            |memory, site, target, scratch, point| {
                assert_eq!(
                    (site, target, scratch),
                    sample.decoder,
                    "decoder of element {count}, loop {time}"
                );
                assert_eq!(point, sample.unit + 0x60);
                assert_eq!(target, 0x316030);
                assert_eq!(memory.read::<8>(scratch).unwrap(), sample.position);
                decoder_calls += 1;
            },
        );
        assert_eq!(sample.out, sample.rax);
        assert_eq!(
            element.to_bytes(),
            sample.output,
            "element {count}, loop {time}"
        );
        assert_eq!(image.read::<12>(sample.out).unwrap(), sample.output);
        assert_eq!(image.read_u32(grid_at).unwrap(), sample.grid_after);
        assert_eq!(
            image.read::<{ RandomHost::BLOCK_SIZE }>(rng_at).unwrap(),
            rng_before
        );
    }

    assert_eq!((time, frames, count, decoder_calls), (1019, 20, 6407, 6407));
    println!(
        "grid element memory: {count}/{count} output elements and CRCs, {decoder_calls}/{count} decoder calls; {edits} input spans updated; callers {caller_sites:x?}"
    );
    assert_eq!((crc_moves, crc_inserts), (2835, 21));
    println!(
        "grid CRC memory: {crc_moves}/{crc_moves} move mixes and {crc_inserts}/{crc_inserts} insert mixes"
    );
}

#[test]
fn clock_memory_trace_check() {
    let Some((mut image, events)) = fixture() else {
        return;
    };
    if !events.iter().any(|event| {
        matches!(event,
            Event::Enter(call) if call.target == CLOCK && !call.data.is_empty()
        )
    }) {
        eprintln!("full clock check skipped (fixture has no clock input bytes)");
        return;
    }
    let mut pending = HashMap::new();
    let mut count = 0;
    let mut time = 0;
    for event in events {
        match event {
            Event::Frame { time: next, .. } => {
                assert!(pending.is_empty());
                time = next;
            }
            Event::Enter(call) if call.target == CLOCK => {
                assert_eq!(call.data.len(), 9);
                let [clock, out, ..] = call.args;
                image.map_scratch(clock, 5).unwrap();
                image.write(clock, &call.data[..5]).unwrap();
                let game = game_object_address(&mut image).unwrap();
                image.write(game + 0xa0, &call.data[5..]).unwrap();
                assert!(pending
                    .insert((call.site, call.rsp + 8), (clock, out))
                    .is_none());
            }
            Event::Return(ret) if ret.target == CLOCK => {
                let (clock, out) = pending.remove(&(ret.site, ret.rsp)).unwrap();
                image.map_scratch(out, 4).unwrap();
                assert_eq!(clock_in_memory(&mut image, clock, out).unwrap(), ret.rax);
                assert_eq!(
                    image.read::<4>(out).unwrap(),
                    ret.data.as_slice(),
                    "clock {clock:#x} at {:#x} in frame {time}",
                    ret.site
                );
                count += 1;
            }
            _ => {}
        }
    }
    assert!(pending.is_empty());
    assert_eq!(count, 14747);
    println!("clock memory: {count}/{count} results");
}

#[test]
fn grid_operations_memory_trace_check() {
    let Some((mut image, events)) = fixture() else {
        return;
    };
    if !events
        .iter()
        .any(|event| matches!(event, Event::GridState { .. }))
        || !events
            .iter()
            .any(|event| matches!(event, Event::GridSync { .. }))
    {
        eprintln!("full grid check skipped (fixture has no frame checkpoints or sync words)");
        return;
    }
    let crc_at = image.address(0x2f3d5b4);
    let rng_at = image.address(RandomHost::BLOCK_RVA);
    let random = RandomHost::new(&mut image).unwrap();
    let mut rng = [0; RandomHost::BLOCK_SIZE];
    let mut walk = None;
    let mut sync_words = 0;
    let mut relink_draws = 0;
    let mut relink_seen = 0;
    let mut relink_expected = 0;
    let mut time = 0;
    let mut frames = 0;
    let mut inserts = 0;
    let mut removals = 0;
    let mut moves = 0;
    let mut handles_checked = 0;
    for event in events {
        match event {
            Event::Frame {
                time: next,
                base,
                grid,
            } => {
                time = next;
                relink_seen = 0;
                relink_expected = 0;
                assert_eq!(image.base(), base);
                assert_eq!(
                    image.read_u32(crc_at).unwrap(),
                    grid,
                    "frame {time} entry CRC"
                );
            }
            Event::Block { bytes, .. } => {
                rng = bytes;
                if relink_expected > 0 && relink_seen == relink_expected {
                    assert_eq!(
                        image.read::<{ RandomHost::BLOCK_SIZE }>(rng_at).unwrap(),
                        rng,
                        "RNG after list relink in frame {time}"
                    );
                    relink_draws += relink_expected;
                    relink_expected = 0;
                }
            }
            Event::Enter(call) if call.target == LOOKUP && call.site == 0x99a30f => {
                if relink_seen == 0 {
                    image.write(rng_at, &rng).unwrap();
                    relink_expected = GridHost::new(&mut image).relink_unit_list(&random).unwrap();
                }
                relink_seen += 1;
            }
            Event::GridSync { word, crc } => {
                assert!(walk
                    .take()
                    .is_some_and(|mut order: std::vec::IntoIter<u16>| order.next().is_none()));
                assert_eq!(image.read_u32(crc_at).unwrap(), crc);
                assert_eq!(GridHost::new(&mut image).store_sync_word().unwrap(), word);
                let game = game_object_address(&mut image).unwrap();
                assert_eq!(image.read_u32(game + 0xc).unwrap(), word);
                sync_words += 1;
            }
            Event::Grid(sample) => {
                assert_eq!(
                    image.read_u32(crc_at).unwrap(),
                    sample.grid_before,
                    "CRC before element at {:#x} in frame {time}",
                    sample.site
                );
                for (at, data) in sample.input {
                    image.map_scratch(at, data.len()).unwrap();
                    if at == sample.unit {
                        // The unit and catalog updates from outside the grid are inputs.
                        // Preserve the list links and grid handle from earlier operations.
                        if sample.site == 0x9aa2ed {
                            assert_eq!(
                                image.read::<4>(at + 0x2b4).unwrap(),
                                data[0x2b4..0x2b8],
                                "move handle for {at:#x} in frame {time}"
                            );
                        }
                        image.write(at, &data[..0x14]).unwrap();
                        image.write(at + 0x18, &data[0x18..0x2b4]).unwrap();
                        image.write(at + 0x2b8, &data[0x2b8..]).unwrap();
                    } else {
                        image.write(at, &data).unwrap();
                    }
                }
                image.map_scratch(sample.out, 12).unwrap();
                let element = grid_element_in_memory(
                    &mut image,
                    sample.rsp,
                    sample.out,
                    sample.unit,
                    |_, _, target, _, _| assert_eq!(target, 0x316030),
                );
                assert_eq!(element.to_bytes(), sample.output);
                let mut grid = GridHost::new(&mut image);
                match sample.site {
                    0x9a8fc8 => {
                        grid.insert_unit(sample.unit, element).unwrap();
                        let mut order = grid.unit_order().unwrap();
                        order.insert(0, element.unit_index());
                        grid.write_unit_order(&order).unwrap();
                        inserts += 1;
                    }
                    0x9aa2ed => {
                        let remaining =
                            walk.get_or_insert_with(|| grid.unit_order().unwrap().into_iter());
                        assert_eq!(
                            remaining.next(),
                            Some(element.unit_index()),
                            "grid walk in frame {time}"
                        );
                        grid.move_unit(sample.unit, element).unwrap();
                        moves += 1;
                    }
                    _ => {}
                }
            }
            Event::GridRemoval { unit, crc, handle } => {
                assert_eq!(
                    image.read_u32(crc_at).unwrap(),
                    crc,
                    "CRC before removal in frame {time}"
                );
                assert_eq!(
                    image.read_u32(unit + 0x2b4).unwrap(),
                    handle,
                    "removal handle in frame {time}"
                );
                let index = (image.read_u32(unit + 0x10).unwrap() >> 22) as u16;
                let mut grid = GridHost::new(&mut image);
                grid.remove_unit(unit).unwrap();
                let mut order = grid.unit_order().unwrap();
                let position = order.iter().position(|&id| id == index).unwrap();
                order.remove(position);
                grid.write_unit_order(&order).unwrap();
                assert_eq!(image.read_u32(unit + 0x2b4).unwrap(), 0);
                removals += 1;
            }
            Event::GridState {
                crc,
                regions,
                handles,
            } => {
                assert_eq!(
                    image.read_u32(crc_at).unwrap(),
                    crc,
                    "frame {time} final CRC"
                );
                for (rva, bytes) in regions {
                    let address = if rva == 0 {
                        image.read_u64(image.address(0x2f3d5c8)).unwrap()
                    } else {
                        image.address(rva)
                    };
                    let mut actual = vec![0; bytes.len()];
                    image.read_into(address, &mut actual).unwrap();
                    let first = actual.iter().zip(&bytes).position(|(a, b)| a != b);
                    assert!(
                        first.is_none(),
                        "grid region {rva:#x} differs at offset {first:x?}, frame {time}"
                    );
                }
                assert_eq!(
                    relink_expected, 0,
                    "unfinished RNG comparison in frame {time}"
                );
                let mut host = GridHost::new(&mut image);
                let order = host.unit_order().unwrap();
                assert_eq!(order.len(), handles.len());
                for (index, (at, handle)) in order.into_iter().zip(handles) {
                    assert_eq!(
                        GridHost::new(&mut image).unit_address(index).unwrap() + 0x2b4,
                        at,
                        "unit list after relink in frame {time}"
                    );
                    assert_eq!(
                        image.read::<4>(at).unwrap(),
                        handle.as_slice(),
                        "handle at {at:#x} in frame {time}"
                    );
                    handles_checked += 1;
                }
                frames += 1;
            }
            _ => {}
        }
    }
    assert_eq!((frames, moves, inserts, removals), (20, 2835, 21, 16));
    assert_eq!((sync_words, relink_draws), (frames, moves));
    println!("grid memory: {moves} ordered moves, {inserts} inserts, {removals} removals, {frames} full grid checkpoints, {handles_checked} live handles, {sync_words} sync words and {relink_draws} list relink draws");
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
