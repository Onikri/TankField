//! What our own grounds and training maps add to the minds of the heroes: marks (behaviors that do nothing by themselves) and one node of the think
//! tree. The recordings of the game play on the game's own files and know none of it.
//!
//! The engine's side is play/tactics.rs (`Command::Mark`, level 14) and play/hands.rs: a hero whose hands are led there carries `TankFieldHands`,
//! and the tree then only casts its abilities; the ways and the shots are not its own meanwhile.
use crate::mpq_write::Member;

const MARKS: [&str; 5] = ["TankFieldMaster", "TankFieldHunter", "TankFieldPrey", "TankFieldHands", "TankFieldRests"];
const BEHAVIORS: &str = r"Base.StormData\GameData\BehaviorData.xml";
/// Every tree of a hero takes this one in, and all it does in the game is to take in AI/HeroBase.aitree.
const TREE: &str = r"Base.StormData\AI\HeroMutator.aitree";
const LIST: &str = "ComponentList.StormComponents";
/// 0404FCA4F12FA6C8 is `True AI`, C8C1718B7484860F its choice of goals: after the abilities and before every step of its own.
const GATE: &str = r#"  <mod id="0404FCA4F12FA6C8">
    <insertChild id="7A4B000000000001" before="C8C1718B7484860F" />
  </mod>
  <node name="The hands are busy" type="UnitHasBehavior" id="7A4B000000000001">
    <property name="Unit" valueSource="intrinsic" value="Self" />
    <property name="Behavior" valueSource="literal" value="TankFieldHands" />
  </node>
"#;

/// Into the files of a map, whatever it brings itself. A second time changes nothing.
pub fn add(members: &mut Vec<Member>) {
    let marks: String = MARKS
        .iter()
        .map(|name| format!("    <CBehaviorBuff id=\"{name}\">\n        <BehaviorFlags index=\"Permanent\" value=\"1\"/>\n        <BehaviorFlags index=\"EnabledWhileDead\" value=\"1\"/>\n    </CBehaviorBuff>\n"))
        .collect();
    put(members, BEHAVIORS, "</Catalog>", &marks, "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<Catalog>\n");
    put(members, TREE, "</tree>", GATE, "<?xml version=\"1.0\" encoding=\"us-ascii\"?>\n<tree>\n  <include file=\"AI/HeroBase.aitree\" />\n");
    put(members, LIST, "</Components>", "    <DataComponent Type=\"gada\">GameData</DataComponent>\n", "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<Components>\n");
}

/// Before the end of the file of this name; `head`: how it begins where the map has none.
fn put(members: &mut Vec<Member>, name: &str, end: &str, more: &str, head: &str) {
    let plain = |name: &str| name.replace('/', "\\").to_ascii_lowercase();
    let Some(member) = members.iter_mut().find(|m| plain(&m.name) == plain(name)) else {
        members.push(Member { name: name.into(), bytes: format!("{head}{more}{end}\n").into_bytes() });
        return;
    };
    let has = |what: &str| member.bytes.windows(what.len()).any(|w| w == what.as_bytes());
    let known = more.trim_start().split(['\n', '>']).next().unwrap_or(more);
    if has(known) {
        return;
    }
    if let Some(at) = member.bytes.windows(end.len()).rposition(|w| w == end.as_bytes()) {
        member.bytes.splice(at..at, more.bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_map_with_and_without_its_own_data() {
        let mut members = vec![
            Member { name: LIST.into(), bytes: b"<Components>\r\n    <DataComponent Type=\"info\">DocumentInfo</DataComponent>\r\n</Components>".to_vec() },
            Member { name: "base.stormdata/gamedata/BehaviorData.xml".into(), bytes: b"<Catalog><CBehaviorBuff id=\"Own\"/></Catalog>".to_vec() },
        ];
        add(&mut members);
        let once: Vec<_> = members.iter().map(|m| (m.name.clone(), m.bytes.clone())).collect();
        add(&mut members);
        assert_eq!(once, members.iter().map(|m| (m.name.clone(), m.bytes.clone())).collect::<Vec<_>>());
        let text = |k: usize| String::from_utf8(members[k].bytes.clone()).unwrap();
        assert_eq!(members.len(), 3);
        assert!(text(0).contains("Type=\"gada\"") && text(0).trim_end().ends_with("</Components>"));
        assert!(text(1).contains("id=\"Own\"") && MARKS.iter().all(|m| text(1).contains(m)));
        assert!(text(2).contains("AI/HeroBase.aitree") && text(2).contains("TankFieldHands"));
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
