//! moodex-rawg - RAWG client: key never in the binary, cached, bounded.
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))] // tests may unwrap

mod client;
mod error;
mod wire;

pub use client::{CacheEntry, Endpoint, HttpCache, KeySource, RawgClient, RawgConfig};
pub use error::RawgError;
pub use wire::{Page, RawgGameDetail};
