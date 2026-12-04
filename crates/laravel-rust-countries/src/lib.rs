//! Country data, currencies, flags, geodata, divisions, and validation rules for Laravel for Rust.
//!
//! Rust port of [`rinvex/countries`](https://github.com/rinvex/countries) v9.1.0.
//! Community package, not affiliated with Laravel.

mod provider;
mod rules;

pub use laravel_rust_countries_core::*;

pub use crate::provider::CountryServiceProvider;
pub use crate::rules::{CountryRule, CurrencyRule, INVALID_COUNTRY_MESSAGE, INVALID_CURRENCY_MESSAGE};
