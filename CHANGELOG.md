# Changelog

All notable changes to this package. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow the package standards'
versioning rules: while the version is `0.x`, a minor release may break, a patch never does.

## [Unreleased]

## [0.5.0] - 2026-12-27

Requires `laravel-rust` 0.7 (was 0.5).

### Changed

- **Breaking:** requires `laravel-rust` 0.7 (was 0.5).

### Migration from 0.4
Update both dependencies if you use the Laravel adapter.
Before:

```toml
[dependencies]
laravel-rust = "0.5"
laravel-rust-countries = "0.4"
```

After:

```toml
[dependencies]
laravel-rust = "0.7"
laravel-rust-countries = "0.5"
```

If you use only `laravel-rust-countries-core`, update it to `"0.5"`. The core crate remains independent of Laravel.

## [0.4.0] - 2026-12-23

Requires `laravel-rust` 0.5 (was 0.4).

### Changed

- **Breaking:** requires `laravel-rust` 0.5 (was 0.4).

### Added

- A Discord community badge, a "Questions and help" contact in the issue chooser and `SUPPORT.md`.

### Fixed

- The install commands and requirement lines in the README and the guides name the current versions.

### Migration from 0.3

Update both dependencies if you use the Laravel adapter.

Before:

```toml
[dependencies]
laravel-rust = "0.4"
laravel-rust-countries = "0.3"
```

After:

```toml
[dependencies]
laravel-rust = "0.5"
laravel-rust-countries = "0.4"
```

If you use only `laravel-rust-countries-core`, update it to `"0.4"`. The core crate remains independent of Laravel.

## [0.3.0] - 2026-12-17

Requires `laravel-rust` 0.4 (was 0.3).

### Changed

- **Breaking:** requires `laravel-rust` 0.4 (was 0.3).
- Framework 0.4 compatibility: fix: migrate InputValue pattern matches to accessor methods.

### Migration from 0.2

Update both dependencies if you use the Laravel adapter.

Before:

```toml
[dependencies]
laravel-rust = "0.3"
laravel-rust-countries = "0.2"
```

After:

```toml
[dependencies]
laravel-rust = "0.4"
laravel-rust-countries = "0.3"
```

If you use only `laravel-rust-countries-core`, update it to `"0.3"`. The core crate remains independent of Laravel.

## [0.2.0] - 2026-12-11

Requires `laravel-rust` 0.3 (was 0.2).

### Changed

- **Breaking:** requires `laravel-rust` 0.3 (was 0.2).

### Migration from 0.1

Update both dependencies in your application's `Cargo.toml`.

Before

```toml
[dependencies]
laravel-rust = "0.2"
laravel-rust-countries = "0.1"
```

After

```toml
[dependencies]
laravel-rust = "0.3"
laravel-rust-countries = "0.2"
```

If you use the framework-free `laravel-rust-countries-core` directly, change its version to
`"0.2"`. It still does not require the framework.

## [0.1.2] - 2026-12-08

### Fixed

- Declare `Unicode-DFS-2016` in `laravel-rust-countries-core`'s SPDX licence expression (`MIT AND ODbL-1.0 AND Unicode-DFS-2016`) and ship `LICENSES/Unicode-DFS-2016.txt` to cover the bundled ICU 72.1 locale data (#12).

## [0.1.1] - 2026-12-08

### Fixed

- `where_countries()` uses PHP's unpadded scientific exponents when comparing a float with non-numeric text (#8).
- A `where_countries()` query prepares and reuses each operand (numeric parsing, formatting, strict equality, and boolean coercion, including inside lists) once per query across records (#9).

### Documentation

- Clarified how to migrate PHP filter paths with null segments (including the wildcard-before-`null` divergence) and what the currency and language map getters return for list attributes (#9).

## [0.1.0] - 2026-12-08

First release. Alpha: the API may still change in a minor release.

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
- The README lists the intended differences from PHP; `parity.toml` has the coverage matrix.

### Licences

The code is MIT. The translations and the country outlines are mledoze/countries data: its database is
under the Open Database License 1.0 and its contents under the Database Contents License 1.0, so
`laravel-rust-countries-core` declares `MIT AND ODbL-1.0` and ships both texts. The SVG flags come
with the upstream package, which is released under the MIT License; mledoze/countries says they are
not licensed under the ODbL. `NOTICE` names every source.
