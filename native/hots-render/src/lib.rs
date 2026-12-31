//! Native HotS asset decoding and GPU scene primitives.
//!
//! The crate consumes seekable streams supplied by `hots-game-data`; it does
//! not know about extracted folders and never requires a copied asset mirror.

mod m3;

pub use m3::{M3Asset, M3Error, M3Header, M3Section, SectionReference};
