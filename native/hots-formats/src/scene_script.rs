//! What the script of a map does when the editor tells it of the music, the sounds of places, the camera's bounds and the waves
//! (`hots-map-project::scene`). On ground nobody tells of anything it does nothing.

/// Put into every script of the client's own, after what the editor needs besides (`arena::sandbox_script`).
pub(crate) const SCRIPT: &str = r#"// ---- the music: as libCore_gv_mAPMapSoundtrack is filled by the game's own maps, but in the middle of a match
void TankField_Music (string lp_first, string lp_low, string lp_middle, string lp_high) {
    libCore_gv_mAPMapSoundtrack[0] = lp_first;
    libCore_gv_mAPMapSoundtrack[1] = lp_low;
    libCore_gv_mAPMapSoundtrack[2] = lp_middle;
    libCore_gv_mAPMapSoundtrack[3] = lp_high;
    SoundtrackStop(PlayerGroupAll(), c_soundtrackCategoryMusic, true);
    libSond_gv_soundtrack_MapSoundtrackIndex = 0;
    libSond_gf_SoundtrackPlayMapIntroSoundtrackForAllPlayers();
}

// ---- sounds at places: one that goes on by itself is begun once, another again and again
const int TankField_mostSounds = 24;
int TankField_sounds;
trigger TankField_Ears;
string[25] TankField_soundName;
point[25] TankField_soundAt;
fixed[25] TankField_soundEvery;
fixed[25] TankField_soundWaits;
sound[25] TankField_soundGoes;

void TankField_SoundPlays (int lp_which) {
    SoundPlayAtPointForPlayer(SoundLink(TankField_soundName[lp_which], -1), c_maxPlayers, PlayerGroupAll(), TankField_soundAt[lp_which], 2.0, 100.0, 0.0);
    TankField_soundGoes[lp_which] = SoundLastPlayed();
}

// The match goes back to before they were told of: what still sounds does not go back by itself.
void TankField_Quiet () {
    int lv_which;
    for (lv_which = 1; lv_which <= TankField_sounds; lv_which += 1) {
        SoundStop(TankField_soundGoes[lv_which], false);
    }
}

bool TankField_Ears_Func (bool testConds, bool runActions) {
    int lv_which;
    if (!runActions) {
        return true;
    }
    while (TankField_sounds > 0) {
        Wait(0.5, c_timeGame);
        for (lv_which = 1; lv_which <= TankField_sounds; lv_which += 1) {
            if (TankField_soundEvery[lv_which] > 0.0) {
                TankField_soundWaits[lv_which] -= 0.5;
                if (TankField_soundWaits[lv_which] <= 0.0) {
                    TankField_soundWaits[lv_which] = TankField_soundEvery[lv_which];
                    TankField_SoundPlays(lv_which);
                }
            }
        }
    }
    return true;
}

void TankField_Sound (string lp_name, fixed lp_x, fixed lp_y, fixed lp_every) {
    if (TankField_sounds >= TankField_mostSounds) {
        return;
    }
    TankField_sounds += 1;
    TankField_soundName[TankField_sounds] = lp_name;
    TankField_soundAt[TankField_sounds] = Point(lp_x, lp_y);
    TankField_soundEvery[TankField_sounds] = lp_every;
    TankField_soundWaits[TankField_sounds] = lp_every;
    TankField_SoundPlays(TankField_sounds);
    if (TankField_Ears == null) {
        TankField_Ears = TriggerCreate("TankField_Ears_Func");
        TriggerExecute(TankField_Ears, false, false);
    }
}

// ---- how far the camera goes: as libGame_gf_ gives it on the game's own maps (CameraSetBounds, gamelib.galaxy)
void TankField_View (fixed lp_left, fixed lp_bottom, fixed lp_right, fixed lp_top) {
    CameraSetBounds(PlayerGroupAll(), RegionRect(lp_left, lp_bottom, lp_right, lp_top), true);
}

// ---- who walks in the waves: a composition of one's own for each side (libCore_ge_MinionWaveCompositionsTypes_Custom1, _Custom2)
void TankField_WaveGroup (int lp_team, int lp_count, int lp_group, int lp_kind, string lp_unit, int lp_many) {
    int lv_wave;
    int lv_lane;
    lv_wave = lp_team + 1;
    libCore_gf_DataInitializeScalingDataForMinion(lp_unit, lp_kind);
    libCore_gv_dataMinionWaveCompositions[lv_wave].lv_numberOfGroups = lp_count;
    libCore_gv_dataMinionWaveCompositions[lv_wave].lv_groupMinionType[lp_group] = lp_kind;
    libCore_gv_dataMinionWaveCompositions[lv_wave].lv_groupMinionCount[lp_group] = lp_many;
    for (lv_lane = 1; lv_lane <= libGame_gv_laneCount; lv_lane += 1) {
        libGame_gv_laneData[lv_lane].lv_minionCompositions[lp_team] = lv_wave;
    }
}

void TankField_WaveEvery (fixed lp_seconds) {
    libCore_gv_bALMinionWaveInterval = MaxF(lp_seconds, 5.0);
}

