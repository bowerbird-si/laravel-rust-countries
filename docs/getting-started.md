# Getting started

This page shows how to install laravel-rust-countries, look up and filter countries, list currencies and validate codes.

## Install

```toml
[dependencies]
laravel-rust-countries = { git = "https://github.com/bowerbird-si/laravel-rust-countries" }
```

Six datasets are Cargo features, all on by default. To leave the data you don't use out of the binary,
turn the defaults off and pick what you need:

```toml
[dependencies]
laravel-rust-countries = { git = "https://github.com/bowerbird-si/laravel-rust-countries", default-features = false, features = ["flags"] }
```

| Feature | Adds |
| --- | --- |
| `divisions` | `Country::divisions()` and `Country::division()` |
| `flags` | `Country::flag()`: the flag as an SVG string |
| `geodata` | `Country::geojson()`: the country's outline as a GeoJSON string |
| `translations` | `Country::translations()` and `Country::translation()` |
| `timezones` | `Country::timezones()`: IANA identifiers such as `Africa/Cairo` |
| `locales` | `Country::locales()`: ICU locale identifiers |

Names, codes, currencies, dialling, geography and the `extra` fields are always available.

## Look up a country

`country` takes an ISO 3166-1 alpha-2 code, in any case, and returns a `Country`:

```rust
use laravel_rust_countries::{CountryError, country};

fn main() -> Result<(), CountryError> {
    let egypt = country("eg")?;

    println!("{}", egypt.name().unwrap_or_default());        // Egypt
    println!("{}", egypt.iso_alpha3().unwrap_or_default());  // EGY
    println!("{}", egypt.capital().unwrap_or_default());     // Cairo
    println!("{:?}", egypt.calling_code());                  // Some("20")

    Ok(())
}
```

An unknown code returns `CountryError::InvalidCountry`. Getters return `Option`: `None` when the data has
no value of the expected type. To read any field by its dot path, use `get`:

```rust
let region = egypt.get("geo.region");          // Option<&serde_json::Value>
```

`country_raw` returns the attributes as a map without building a `Country`.

## List and filter countries

```rust
use laravel_rust_countries::{WhereOp, countries, countries_long_hydrated, where_countries, where_eq};

let all = countries();                          // 250 entries, keyed by lowercase code
let detailed = countries_long_hydrated()?;      // every field, as Country values

let african = where_eq("geo.region", "Africa");
let eu = where_countries("extra.eu_member", WhereOp::StrictEq, true);
let euro_only = where_countries("currency.*.iso_4217_code", "=", vec!["EUR"]);
```

`where_countries` and `where_eq` filter the long list. Keys use dot notation with `*` wildcards. The
operator is a `WhereOp` or PHP's operator string (`"="`, `"!="`, `"<"`, `">="`, `"==="` and the rest);
comparisons follow PHP's loose and strict rules, so `"4"` loosely equals `"004"` but not strictly. A
wildcard key yields a list, as in PHP, so `euro_only` holds the countries whose only currency is the euro.

## Currencies

```rust
use laravel_rust_countries::{currencies, currencies_long};

let codes = currencies();          // BTreeMap: "AED" => "AED", "AFN" => "AFN", …
let details = currencies_long();   // BTreeMap: code => ISO 4217 name, numeric code, minor unit
```

## Validate country and currency codes

`CountryRule` accepts a two-letter country code and `CurrencyRule` a three-letter ISO 4217 code, in any
case. Both implement Laravel for Rust's `ValidationRule`:

```rust
use std::collections::BTreeMap;

use laravel::validation::{InputValue, Rule, Validator};
use laravel_rust_countries::{CountryRule, CurrencyRule};

let mut data = BTreeMap::new();
data.insert("country".to_owned(), InputValue::String("BE".to_owned()));
data.insert("currency".to_owned(), InputValue::String("eur".to_owned()));

let mut rules = BTreeMap::new();
rules.insert("country".to_owned(), vec![Rule::from(CountryRule::new())]);
rules.insert("currency".to_owned(), vec![Rule::from(CurrencyRule::new())]);

Validator::new(data, rules).validate().await?;
```

This runs inside an async handler. A failing field gets `INVALID_COUNTRY_MESSAGE` or
`INVALID_CURRENCY_MESSAGE`, with `:attribute` replaced by the field name. To use your own text, call
`CountryRule::new().message("Pick a country from the list.")`.

Outside a validator, `is_valid_country` and `is_valid_currency` give the same answer as a `bool`.

## Register the service provider

`CountryServiceProvider` mirrors PHP's provider. The rules don't need it, since they are types rather than
registered strings. Add it if your application lists its providers:

```rust
use laravel::foundation::Application;
use laravel_rust_countries::CountryServiceProvider;

let app = Application::configure()
    .with_providers(|providers| {
        providers.add(CountryServiceProvider::new());
    })
    .create()
    .await?;
```

Next: [Migrating from PHP](migrating-from-php.md) maps each PHP call to its Rust equivalent.
