# laravel-rust-countries

Rust port of [`rinvex/countries`](https://github.com/rinvex/countries): ISO 3166-1 country data, ISO 4217 currencies and validation rules for Laravel for Rust.

Look up any of 250 countries by its two-letter code and read its names, native names, ISO codes,
currencies, calling codes, borders, geodata, flag, administrative divisions, timezones and locales.
Filter countries with the same operators as PHP's `CountryLoader::where`, list currencies, and validate
country and currency codes with typed rules.

The data matches rinvex/countries v9.1.0 and is embedded in the binary, so lookups don't touch the file
system. The crate is tested against fixtures that PHP itself generates.

| If you want to… | Read |
| --- | --- |
| Install the package and use it for the first time | [Getting started](getting-started.md) |
| Find the Rust equivalent of a PHP call | [Migrating from PHP](migrating-from-php.md) |

Two crates are published from this repository:

- `laravel-rust-countries`: the data and functions, plus `CountryRule`, `CurrencyRule` and
  `CountryServiceProvider` for Laravel for Rust.
- `laravel-rust-countries-core`: the same data and functions without the framework, for any Rust program.

Community package, not affiliated with Laravel.
