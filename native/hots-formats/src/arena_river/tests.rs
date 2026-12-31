use super::*;
use crate::stormmap::{parse_map_players, MapInfo, TerrainCellFlags, TerrainCliffLevels, TerrainDocument, TextureMasks};
use hots_game_data::Blob;

#[test]
fn our_own_readers_read_the_river() {
    let all = members(&River::default());
    let blob = |name: &str| Blob::from_vec(all.iter().find(|m| m.name == name).unwrap().bytes.clone());
    let info = MapInfo::parse(&blob("MapInfo")).unwrap();
    assert_eq!(([info.width, info.height], info.playable_bounds), (SIZE, SQUARE));
    assert_eq!(parse_map_players(&blob("MapInfo")).unwrap().len(), 14);
    let land = Land::new(false);
    let ground = TerrainDocument::parse(&blob("t3Terrain.xml"), &blob("t3HeightMap")).unwrap();
    for (i, h) in ground.heights.iter().enumerate() {
        let p = [(i % (SIZE[0] as usize + 1)) as f32, (i / (SIZE[0] as usize + 1)) as f32];
        assert!((h - land.height(p)).abs() < 0.001, "{p:?}: {h}");
    }
    assert_eq!(TerrainCellFlags::parse(&blob("t3CellFlags")).unwrap().hidden_count(), 0);
    assert_eq!(TerrainCliffLevels::parse(&blob("t3SyncCliffLevel")).unwrap().level(3, 3), 1);
    assert_eq!(TextureMasks::parse(&blob("t3TextureMasks")).unwrap().layers.len(), 8);
}

/// From the first players' start one gets to every place the lanes and paths go to and to all buildings, and not out of the square.
#[test]
fn all_ways_lead_to_each_other() {
    let land = Land::new(false);
    let [w, h] = SIZE.map(|n| n as usize);
    let free = |x: usize, y: usize| !land.blocked([x as f32 + 0.5, y as f32 + 0.5]);
    let (mut seen, mut next) = (vec![false; w * h], vec![(43usize, 55usize)]);
    while let Some((x, y)) = next.pop() {
        if std::mem::replace(&mut seen[y * w + x], true) { continue }
        assert!(x > 25 && x < 215 && y > 25 && y < 215, "out at {x} {y}");
        for (x, y) in [(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)] {
            if free(x, y) && !seen[y * w + x] { next.push((x, y)) }
        }
    }
    let near = |p: P, far: i32| (-far..=far).any(|dx| (-far..=far).any(|dy| seen[(p[1] as i32 + dy) as usize * w + (p[0] as i32 + dx) as usize]));
    for line in land.ways() {
        for d in line { assert!(land.outside([d[0], d[1]]) > -1.5 || near([d[0], d[1]], 1), "cut off: {} {}", d[0], d[1]) }
    }
    for slot in 0..10 { let p = things::start_of(slot); assert!(near(p, 0), "start at {p:?}") }
    for p in things::halls() { assert!(near(p, 6), "hall at {p:?}") }
}
