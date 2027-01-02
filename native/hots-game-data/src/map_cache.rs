//! The game keeps the maps it has downloaded in Battle.net's cache, each under the SHA-256 of its bytes. Which file a battleground has is what
//! the replays of builds 98785 and 98858 name (`m_cacheHandles`, the last one; both builds the same): .codex-local/standalone/maps_of_replays.py.
use std::path::PathBuf;

const FILES: [(&str, &str); 19] = [
    ("battlefieldofeternity", "1860ffa5906bb6ee8054ed080a4afcefaa534d4643ce0781aad84623724442b2"),
    ("braxisholdout", "7b679467ad51fe45aad1994289177a83b8ee2244f70f98ddd082b3b4931fb500"),
    ("alteracpass", "3e5c57c8b230c4b8360ee3de4fabb3060610636cbee495cf1ebd615bf6bd2d9b"),
    ("cursedhollow", "7751c274aa96c7b58e89c757eeb89e05f28e5c369e463ec6d51bf172681bd3a9"),
    ("dragonshire", "f557190f8aaab160789272ce086b8b69d6a8037b152de150332603dae3dc098f"),
    ("gardenofterror", "0eafeccad9ccd8891a00d231816698d95fc153f5feb21cb1ad26404e3ed828be"),
    ("tombofthespiderqueen", "a713e0d47c677fd2b99f9ee8398c22a3e30cc018fcc83d1dda3c09b31f1e76c1"),
    ("skytemple", "889da151b127b6b5091a26c0395b7787a74cd3f4dea69521512cf027129a009e"),
    ("hanamuratemple", "18feff6163e7a80b571471c187ae80babce8a961f15145dc056d32e1975fdfa4"),
    ("volskayafoundry", "d952569f975d31a83e9d12d6b488589044e325ba92871aef62e104ed1859202e"),
    ("warheadjunction", "7b7a83395746a818eb7f842a7ff0a27699c93b5a9d170d1c0993a3cc0058e1d0"),
    ("blackheartsbay", "5883857eddd6f46af345eaf543168dda4f55318b3e0f4c323a15072919daa76d"),
    ("infernalshrines", "fddf3267c510a29b4ad55ada48096860054969095cf025a54f91b15fc310714e"),
    ("towersofdoom", "60f3737b16c5f687d214ad90746b0e32900ab796ddf4a907a380a7cd6037d672"),
    ("hauntedmines", "91a6bac5efa515aa4539b579ef8132cf3125e7be1906c6297216b45de0a4690b"),
    ("braxisoutpost", "38f68164766054edf9476fbf5b8b12a10032e18768b17de15fd0723272e565e4"),
    ("lostcavern", "ab9867fa3ecc52c8330553a120af5853f6673b6e42a9e393ee82dd6629fb7e93"),
    ("industrialdistrict", "0ba35ed4b9edda8c8f89fd6d328fa654bddbae5a7681ce2c6aafc1d0715916c7"),
    ("silvercity", "804e00cbe2775008db05bbbccd5b51497f981f510ea9f1606968627ef0197053"),
];
/// Those that are not among the client's thirteen battlegrounds: the name in the list, and the title the replays give.
pub const MORE: [(&str, &str); 6] = [
    ("towersofdoom", "Башни Рока"), ("hauntedmines", "Призрачные копи"), ("braxisoutpost", "Аванпост на Браксисе"),
    ("lostcavern", "Затерянный грот"), ("industrialdistrict", "Промзона"), ("silvercity", "Серебряный город"),
];

/// A file of the cache by its SHA-256.
pub fn cached(digest: &str) -> Option<PathBuf> {
    let data = std::env::var_os("ProgramData").map_or_else(|| PathBuf::from("C:\\ProgramData"), PathBuf::from);
    let folder = data.join("Blizzard Entertainment\\Battle.net\\Cache").join(digest.get(..2)?).join(digest.get(2..4)?);
    Some(folder.join(format!("{digest}.s2ma"))).filter(|path| path.is_file())
}
/// All of them that this computer has.
pub fn all() -> impl Iterator<Item = PathBuf> {
    FILES.iter().filter_map(|file| cached(file.1))
}
/// The battleground's file; `name` has only small letters and digits. None: the game has not downloaded it on this computer yet.
pub fn cached_map(name: &str) -> Option<PathBuf> {
    cached(FILES.iter().find(|file| file.0 == name)?.1)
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
