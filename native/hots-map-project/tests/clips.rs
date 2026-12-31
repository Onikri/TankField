//! A group with its rules goes to another place of the map, and back into a file.
use hots_map_project::*;

#[test]
fn a_groups_rules_go_with_it() {
    let mut map = Project::new("Проба", "tank-field", At::of(50.0, 50.0));
    let kinds = Kinds::default();
    let (_, ids) = map.put(&kinds, vec![Thing::unit("VehicleDragon", 0, At::of(20.0, 20.0), Angle::of(270.0)), Thing::unit("TownMercCampCaptureBeacon", 0, At::of(26.0, 20.0), Angle::of(270.0))]);
    let rule = |text: String| serde_json::from_str::<Rule>(&text).unwrap();
    map.rules.push(rule(format!(r#"{{"id":4,"when":{{"taken":{{"what":{},"who":"any"}}}},"does":[{{"opens":{{"what":{},"who":"blue"}}}}]}}"#, ids[1].0, ids[0].0)));
    // of no thing of theirs: it stays where it is
    map.rules.push(rule(r#"{"id":5,"when":"begins","does":[{"says":{"text":"a","seconds":3}}]}"#.into()));
    let clip = Clip::of(&map, &ids);
    let kept: Clip = serde_json::from_str(&serde_json::to_string(&clip).unwrap()).unwrap();
    assert_eq!(kept, clip);
    let at = At::of(70.0, 40.0);
    let (_, new) = map.put(&kinds, clip.at(at));
    let rules = clip.rules_for(at, &new);
    assert_eq!(rules.len(), 1);
    let mut rule = rules[0].clone();
    assert_eq!(rule.things().iter().map(|id| **id).collect::<Vec<_>>(), [new[1], new[0]]);
    // one of them was not put: rules without their thing are no rules
    assert!(clip.rules_for(at, &new[..1]).is_empty());
    // a clip of one of the two takes no rule that names the other
    assert!(Clip::of(&map, &ids[..1]).rules_for(at, &new[..1]).is_empty());
}
