//! Rooms of the network sandbox. A coach opens one, his pupils come by an invitation. The server puts what everybody does into one order and
//! closes a frame for every loop of the match; every client runs the match itself and does the loop T by the frame T alone.
pub mod client;
pub mod invite;
pub mod room;
pub mod server;
pub mod team;
pub mod wire;
