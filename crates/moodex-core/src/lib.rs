//! moodex-core - domain types and pure logic; performs no I/O.
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))] // tests may unwrap

pub mod error;
pub mod matching;
pub mod model;
pub mod paths;
pub mod playtime;
pub mod query;
pub mod scan;
pub mod session;
pub mod stats;
pub mod text;

pub use error::CoreError;
pub use model::*;
