//! Framework-free country data, currencies, flags, geodata, and divisions for Rust.
//!
//! Rust port of [`rinvex/countries`](https://github.com/rinvex/countries) v9.1.0.
//! Community package, not affiliated with Laravel.

mod country;
mod data;
mod error;
mod loader;
mod where_eval;

pub use crate::country::Country;
pub use crate::error::CountryError;
pub use crate::loader::{
    countries, countries_hydrated, countries_long, countries_long_hydrated, country, country_raw, currencies,
    currencies_long, is_valid_country, is_valid_currency, where_countries, where_eq,
};
pub use crate::where_eval::{WhereKey, WhereOp};
