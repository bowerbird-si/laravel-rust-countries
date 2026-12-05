# laravel-rust-countries

Rust port of [`rinvex/countries`](https://github.com/rinvex/countries): ISO 3166-1 country data, ISO 4217 currencies and two validation rules for Laravel for Rust.

Look up any of 250 countries by its two-letter code and read its names, ISO codes, currencies, languages,
calling codes, borders, geography, flag, outline, administrative divisions, translations, time zones and
locales. Filter countries with the operators of PHP's `CountryLoader::where`, list currencies, and
validate country and currency codes in forms.

```rust
use laravel_rust_countries::{CountryError, country, where_eq};

fn main() -> Result<(), CountryError> {
    let egypt = country("eg")?;
    assert_eq!(egypt.capital(), Some("Cairo"));
    assert_eq!(egypt.calling_code(), Some("20"));

    assert_eq!(where_eq("geo.region", "Africa").len(), 59);
    Ok(())
}
```

The data is that of rinvex/countries v9.1.0, compiled into the binary. The tests compare the crate with
fixtures that the PHP package itself generates.

## Pages

1. [Getting started](getting-started.md): install, look up and filter countries, currencies, validation.
2. [The data and Cargo features](data-and-features.md): where the data comes from, the three lists, the
   optional datasets, time zones and locales.
3. [Migrating from PHP](migrating-from-php.md): each PHP call and its Rust equivalent, and the
   differences.

## Two crates

- `laravel-rust-countries-core`: the data and functions, without the framework, for any Rust program.
- `laravel-rust-countries`: all of the core crate, re-exported, plus `CountryRule` and `CurrencyRule` for
  Laravel for Rust's validator.

Community package, not affiliated with Laravel.
