//! Crowd slide `0xb879b0` -> `0xc899c0` -> `0xc89b60` (Base98785).
//!
//! Ported from the machine code of `0xb879b0`, `0xb79e50`, `0xc899c0`, `0xc89b60`, `0xa78200`, `0xa756e0`,
//! `0xa76440`, `0xa7a050`, `0xa7a0b0`, `0x1f22110`, `0xc89fb0`, `0xa7cf40`, and `0xb625a0`.

use crate::engine_math::{isqrt64, sqrt};
use crate::navmesh::NavMesh;
use crate::navmesh_path::Ring;
use crate::navmesh_planner::{PlannerUnit, PointCodec};
use crate::navmesh_query::{
    corridor_clear, point_passable, push_to_clearance_edge, segment_clear_edge, NavLayer,
};

/// Result of `0xc89b60` / `0xb879b0`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SlideResult {
    pub blocked: bool,
    pub end: [i32; 2],
    pub wall_dir: [i32; 2],
}

fn i32_at(b: &[u8], off: usize) -> i32 {
    i32::from_le_bytes(b[off..off + 4].try_into().unwrap())
}

fn u32_at(b: &[u8], off: usize) -> u32 {
    u32::from_le_bytes(b[off..off + 4].try_into().unwrap())
}

fn set_i32(b: &mut [u8], off: usize, v: i32) {
    b[off..off + 4].copy_from_slice(&v.to_le_bytes());
}

fn w_at(b: &[u8], off: usize) -> [u32; 2] {
    [u32_at(b, off), u32_at(b, off + 4)]
}

/// `0xa73a10` / `0xa73a70`: allocates the next slot from the query ring `[0x36351a8]` and clears its flag byte.
fn alloc_ring_slot(ring: &mut Ring) -> u32 {
    let b = &mut ring.bytes;
    let slot = u32::from_le_bytes(b[0..4].try_into().unwrap());
    b[4 + slot as usize] = 0;
    let next = (slot + 1) & 0x1f;
    b[0..4].copy_from_slice(&next.to_le_bytes());
    slot
}

/// `0xa76440` -> `0xa76460`: clears bit 0 of the slot's flag byte, then checks segment clearance and writes
/// the blocking edge into the ring on failure.
fn segment_clear_ring(
    mesh: &mut NavMesh,
    layer: &NavLayer,
    ring: &mut Ring,
    slot: u32,
    from: [i32; 2],
    to: [i32; 2],
) -> bool {
    ring.bytes[4 + slot as usize] &= 0xfe;
    match segment_clear_edge(mesh, layer, (from[0], from[1]), (to[0], to[1])) {
        Ok(()) => true,
        Err((hi, lo)) => {
            ring.write_edge_hit(slot, (u64::from(hi) << 32) | u64::from(lo));
            false
        }
    }
}

/// `0xa78a30` -> `0xa777f0`: pushes `p` out to `radius - 0x100` clearance and records any blocking edge hit in `ring`.
fn push_to_clearance_ring(
    mesh: &mut NavMesh,
    layer: &NavLayer,
    ring: &mut Ring,
    slot: u32,
    p: [i32; 2],
    radius: i32,
) -> (bool, [i32; 2]) {
    let (ok, out, edge) = push_to_clearance_edge(mesh, layer, (p[0], p[1]), radius);
    if let Some((va, vb)) = edge {
        ring.write_edge_hit(slot, (u64::from(vb) << 32) | u64::from(va));
    }
    (ok, [out.0, out.1])
}

/// `0xa7a050` / `0xa7a0b0`: reads the blocking edge stored in the ring slot (`+0x24 + slot * 8`) when flag bit 0 is set.
fn read_ring_edge(ring: &Ring, slot: u32) -> Option<([i32; 2], [i32; 2])> {
    if ring.flag(slot) & 1 == 0 {
        return None;
    }
    let edge = ring.edge(slot);
    let lo = edge as u32;
    let hi = (edge >> 32) as u32;
    let e0 = [((lo & 0xfff) as i32) << 8, (((lo >> 12) & 0xfff) as i32) << 8];
    let e1 = [((hi & 0xfff) as i32) << 8, (((hi >> 12) & 0xfff) as i32) << 8];
    Some((e0, e1))
}

