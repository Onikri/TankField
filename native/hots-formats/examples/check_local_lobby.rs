use hots_formats::{stormreplay::{LocalLobby,ReplaySchema},stormmap::MapInfo};
use hots_game_data::StormMapStorage;
use std::{fs,path::Path};
fn main()->Result<(),Box<dyn std::error::Error>> {
    let dest=std::env::args().nth(1).unwrap();
    let schema:ReplaySchema=serde_json::from_slice(&fs::read(".codex-local/reports/replay-m0/protocol94083.json")?)?;
    for (name,path) in [("arena",".codex-local/engine-live/maps/heroes/singleplayermaps/(10)tankfield.stormmap"),("boe","../hots_release_stormmaps/Battlefield.of.Eternity.stormmap")] {
        let map=StormMapStorage::open(path)?;
        let header=map.read_member("DocumentHeader")?;
        let info=MapInfo::parse(&map.read_member("MapInfo")?)?;
        let file=format!("Heroes/SinglePlayerMaps/{name}.StormMap");
        let here=Path::new(&dest).join("maps").join(&file);
        fs::create_dir_all(here.parent().unwrap())?;
        fs::copy(path,here)?;
        let lobby=LocalLobby {build:98785,map:&file,title:name,map_checksum:u32::from_le_bytes(header.bytes()[28..32].try_into()?),size:[info.width,info.height],seed:8421,hero:"Jaina",mods:&[]};
        fs::write(Path::new(&dest).join(format!("{name}.local")),lobby.encode(&schema)?)?;
    }
    Ok(())
}
