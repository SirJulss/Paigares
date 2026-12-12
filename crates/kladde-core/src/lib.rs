//! Kladde's notebooks on disk, full-text search over them, and keeping them the same on several
//! devices. No network code: the home server and the app both build on this.

pub mod replica;
pub mod search;
pub mod store;
pub mod sync;
