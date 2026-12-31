//! room-server [--listen 0.0.0.0:7777] [--host NAME:PORT] [--data FOLDER] [--rooms N] [--pass-file FILE] [--teams]
//! `--teams`: teams and their matches live here too, in FOLDER/teams.
//! Prints the address the clients are given.
use hots_room::{
    invite::Invite,
    server::{listen, Identity, Rules},
};
fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let args: Vec<String> = std::env::args().collect();
    let option = |name: &str| args.iter().position(|a| a == name).and_then(|k| args.get(k + 1).cloned());
    let at = option("--listen").unwrap_or("0.0.0.0:7777".into());
    let data = std::path::PathBuf::from(option("--data").unwrap_or("room-data".into()));
    let identity = Identity::of(&data)?;
    let mut rules = Rules::default();
    if let Some(n) = option("--rooms") {
        rules.rooms = n.parse()?;
    }
    if let Some(file) = option("--pass-file") {
        rules.pass = std::fs::read_to_string(file)?.trim().to_owned();
    }
    if args.iter().any(|a| a == "--teams") {
        rules.teams = Some(hots_room::team::desk::Rules::of(data.join("teams"), rules.pass.clone()));
    }
    let server = Invite { host: option("--host").unwrap_or(at.clone()), code: String::new(), print: identity.fingerprint() };
    let runtime = tokio::runtime::Runtime::new()?;
    runtime.block_on(async {
        let endpoint = listen(at.parse()?, identity, rules)?;
        println!("server {server}");
        let _ = tokio::signal::ctrl_c().await;
        endpoint.close(0u32.into(), b"");
        endpoint.wait_idle().await;
        Ok(())
    })
}