/// `0xa756e0`: copies `base` (`0xa78200`) and marks players in `mask` (bits `0..16`) as class 2 (`+0x28..+0x38`),
/// setting dirty flag bit 1 (`+0x64 |= 2`) when `mask != 0`.
pub fn slide_layer_from_mask(base: &NavLayer, mask: u32) -> NavLayer {
    let mut layer = base.clone();
    if mask != 0 {
        for bit in 0..16 {
            if (mask >> bit) & 1 != 0 {
                layer.bytes[0x28 + bit] = 2;
            }
        }
        layer.bytes[0x64] |= 2;
    }
    layer
}

/// `0xc89b60` layer setup (`0xa78200` + `0xa756e0`): computes the slide mask from `unit+0x14f` and
/// `[0x35a2060 + 4 * player]`, returning the modified [`NavLayer`].
pub fn apply_slide_mask(base: &NavLayer, unit_flag_14f: u8, alliance_mask: u32) -> NavLayer {
    let mut mask = if unit_flag_14f & 8 == 0 { !alliance_mask } else { 0 };
    if unit_flag_14f & 4 != 0 {
        mask |= alliance_mask;
    }
    slide_layer_from_mask(base, mask)
}

/// `0x1f22110(p0, p1, e0, e1, &out)`: fixed-point 2D segment intersection.
/// Returns `(intersects, point)` where `point` is written identically to the engine even when returning `false`
/// in the `denom != 0` out-of-range case.
pub fn segment_cross(p0: [i32; 2], p1: [i32; 2], e0: [i32; 2], e1: [i32; 2]) -> (bool, [i32; 2]) {
    let edx = i64::from(e1[0].wrapping_sub(e0[0]));
    let rdi = i64::from(e1[1].wrapping_sub(e0[1]));
    let rsi = i64::from(p1[0].wrapping_sub(p0[0]));
    let rbx = i64::from(p1[1].wrapping_sub(p0[1]));
    let rcx = i64::from(p0[0].wrapping_sub(e0[0]));
    let r9 = i64::from(p0[1].wrapping_sub(e0[1]));

    let num_t = (((r9 * edx) >> 12) as i32).wrapping_sub(((rcx * rdi) >> 12) as i32);
    let denom = (((rsi * rdi) >> 12) as i32).wrapping_sub(((edx * rbx) >> 12) as i32);
    let num_u = (((r9 * rsi) >> 12) as i32).wrapping_sub(((rcx * rbx) >> 12) as i32);

    if num_t.wrapping_abs() < 1 && num_u.wrapping_abs() < 1 && denom.wrapping_abs() < 1 {
        return (
            true,
            [
                p0[0].wrapping_add(p1[0]) / 2,
                p0[1].wrapping_add(p1[1]) / 2,
            ],
        );
    }
    if denom.wrapping_abs() < 1 {
        return (false, [0, 0]);
    }
    let den64 = i64::from(denom);
    let t64 = (i64::from(num_t) << 12) / den64;
    if t64 != i64::from(t64 as i32) {
        return (false, p1);
    }
    let u64v = (i64::from(num_u) << 12) / den64;
    if u64v != i64::from(u64v as i32) {
        return (false, p1);
    }
    let t = t64 as i32;
    let u = u64v as i32;
    let ix = (((rsi * i64::from(t)) >> 12) as i32).wrapping_add(p0[0]);
    let iy = (((rbx * i64::from(t)) >> 12) as i32).wrapping_add(p0[1]);
    let hit = (t as u32) <= 0x1000 && (u as u32) <= 0x1000;
    (hit, [ix, iy])
}

/// `0xb625a0(&mut v)`: normalizes a 2D vector to 20.12 length 4096 using `0x30c1e0` (`sqrt`).
pub fn normalize_wall_dir(v: &mut [i32; 2]) -> Result<bool, String> {
    let x = i64::from(v[0]);
    let y = i64::from(v[1]);
    let d2 = (((x * x) >> 12) as i32).wrapping_add(((y * y) >> 12) as i32) as u32;
    if d2 == 0 {
        return Ok(false);
    }
    let len = sqrt(d2) as i32;
    if len == 0 {
        return Err("0xb625a0: sqrt returned 0 for non-zero squared length".to_string());
    }
    let inv = 0x100_0000i32.wrapping_div(len);
    v[0] = ((i64::from(v[0]) * i64::from(inv)) >> 12) as i32;
    v[1] = ((i64::from(v[1]) * i64::from(inv)) >> 12) as i32;
    Ok(true)
}

