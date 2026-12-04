//! Rust port of rinvex/countries: TODO: one sentence on what laravel-rust-countries does.
//!
//! Upstream: <https://github.com/rinvex/countries>
//!
//! ```
//! assert_eq!(laravel_rust_countries::version(), env!("CARGO_PKG_VERSION"));
//! ```
#![forbid(unsafe_code)]
#![deny(missing_docs)]

/// The version of this crate.
///
/// ```
/// assert!(!laravel_rust_countries::version().is_empty());
/// ```
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[cfg(test)]
mod tests {
    #[test]
    fn version_is_set() {
        assert_eq!(super::version(), env!("CARGO_PKG_VERSION"));
    }
}
