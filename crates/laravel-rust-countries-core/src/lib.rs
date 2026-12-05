//! Country data for Rust: every country of ISO 3166-1 with its names, codes, currencies,
//! geography, dialling codes and more, plus its flags, outlines, divisions and translations.
//!
//! A port of [`rinvex/countries`](https://github.com/rinvex/countries) v9.1.0, checked against
//! that package by the conformance fixtures in the repository. All data is embedded at compile
//! time: nothing is read from disk at run time. Community package, not affiliated with Laravel.
//!
//! - A country by its code: [`country`] (hydrated) or [`country_raw`] (attributes only).
//! - Every country: [`countries`] for the short list, [`countries_long`] for all attributes.
//! - A selection: [`where_countries`] filters the long list on any attribute.
//! - Currencies: [`currencies`] and [`currencies_long`]; validation: [`is_valid_country`] and
//!   [`is_valid_currency`].
//!
//! Flags, outlines, divisions, translations, time zones and locales each have a Cargo feature of
//! the same name; all are on by default.
//!
//! ```
//! use laravel_rust_countries_core::{WhereOp, countries, country, currencies, where_countries};
//!
//! let egypt = country("eg")?;
//! assert_eq!(egypt.name(), Some("Egypt"));
//! assert_eq!(egypt.capital(), Some("Cairo"));
//! assert_eq!(egypt.calling_code(), Some("20"));
//! assert_eq!(egypt.currency(None).map(|currency| &currency["iso_4217_code"]), Some(&"EGP".into()));
//!
//! assert_eq!(countries().len(), 250);
//! assert_eq!(countries()["eg"]["name"], "Egypt");
//!
//! let africa = where_countries("geo.region", WhereOp::Eq, "Africa");
//! assert_eq!(africa.len(), 59);
//! assert!(africa.contains_key("eg"));
//!
//! assert!(currencies().contains("EUR"));
//! # Ok::<(), laravel_rust_countries_core::CountryError>(())
//! ```

mod country;
mod data;
mod error;
mod loader;
mod lookup;
mod where_eval;

pub use crate::country::Country;
pub use crate::error::CountryError;
pub use crate::loader::{
    countries, countries_hydrated, countries_long, countries_long_hydrated, country, country_raw, currencies,
    currencies_long, is_valid_country, is_valid_currency, where_countries, where_eq,
};
pub use crate::where_eval::{WhereKey, WhereOp};

// The public API uses this crate's map type, so callers don't have to depend on it themselves.
pub use indexmap;

// The README's example runs as a doctest, so it can't go stale.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
#[allow(dead_code)]
pub struct __Readme;
