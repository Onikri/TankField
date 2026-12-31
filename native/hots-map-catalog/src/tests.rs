use super::*;

#[test]
fn words_and_search() {
    assert_eq!(
        names::words("Storm_Doodad_KingsCrest_MineTracks_08"),
        ["storm", "doodad", "kings", "crest", "mine", "tracks", "08"]
    );
    assert_eq!(
        names::label("Storm_Doodad_KingsCrest_Fence_Iron", "Заборы и стены"),
        "Железная ограда"
    );
    assert_eq!(names::label("Storm_Doodad_KingsCrest_MineTracks", "Рельсы и дороги"), "Рельсы");
    assert_eq!(names::label("Storm_Doodad_RavenCourt_WatchTower", "Мелочи"), "дозорный, башня", "one nobody has written yet");
    assert_eq!(search("ЖЕЛТЫЙ ёж"), "желтый еж");
    assert_eq!(
        names::theme("Storm_Doodad_KingsCrest_Fence", ""),
        "Королевский гребень"
    );
}

#[test]
fn joins_only_related_pieces() {
    let family = |name| names::set(name, "Заборы и стены");
    assert_eq!(
        family("Fence_Iron_Corner_02"),
        family("Fence_Iron_Straight_01")
    );
    assert_ne!(family("Fence_Iron_Start"), family("Fence_Wood_End"));
    assert_eq!(names::set("Tree_01", "Деревья"), None);
}

#[test]
fn reads_model_extents_and_rejects_bad_data() {
    let mut bytes = vec![0u8; 216];
    bytes[0..4].copy_from_slice(b"43DM");
    for (offset, number) in [
        (4, 200u32),
        (8, 1),
        (12, 1),
        (16, 0),
        (204, 32),
        (208, 1),
        (212, 30),
    ] {
        bytes[offset..offset + 4].copy_from_slice(&number.to_le_bytes());
    }
    bytes[200..204].copy_from_slice(b"LDOM");
    for (i, value) in [0.0f32, -1.0, 0.0, 4.0, 1.0, 0.2, 2.4].iter().enumerate() {
        bytes[168 + 4 * i..172 + 4 * i].copy_from_slice(&value.to_le_bytes());
    }
    assert_eq!(
        bounds(&bytes).unwrap(),
        ([[0.0, -1.0, 0.0], [4.0, 1.0, 0.2]], 2.4)
    );
    assert!(bounds(&bytes[..100]).is_err());
    bytes[168..172].copy_from_slice(&f32::NAN.to_le_bytes());
    assert!(bounds(&bytes).is_err());
}

/// A raven stands on one cell and flies over forty.
#[test]
fn a_model_takes_what_it_takes_while_it_stands() {
    const LIST: usize = 200;
    let mut bytes = vec![0u8; 464];
    let mut put = |at: usize, number: u32| bytes[at..at + 4].copy_from_slice(&number.to_le_bytes());
    for (at, number) in [(4, 400u32), (8, 4), (12, 1), (16, 0), (32 + 16, 2), (32 + 20, 1)] {
        put(at, number);
    }
    // the sections: where they are, how many entries, the version
    for (k, row) in [[32u32, 1, 30], [LIST as u32, 2, 2], [384, 4, 0], [388, 6, 0]].into_iter().enumerate() {
        (0..3).for_each(|i| put(404 + 16 * k + 4 * i, row[i]));
    }
    let bounds_of = |put: &mut dyn FnMut(usize, u32), at: usize, all: [f32; 7]| all.into_iter().enumerate().for_each(|(i, x)| put(at + 4 * i, x.to_bits()));
    let (flies, stands) = ([-20.0f32, -8.0, 0.0, 20.0, 8.0, 12.0, 22.0], [-0.25f32, -0.5, 0.0, 0.25, 0.75, 0.5, 0.5]);
    bounds_of(&mut put, 168, flies);
    for (k, (name, length, all)) in [(2u32, 4u32, flies), (3, 6, stands)].into_iter().enumerate() {
        (put(LIST + 92 * k + 8, length), put(LIST + 92 * k + 12, name));
        bounds_of(&mut put, LIST + 92 * k + 52, all);
    }
    for (k, tag) in [b"LDOM", b"SQES", b"RAHC", b"RAHC"].into_iter().enumerate() {
        bytes[400 + 16 * k..404 + 16 * k].copy_from_slice(tag);
    }
    bytes[0..4].copy_from_slice(b"43DM");
    bytes[384..388].copy_from_slice(b"Fly\0");
    bytes[388..394].copy_from_slice(b"Stand\0");
    assert_eq!(bounds(&bytes).unwrap(), ([[-0.25, -0.5, 0.0], [0.25, 0.75, 0.5]], 0.5));
    // only a plain stand counts, not a look about or a cover
    bytes[388..394].copy_from_slice(b"Stood\0");
    assert_eq!(bounds(&bytes).unwrap(), ([[-20.0, -8.0, 0.0], [20.0, 8.0, 12.0]], 22.0));
}

#[test]
fn theme_does_not_classify_the_object() {
    for theme in ["KingsCrest", "WinterCrest", "Heaven2"] {
        let name = format!("Storm_Doodad_{theme}_Barrel");
        assert_eq!(names::section(Kind::Decor, &name), "Мелочи");
        assert_eq!(names::label(&name, "Мелочи"), "Бочка");
    }
    let name = "Storm_Doodad_KingsCrest_Barnacles";
    assert_eq!(names::label(name, "Мелочи"), "Морские жёлуди");
    assert_eq!(
        names::section(Kind::Decor, "Storm_Doodad_KingsCrest_Crest"),
        "Знаки и статуи"
    );
}

#[test]
fn written_names_are_whole() {
    let mut seen = std::collections::HashSet::new();
    for line in include_str!("labels.txt").lines() {
        let (key, label) = line.split_once(' ').unwrap();
        assert!(seen.insert(key), "{key} twice");
        assert!(key.trim_end_matches('*').chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()), "{key}");
        assert!(label.chars().next().unwrap().is_uppercase(), "{line}");
    }
    assert_eq!(names::label("Storm_Doodad_KingsCrest_RavenCourt_Jungle_DD", ""), "Чаща Вороньего двора DD");
    assert_eq!(names::label("StormWinterVeilVictorySnowfall", ""), "Снегопад");
}