/// `0xa7cf40(handle, &pos, &end)`: true when the step from `pos`'s triangle class to `end`'s triangle class
/// is allowed in `layer`.
fn layer_step_allowed(mesh: &mut NavMesh, layer: &NavLayer, pos: [i32; 2], end: [i32; 2]) -> bool {
    let t_pos = mesh.locate_hinted(pos[0], pos[1]);
    let c_pos = layer.bytes[0x14 + mesh.region(t_pos) as usize];
    let t_end = mesh.locate_hinted(end[0], end[1]);
    let c_end = layer.bytes[0x14 + mesh.region(t_end) as usize];
    layer.bytes[4 + usize::from(c_pos) * 4 + usize::from(c_end)] != 0
}

/// `0xc89fb0(slot0, slot1, &pos, &mut end, r)`: swept-corridor slide with binary search and `0xa78a30` push-out.
fn sweep(
    mesh: &mut NavMesh,
    layer: &NavLayer,
    ring: &mut Ring,
    slot0: u32,
    slot1: u32,
    pos: [i32; 2],
    end: &mut [i32; 2],
    r: i32,
) -> bool {
    let _ = slot0;
    if !point_passable(mesh, layer, (pos[0], pos[1])) {
        let (_, pushed) = push_to_clearance_ring(mesh, layer, ring, slot1, *end, r);
        *end = pushed;
        return true;
    }

    let half_w = r.wrapping_add(-0x140);
    if corridor_clear(mesh, layer, (pos[0], pos[1]), (end[0], end[1]), half_w) {
        let (ok, pushed) = push_to_clearance_ring(mesh, layer, ring, slot1, *end, r);
        if !ok {
            return false;
        }
        if pushed != *end {
            *end = pushed;
            return true;
        }
        let (_, pushed_pos) = push_to_clearance_ring(mesh, layer, ring, slot1, pos, r);
        *end = pushed_pos;
        return true;
    }

    let (ok_pos, _) = push_to_clearance_ring(mesh, layer, ring, slot1, pos, r);
    if ok_pos {
        return true;
    }

    let mut lo = pos;
    let mut hi = *end;
    let half_r = i64::from(r / 2);
    let thresh = (half_r * half_r) as u64;
    let dist_sq = |a: [i32; 2], b: [i32; 2]| -> u64 {
        let dx = i64::from(a[0].wrapping_sub(b[0]));
        let dy = i64::from(a[1].wrapping_sub(b[1]));
        ((dx * dx) as u64).wrapping_add((dy * dy) as u64)
    };

    while dist_sq(lo, hi) > thresh {
        let mid = [lo[0].wrapping_add(hi[0]) / 2, lo[1].wrapping_add(hi[1]) / 2];
        if corridor_clear(mesh, layer, (lo[0], lo[1]), (mid[0], mid[1]), half_w) {
            lo = mid;
        } else {
            hi = mid;
        }
    }

    *end = hi;
    let (ok1, pushed1) = push_to_clearance_ring(mesh, layer, ring, slot1, *end, r);
    if !ok1 {
        return true;
    }
    if pushed1 != *end {
        *end = pushed1;
        return true;
    }
    *end = lo;
    let (ok2, pushed2) = push_to_clearance_ring(mesh, layer, ring, slot1, *end, r);
    if !ok2 || pushed2 != *end {
        *end = pushed2;
    } else {
        *end = pos;
    }
    true
}

/// `0xb79e50({vel, push}, delta)`: splits `delta` between `vel` and `push` proportionally to their squared lengths.
pub fn add_motion(vel: &mut [i32; 2], push: &mut [i32; 2], delta: [i32; 2]) {
    if *push == [0, 0] {
        vel[0] = vel[0].wrapping_add(delta[0]);
        vel[1] = vel[1].wrapping_add(delta[1]);
        return;
    }
    if *vel == [0, 0] {
        push[0] = push[0].wrapping_add(delta[0]);
        push[1] = push[1].wrapping_add(delta[1]);
        return;
    }
    let sum_x = i64::from(push[0].wrapping_add(vel[0]));
    let sum_y = i64::from(push[1].wrapping_add(vel[1]));
    let total = ((sum_x * sum_x) as u64).wrapping_add((sum_y * sum_y) as u64);
    if total < 0x1000 {
        vel[0] = vel[0].wrapping_add(delta[0]);
        vel[1] = vel[1].wrapping_add(delta[1]);
        return;
    }
    let denom = total >> 12;
    let vx = i64::from(vel[0]);
    let vy = i64::from(vel[1]);
    let vel_sq = ((vx * vx) as u64).wrapping_add((vy * vy) as u64);
    let q = (vel_sq / denom) as i32;
    let share = if q < 0 { 0 } else if q > 0x1000 { 0x1000 } else { q };
    let rem = 0x1000 - share;
    vel[0] = vel[0].wrapping_add(((i64::from(delta[0]) * i64::from(share)) >> 12) as i32);
    vel[1] = vel[1].wrapping_add(((i64::from(delta[1]) * i64::from(share)) >> 12) as i32);
    push[0] = push[0].wrapping_add(((i64::from(delta[0]) * i64::from(rem)) >> 12) as i32);
    push[1] = push[1].wrapping_add(((i64::from(delta[1]) * i64::from(rem)) >> 12) as i32);
}

