//! Country data and validation rules for Laravel for Rust.
//!
//! A port of [`rinvex/countries`](https://github.com/rinvex/countries) v9.1.0: everything of
//! [`laravel_rust_countries_core`], plus the package's two validation rules, [`CountryRule`] and
//! [`CurrencyRule`]. The data is embedded at compile time, and the conformance fixtures in the
//! repository check it against the PHP package.
//!
//! Community package, not affiliated with Laravel.
//!
//! ```
//! use laravel::validation::{Rule, Rules, Validate};
//! use laravel_rust_countries::{CountryRule, CurrencyRule, WhereOp, country, where_countries};
//!
//! #[derive(Debug, Validate)]
//! #[validate(anyone)]
//! struct Checkout {
//!     #[validate(required, CountryRule)]
//!     country: String,
//!     #[validate(required, CurrencyRule)]
//!     currency: String,
//! }
//!
//! # async fn example() -> Result<(), Box<dyn std::error::Error>> {
//! assert!(Checkout { country: "BE".into(), currency: "eur".into() }.validate().await.is_ok());
//!
//! let egypt = country("eg")?;
//! assert_eq!(egypt.calling_code(), Some("20"));
//! assert_eq!(where_countries("geo.continent.*", WhereOp::Eq, vec!["Africa"]).len(), 58);
//!
//! // The same rule, for input that isn't a struct:
//! let rules = Rules::new().field("country", [Rule::from(CountryRule::new())]);
//! let mut input = serde_json::Map::new();
//! input.insert("country".to_owned(), serde_json::json!("BE"));
//! assert!(rules.validate(&input).await.is_ok());
//! # Ok(())
//! # }
//! ```
//!
//! PHP registers the rules by name, to write `'country'` in a rules array. Laravel for Rust has no
//! such registry: a rule is a type, used on a field as above or passed to
//! [`Rules::field`](laravel::validation::Rules::field).
// The README and the guides live in the repository, and their code blocks run as doctests of the
// crate, so they can't go stale. build.rs sets `user_docs` when the files are there: a packaged
// crate ships without them. The guides call the methods of every feature, so they run only when
// all six are on.
#![cfg_attr(
    all(
        doctest,
        user_docs,
        feature = "divisions",
        feature = "flags",
        feature = "geodata",
        feature = "translations",
        feature = "timezones",
        feature = "locales"
    ),
    doc = include_str!("../../../README.md"),
    doc = include_str!("../../../docs/index.md"),
    doc = include_str!("../../../docs/getting-started.md"),
    doc = include_str!("../../../docs/migrating-from-php.md")
)]

pub use laravel_rust_countries_core::*;

mod rules;

pub use crate::rules::{CountryRule, CurrencyRule, INVALID_COUNTRY_MESSAGE, INVALID_CURRENCY_MESSAGE};
