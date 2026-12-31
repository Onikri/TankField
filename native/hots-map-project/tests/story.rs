//! The film before a map is played.
use hots_map_project::*;

fn shots() -> Vec<Shot> {
    let of = |x: f64, turn: f64, flies: f64| Shot { at: At::of(x, 10.0), turn: Angle::of(turn), flies: Fixed::of(flies), stays: Fixed::of(2.0), ..Shot::default() };
    vec![of(0.0, 350.0, 9.0), of(10.0, 10.0, 4.0), of(40.0, 90.0, 0.0)]
}
#[test]
fn it_stays_flies_and_cuts() {
    let shots = shots();
    assert_eq!(story::length(&shots), 10.0);
    let at = |seconds: f64| story::seen_at(&shots, seconds).map(|(k, seen)| (k, seen.at[0], seen.turn.rem_euclid(360.0).round()));
    assert_eq!(at(1.9), Some((0, 0.0, 350.0)));
    // half way: the short way round, over north
    assert_eq!(at(4.0), Some((1, 5.0, 0.0)));
    assert_eq!(at(7.9).map(|seen| seen.1), Some(10.0));
    assert_eq!(at(8.1), Some((2, 40.0, 90.0)));
    assert_eq!(at(10.0), None);
    assert_eq!(story::seen_at(&[], 0.0), None);
}
#[test]
fn it_is_kept_with_the_map() {
    let folder = std::env::temp_dir().join(format!("hots-map-story-{}", std::process::id()));
    let mut project = Project::new("Проба", "arena", At::of(96.0, 84.0));
    project.intro = shots();
    project.intro[1].text = "Захватите лагерь".to_owned();
    project.put(&Kinds::default(), vec![Thing { duty: Some(Duty { habit: Habit::Round, way: vec![At::of(3.0, 1.5)], many: 4, again: Fixed::of(20.0), ..Duty::default() }), ..Thing::unit("StormPig", 0, At::of(80.0, 80.0), Angle::default()) }]);
    project.save(&folder).expect("written");
    let read = Project::open(&folder).expect("read");
    std::fs::remove_dir_all(&folder).expect("removed");
    assert_eq!(read.intro, project.intro);
    assert_eq!(read.things().map(|thing| thing.1.duty.clone()).collect::<Vec<_>>(), project.things().map(|thing| thing.1.duty.clone()).collect::<Vec<_>>());
}
