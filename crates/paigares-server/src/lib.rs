//! The Paigares server: the pen UI's API, recognition with local models, LaTeX, and sync between
//! devices. The same router runs as the home server and inside the app.

pub mod app;
pub mod cleanup;
pub mod export;
pub mod launch;
pub mod models;
pub mod recognize;
pub mod sync_api;
pub mod sync_client;
