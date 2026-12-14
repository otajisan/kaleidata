//! Core of kaleidata.
//!
//! This crate turns input bytes into chart definitions (`ChartSpec`). It never
//! performs I/O: it does not touch files, the network, clocks or global random
//! number generators. Callers (wasm, cli, server) own all of those.

#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod error;

pub use error::{Error, Result};

/// Returns the version of `kaleidata-core`.
///
/// Front ends use this to confirm which core they are talking to.
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_matches_package_version() {
        assert_eq!(version(), env!("CARGO_PKG_VERSION"));
    }

    #[test]
    fn version_is_semver_like() {
        let parts: Vec<&str> = version().split('.').collect();
        assert_eq!(parts.len(), 3);
        assert!(parts.iter().all(|p| p.parse::<u64>().is_ok()));
    }
}
