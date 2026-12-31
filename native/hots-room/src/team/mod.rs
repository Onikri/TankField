//! Teams: who is in them and as what, the matches they gather, who calls whom to play. They live behind the port of the rooms and speak a protocol of
//! their own (`wire::ALPN`), so rooms of older programs notice nothing. See docs/handover/teams.md.
pub mod client;
pub mod desk;
pub mod server;
pub mod wire;
