use super::{NavManager, UnitFootprint};
use crate::navmesh::{NavShape, ShapeSegment};

/// Builds a square unit footprint centered at (0, 0) with half-extent `half` (20.12 fixed point) and
/// region `2` (`0xa7bab0` replaces region `2` with `code`). Wound clockwise in (x, y) so its interior
/// lies on the mark-left side in the engine's triangle orientation.
fn square_footprint(pos: (i32, i32), half: i32, code: u8) -> UnitFootprint {
    let shape = NavShape {
        kind: 1,
        radius: half,
        points: vec![(-half, -half), (-half, half), (half, half), (half, -half)],
        segments: vec![
            ShapeSegment { from: 0, to: 1, word: 2 },
            ShapeSegment { from: 1, to: 2, word: 2 },
            ShapeSegment { from: 2, to: 3, word: 2 },
            ShapeSegment { from: 3, to: 0, word: 2 },
        ],
    };
    UnitFootprint { shape, position: pos, code }
}

/// `NavManager::insert_dynamic` (`0xa7c430` -> `0xa7bab0`), `NavManager::remove_dynamic` (`0xa82f80` -> `0xa82c90`)
/// and `NavManager::tick` (`0xa847e0`):
/// - `insert_dynamic` marks the footprint region in mesh B, marks `dirty = true`, and advances `counter`
///   (wrapping 255 -> 1, skipping 0) with `word_388 = (counter << 24) | 8`;
/// - `remove_dynamic` restores region 1 along the footprint segments (`0xa82c90`) while leaving the constrained
///   vertices/edges in place, marks `dirty = true`, and bumps `counter`;
/// - `tick` copies static mesh A over dynamic mesh B when `dirty`, re-inserts active footprints, and clears `dirty`.
#[test]
fn navmanager_dynamic_footprint_insert_remove_and_tick() {
    let mut mgr = NavManager::new();
    mgr.static_mesh.reset(64 * 16, 64 * 16);
    mgr.static_mesh.set_region_byte(1, 0);
    mgr.static_mesh.flood(1);
    mgr.dynamic_mesh = mgr.static_mesh.clone();

    let center = (32 * 4096, 32 * 4096);
    let fp = square_footprint(center, 4096, 2);

    // Before insert, center is walkable (region 0).
    let tri_before = mgr.dynamic_mesh.locate_hinted(center.0, center.1);
    assert_ne!(tri_before, 0);
    assert_eq!(mgr.dynamic_mesh.region(tri_before), 0);

    // Wrap check: counter = 0xff -> bump skips 0 and lands on 1 (0xa7b4c0 / 0xa7c430).
    mgr.counter = 0xff;
    mgr.insert_dynamic(&fp);
    assert_eq!(mgr.counter, 1);
    assert_eq!(mgr.word_388, (1 << 24) | 8);
    assert!(mgr.dirty);

    let verts_after_insert = mgr.dynamic_mesh.vertex_count;
    assert!(verts_after_insert > mgr.static_mesh.vertex_count);
    let tri_inside = mgr.dynamic_mesh.locate_hinted(center.0, center.1 - 0x400);
    assert_ne!(tri_inside, 0);
    assert_eq!(mgr.dynamic_mesh.region(tri_inside), 2);

    // remove_dynamic (0xa82c90): restores region 1 along the segments, keeps vertices, sets dirty & bumps counter.
    mgr.remove_dynamic(&fp);
    assert_eq!(mgr.counter, 2);
    assert_eq!(mgr.word_388, (2 << 24) | 8);
    assert!(mgr.dirty);
    assert_eq!(mgr.dynamic_mesh.vertex_count, verts_after_insert);
    let tri_after_remove = mgr.dynamic_mesh.locate_hinted(center.0, center.1 - 0x400);
    assert_eq!(mgr.dynamic_mesh.region(tri_after_remove), 1);

    // tick with empty active footprints copies A back over B, bumps counter once (no inserts ran), clears dirty.
    mgr.tick(&[]);
    assert!(!mgr.dirty);
    assert_eq!(mgr.counter, 3);
    assert_eq!(mgr.word_388, (3 << 24) | 8);
    assert_eq!(mgr.dynamic_mesh.live_bytes(), mgr.static_mesh.live_bytes());

    // Subsequent tick while clean is a no-op (0xa847e0).
    mgr.tick(&[]);
    assert_eq!(mgr.counter, 3);
}
