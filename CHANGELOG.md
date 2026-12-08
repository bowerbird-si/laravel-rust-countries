# Changelog

All notable changes to this package. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow the package standards'
versioning rules: while the version is `0.x`, a minor release may break, a patch never does.

## [Unreleased]

### Added

- `laravel-rust-countries-core`, a port of `rinvex/countries` v9.1.0 with the data embedded at compile
  time: lookup by ISO 3166-1 alpha-2 code, the short and the long list of all 250 countries, `where`
  filters with PHP's dot paths and comparison rules, the currency lists, and an accessor for every
  attribute of a country.
- Flags, outlines (GeoJSON), administrative divisions, translations, time zones and locales, each behind
  a Cargo feature that is on by default.
- `laravel-rust-countries`, which adds the `country` and `currency` validation rules of the PHP package
  to Laravel for Rust, as `CountryRule` and `CurrencyRule`.
- Conformance fixtures that the PHP package and Laravel's validator generate, and tests that compare
  the port with them: every getter of every country, 66 `where` cases, and PHP's comparison operators on
  7,569 pairs of values.
