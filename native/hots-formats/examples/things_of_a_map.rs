//! What stands near the units of a kind on one of the game's own maps, for measuring how its camps are laid: the places alone, nothing is kept.
//! things_of_a_map MAP KIND[,KIND...] [RADIUS] [doodads]
use hots_game_data::StormMapStorage;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let map = StormMapStorage::open(&args[0])?;
    let objects = String::from_utf8_lossy(map.read_member("Objects")?.bytes()).into_owned();
    let field = |line: &str, name: &str| line.split_once(&format!("{name}=\"")).and_then(|(_, rest)| rest.split_once('"')).map(|(value, _)| value.to_owned());
    let mut all = Vec::new();
    for line in objects.lines().filter(|line| line.contains("Position=\"")) {
        let place: Vec<f64> = field(line, "Position").unwrap_or_default().split(',').filter_map(|x| x.parse().ok()).collect();
        let name = ["UnitType", "Type", "Name"].iter().find_map(|key| field(line, key)).unwrap_or_default();
        let named = field(line, "Name").unwrap_or_default();
        let angle = field(line, "Angle").and_then(|x| x.parse::<f64>().ok()).unwrap_or(0.0).to_degrees();
        let (kind, id) = (line.trim().split_whitespace().next().unwrap_or_default().to_owned(), field(line, "Id").unwrap_or_default());
        if place.len() >= 2 {
            all.push((kind, id, name, named, [place[0], place[1]], angle));
        }
    }
    println!("{} things", all.len());
    let radius: f64 = args.get(2).and_then(|x| x.parse().ok()).unwrap_or(9.0);
    let doodads = args.get(3).is_some();
    for wanted in args[1].split(',') {
        for one in all.iter().filter(|one| one.2.contains(wanted) || one.3.contains(wanted)) {
            println!("== {} {} {} {:?} {:.0}", one.1, one.2, one.3, one.4, one.5);
            for other in all.iter().filter(|other| (doodads || other.0 != "<ObjectDoodad") && (other.4[0] - one.4[0]).hypot(other.4[1] - one.4[1]) < radius && other.1 != one.1) {
                println!("   {} {} {} {:+.2} {:+.2} {:.0}", other.0, other.2, other.3, other.4[0] - one.4[0], other.4[1] - one.4[1], other.5);
            }
        }
    }
    Ok(())
}
