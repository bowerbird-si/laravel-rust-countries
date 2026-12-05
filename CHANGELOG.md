# Changelog

All notable changes to this package. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow the package standards'
versioning rules: while the version is `0.x`, a minor release may break, a patch never does.

## [Unreleased]

### Added

- Initial Rust port of `rinvex/countries` v9.1.0 (`laravel-rust-countries-core` and `laravel-rust-countries`).
- Embedded gzip-compressed datasets (250 countries, 156 currencies, divisions, SVG flags, GeoJSON, translations, timezones, locales) with optional Cargo feature flags.
- PHP-compatible `where_countries` / `where_eq` dot-notation and wildcard filtering.
- `CountryRule`, `CurrencyRule`, and `CountryServiceProvider` for Laravel for Rust 0.2.
- Normative PHP 8.5 conformance fixtures and full parity test suite.