/// Core `0xc89b60` slide geometry given an already-masked `slide_layer` and effective radius `r`.
pub fn slide_move(
    mesh: &mut NavMesh,
    slide_layer: &NavLayer,
    ring: &mut Ring,
    pos: [i32; 2],
    move_vec: [i32; 2],
    r: i32,
) -> Result<SlideResult, String> {
    let mut end = [pos[0].wrapping_add(move_vec[0]), pos[1].wrapping_add(move_vec[1])];
    let mut wall_dir = [0i32; 2];
    let slot0 = alloc_ring_slot(ring);

    if r <= 0 {
        let mut blocked = false;
        if !segment_clear_ring(mesh, slide_layer, ring, slot0, pos, end) {
            if let Some((e0, e1)) = read_ring_edge(ring, slot0) {
                let (hit, pt) = segment_cross(pos, end, e0, e1);
                if hit {
                    end = pt;
                    wall_dir = [e1[1].wrapping_sub(e0[1]), e0[0].wrapping_sub(e1[0])];
                    normalize_wall_dir(&mut wall_dir)?;
                    blocked = true;
                }
            }
        }
        return Ok(SlideResult {
            blocked,
            end,
            wall_dir,
        });
    }

    let slot1 = alloc_ring_slot(ring);
    let blocked = sweep(mesh, slide_layer, ring, slot0, slot1, pos, &mut end, r);
    if blocked {
        if end == pos {
            let mut cand_a = [end[0], pos[1]];
            let mut cand_b = [pos[0], end[1]];
            sweep(mesh, slide_layer, ring, slot0, slot1, pos, &mut cand_a, r);
            end = if cand_a != pos {
                cand_a
            } else {
                sweep(mesh, slide_layer, ring, slot0, slot1, pos, &mut cand_b, r);
                cand_b
            };
        }
        if let Some((e0, e1)) = read_ring_edge(ring, slot1).or_else(|| read_ring_edge(ring, slot0)) {
            wall_dir = [e1[1].wrapping_sub(e0[1]), e0[0].wrapping_sub(e1[0])];
            normalize_wall_dir(&mut wall_dir)?;
        }
    }

    if segment_clear_ring(mesh, slide_layer, ring, slot0, pos, end)
        && layer_step_allowed(mesh, slide_layer, pos, end)
    {
        Ok(SlideResult {
            blocked,
            end,
            wall_dir,
        })
    } else {
        Ok(SlideResult {
            blocked: true,
            end: pos,
            wall_dir,
        })
    }
}