// ---- a wall of the editor goes away: what it stood under has moved (TankField_Wall put it there)
void TankField_Unwall (string lp_unit, fixed lp_x, fixed lp_y) {
    unitgroup lv_there;
    unit lv_unit;
    int lv_left;
    lv_there = UnitGroup(lp_unit, c_playerAny, RegionCircle(Point(lp_x, lp_y), 0.5), UnitFilter(0, 0, 0, (1 << (c_targetFilterDead - 32))), 0);
    for (lv_left = UnitGroupCount(lv_there, c_unitCountAll); lv_left > 0; lv_left -= 1) {
        lv_unit = UnitGroupUnitFromEnd(lv_there, lv_left);
        if (DistanceBetweenPoints(UnitGetPosition(lv_unit), Point(lp_x, lp_y)) < 0.4) {
            UnitRemove(lv_unit);
        }
    }
}
"#;

/// The function a map's own words have to have: it is called when the map is played.
pub const ENTRY: &str = "TankField_Own";

/// Behind the map's own words: they are begun in a run of their own, so that they can wait, and whoever asks for the first of these learns whether
/// the game has taken the script at all.
const BEGINS: &str = "\nvoid TankField_OwnBegan () {\n}\n\nbool TankField_Own_Func (bool testConds, bool runActions) {\n    if (!runActions) {\n        return true;\n    }\n    TankField_Own();\n    return true;\n}\n\nvoid TankField_OwnBegins () {\n    TriggerExecute(TriggerCreate(\"TankField_Own_Func\"), false, false);\n}\n";

/// The map's own words go behind all others of its script: they can call what the client's script has.
pub fn add_own(script: &mut Vec<u8>, words: &str) -> Result<(), String> {
    if words.trim().is_empty() {
        return Ok(());
    }
    seems_whole(words)?;
    script.extend_from_slice(b"\r\n// ---- the map's own words\r\n");
    script.extend(format!("{words}{BEGINS}").replace("\r\n", "\n").replace('\n', "\r\n").bytes());
    Ok(())
}

/// What can be seen without the game's own reader of scripts: open brackets and quotes, no beginning. The line is counted from 1.
pub fn seems_whole(words: &str) -> Result<(), String> {
    let mut open: Vec<(char, usize)> = Vec::new();
    let mut has_entry = false;
    for (k, line) in words.lines().enumerate() {
        let k = k + 1;
        let mut bare = String::new();
        let mut chars = line.chars().peekable();
        let mut in_text = false;
        while let Some(c) = chars.next() {
            match c {
                '\\' if in_text => drop(chars.next()),
                '"' => in_text = !in_text,
                _ if in_text => {}
                '/' if chars.peek() == Some(&'/') => break,
                '(' | '[' | '{' => {
                    open.push((c, k));
                    bare.push(c);
                }
                ')' | ']' | '}' => {
                    let wants = match c { ')' => '(', ']' => '[', _ => '{' };
                    if open.pop().is_none_or(|(has, _)| has != wants) {
                        return Err(format!("строка {k}: лишняя «{c}»"));
                    }
                    bare.push(c);
                }
                _ => bare.push(c),
            }
        }
        if in_text {
            return Err(format!("строка {k}: не закрыта кавычка"));
        }
        if bare.trim_start().starts_with("include") {
            return Err(format!("строка {k}: чужие файлы подключать нельзя"));
        }
        let packed: String = bare.split_whitespace().collect::<Vec<_>>().join(" ").replace(" (", "(").replace("( ", "(");
        has_entry |= packed.starts_with(&format!("void {ENTRY}()"));
    }
    if let Some((c, k)) = open.pop() {
        return Err(format!("строка {k}: не закрыта «{c}»"));
    }
    if has_entry { Ok(()) } else { Err(format!("нет функции «void {ENTRY} ()»: с неё начинается свой сценарий")) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_plainly_wrong_is_found_with_its_line() {
        let good = "// скажи \"привет\nint x;\nvoid TankField_Own () {\n    x = StringLength(\"}{\");\n}\n";
        assert_eq!(seems_whole(good), Ok(()));
        let wrong = |words: &str| seems_whole(words).unwrap_err();
        assert!(wrong("void TankField_Own () {\n    x = (1;\n}\n").starts_with("строка 3: лишняя «}»"));
        assert!(wrong("void TankField_Own () {\n").starts_with("строка 1: не закрыта «{»"));
        assert!(wrong("void TankField_Own () {\n    a(\"b);\n}\n").starts_with("строка 2: не закрыта кавычка"));
        assert!(wrong("int x;").contains("нет функции"));
        assert!(wrong("include \"a\"\nvoid TankField_Own () {\n}\n").contains("чужие файлы"));
    }
    #[test]
    fn it_goes_behind_the_rest() {
        let mut script = b"a\r\n".to_vec();
        add_own(&mut script, "  \n").unwrap();
        assert_eq!(script, b"a\r\n");
        add_own(&mut script, "void TankField_Own () {\n}").unwrap();
        let script = String::from_utf8(script).unwrap();
        assert!(script.contains("void TankField_Own () {\r\n}\r\nvoid TankField_OwnBegan") && script.ends_with("}\r\n"));
    }
    #[test]
    fn its_brackets_are_even() {
        assert_eq!(seems_whole(&format!("{SCRIPT}void {ENTRY} () {{\n}}\n{BEGINS}")), Ok(()));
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