/// Engine `0xb879b0(unit, &out, {&vel, &push})` -> `0xc899c0` -> `0xc89b60`.
///
/// `base_layer` is the unit's ground layer from `0xa84f50`; `alliance_mask` is `[0x35a2060 + 4 * player]`.
/// Updates `unit+0x3b |= 1`, `vel` / `push` (via `0xb79e50`), and `unit+0x100` on blocked / stuck paths.
pub fn crowd_slide(
    mesh: &mut NavMesh,
    base_layer: &NavLayer,
    ring: &mut Ring,
    codec: &PointCodec,
    unit: &mut PlannerUnit,
    alliance_mask: u32,
    vel: &mut [i32; 2],
    push: &mut [i32; 2],
) -> Result<SlideResult, String> {
    if unit.raw.len() < 0x150 {
        return Err(format!(
            "0xb879b0: PlannerUnit raw length {:#x} < 0x150",
            unit.raw.len()
        ));
    }
    if unit.type_obj.len() < 0x104 {
        return Err(format!(
            "0xb879b0: type_obj length {:#x} < 0x104 (needs +0xf0/+0xf4/+0xf8/+0xfc/+0x100)",
            unit.type_obj.len()
        ));
    }
    if codec.variant != 14 {
        return Err(format!(
            "0xb879b0: point codec variant {} != 14 (needs 0x3156a0..0x3160e0)",
            codec.variant
        ));
    }

    let pos_tuple = codec.get(w_at(&unit.raw, 0x60));
    let pos = [pos_tuple.0, pos_tuple.1];
    let move_vec = [vel[0].wrapping_add(push[0]), vel[1].wrapping_add(push[1])];

    let f39 = unit.raw[0x39];
    let mut slide_r = i32_at(&unit.type_obj, 0x100);
    if slide_r < 0 {
        let off = if f39 & 6 != 0 { 0xfc } else { 0xf8 };
        slide_r = i32_at(&unit.type_obj, off);
    }

    let slide_layer = apply_slide_mask(base_layer, unit.raw[0x14f], alliance_mask);
    let result = slide_move(mesh, &slide_layer, ring, pos, move_vec, slide_r)?;

    if result.blocked {
        unit.raw[0x3b] |= 1;
        let col_off = if f39 & 6 != 0 { 0xfc } else { 0xf8 };
        let r_col = i32_at(&unit.type_obj, col_off);
        if r_col <= 0 {
            *vel = [0, 0];
            *push = [0, 0];
            let target = codec.get(w_at(&unit.raw, 0xd0));
            let old_wp = codec.pair_decode(w_at(&unit.raw, 0xd8));
            if old_wp == target {
                let slot = alloc_ring_slot(ring);
                let target_pt = [target.0, target.1];
                if !point_passable(mesh, base_layer, target)
                    && !segment_clear_ring(mesh, base_layer, ring, slot, pos, target_pt)
                {
                    let dx = i64::from(target.0.wrapping_sub(pos[0]));
                    let dy = i64::from(target.1.wrapping_sub(pos[1]));
                    let d = isqrt64(((dx * dx) as u64).wrapping_add((dy * dy) as u64)) as i32;
                    let grown = i32_at(&unit.raw, 0x100).wrapping_add(d).wrapping_add(0x1000);
                    set_i32(&mut unit.raw, 0x100, grown);
                }
            }
            return Ok(result);
        }

        let delta = [
            result.end[0].wrapping_sub(vel[0]).wrapping_sub(push[0]).wrapping_sub(pos[0]),
            result.end[1].wrapping_sub(vel[1]).wrapping_sub(push[1]).wrapping_sub(pos[1]),
        ];
        add_motion(vel, push, delta);
    }

    if result.end == pos && unit.raw[0xa3] == 0xc {
        let r_off = if f39 & 6 != 0 { 0xf4 } else { 0xf0 };
        let unit_r = i32_at(&unit.type_obj, r_off);
        let grown = i32_at(&unit.raw, 0x100).wrapping_add(unit_r);
        set_i32(&mut unit.raw, 0x100, grown);
    }

    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::navmesh_query::LAYER_SIZE;

    #[test]
    fn slide_vectors_match_image_oracle_bit_exact() {
        let base = concat!(env!("CARGO_MANIFEST_DIR"), "/../../.codex-local");
        let (Ok(mesh_raw), Ok(vec_raw)) = (
            std::fs::read(format!("{base}/sim-host/navq/meshB_68.bin")),
            std::fs::read(format!("{base}/briefs/16/slide-vectors.bin")),
        ) else {
            eprintln!("skipped: meshB_68.bin or slide-vectors.bin missing");
            return;
        };

        assert_eq!(&vec_raw[0..4], b"SLD1");
        let count = u32::from_le_bytes(vec_raw[4..8].try_into().unwrap()) as usize;
        assert!(count >= 2000, "expected >= 2000 vectors, got {count}");
        let base_layer = NavLayer::from_bytes(&vec_raw[8..8 + LAYER_SIZE]).expect("base layer");
        let body = &vec_raw[8 + LAYER_SIZE..];
        assert_eq!(body.len(), count * 44);

        let mut mesh = NavMesh::new();
        assert!(mesh.load_live_bytes(&mesh_raw), "meshB_68.bin failed to load");
        let mut ring = Ring::from_bytes(&[]);

        for idx in 0..count {
            let rec = &body[idx * 44..(idx + 1) * 44];
            let i_at = |o: usize| i32::from_le_bytes(rec[o..o + 4].try_into().unwrap());
            let u_at = |o: usize| u32::from_le_bytes(rec[o..o + 4].try_into().unwrap());
            let pos = [i_at(0), i_at(4)];
            let mv = [i_at(8), i_at(12)];
            let radius = i_at(16);
            let mask = u_at(20);
            let want_blocked = rec[24] != 0;
            let want_end = [i_at(28), i_at(32)];
            let want_wd = [i_at(36), i_at(40)];

            let layer = slide_layer_from_mask(&base_layer, mask);
            let got = slide_move(&mut mesh, &layer, &mut ring, pos, mv, radius).unwrap();
            assert_eq!(
                (got.blocked, got.end, got.wall_dir),
                (want_blocked, want_end, want_wd),
                "vector {idx}: pos={pos:?} mv={mv:?} r={radius} mask={mask:#x}"
            );
        }
    }

    #[test]
    fn crowd_slide_writes_flags_motion_and_fails_closed() {
        let mut vel = [1000, 500];
        let mut push = [0, 0];
        add_motion(&mut vel, &mut push, [-200, 100]);
        assert_eq!((vel, push), ([800, 600], [0, 0]));

        let mut vel = [0, 0];
        let mut push = [400, -400];
        add_motion(&mut vel, &mut push, [-100, 200]);
        assert_eq!((vel, push), ([0, 0], [300, -200]));

        let mut vel = [3000, 0];
        let mut push = [1000, 0];
        add_motion(&mut vel, &mut push, [-800, 400]);
        assert_eq!(vel[0] + push[0], 3200);
        assert_eq!(vel[1] + push[1], 400);

        let base = concat!(env!("CARGO_MANIFEST_DIR"), "/../../.codex-local");
        let (Ok(mesh_raw), Ok(vec_raw)) = (
            std::fs::read(format!("{base}/sim-host/navq/meshB_68.bin")),
            std::fs::read(format!("{base}/briefs/16/slide-vectors.bin")),
        ) else {
            return;
        };
        let mut mesh = NavMesh::new();
        assert!(mesh.load_live_bytes(&mesh_raw));
        let base_layer = NavLayer::from_bytes(&vec_raw[8..8 + LAYER_SIZE]).unwrap();
        let mut ring = Ring::from_bytes(&[]);
        let codec = PointCodec {
            variant: 14,
            key: 0,
            table: vec![0; 4096],
        };

        // Pick the first blocked vector with radius > 0 from the oracle file and verify crowd_slide updates +0x3b / vel
        let count = u32::from_le_bytes(vec_raw[4..8].try_into().unwrap()) as usize;
        let body = &vec_raw[8 + LAYER_SIZE..];
        let (pos, mv, radius, mask, want_end) = (0..count)
            .find_map(|i| {
                let rec = &body[i * 44..(i + 1) * 44];
                let i_at = |o: usize| i32::from_le_bytes(rec[o..o + 4].try_into().unwrap());
                let u_at = |o: usize| u32::from_le_bytes(rec[o..o + 4].try_into().unwrap());
                let r = i_at(16);
                let blk = rec[24] != 0;
                if blk && r > 0 {
                    Some(([i_at(0), i_at(4)], [i_at(8), i_at(12)], r, u_at(20), [i_at(28), i_at(32)]))
                } else {
                    None
                }
            })
            .expect("oracle file has a blocked radius>0 vector");

        let mut raw = vec![0u8; 0x150];
        let enc = codec.set((pos[0], pos[1]));
        raw[0x60..0x64].copy_from_slice(&enc[0].to_le_bytes());
        raw[0x64..0x68].copy_from_slice(&enc[1].to_le_bytes());
        raw[0x14f] = if mask == 0 { 8 } else if mask == 0xffff { 0xc } else { 0 };
        let alliance_mask = if mask == 0xfffc { 3 } else { !mask };
        let mut type_obj = vec![0u8; 0x104];
        set_i32(&mut type_obj, 0xf8, radius);
        set_i32(&mut type_obj, 0x100, radius);

        let mut unit = PlannerUnit {
            raw,
            type_obj,
            path_scale: 0x1000,
        };
        let mut v = mv;
        let mut p = [0, 0];
        let res = crowd_slide(&mut mesh, &base_layer, &mut ring, &codec, &mut unit, alliance_mask, &mut v, &mut p).unwrap();
        assert!(res.blocked);
        assert_eq!(res.end, want_end);
        assert_eq!(unit.raw[0x3b] & 1, 1);
        assert_eq!([pos[0].wrapping_add(v[0]), pos[1].wrapping_add(v[1])], want_end);

        // Unsupported codec fails closed
        let bad_codec = PointCodec { variant: 0, key: 0, table: vec![0; 4096] };
        assert!(crowd_slide(&mut mesh, &base_layer, &mut ring, &bad_codec, &mut unit, 0, &mut v, &mut p).is_err());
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
