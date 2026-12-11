# The data and Cargo features

This page says where the country data comes from, which list each function reads, and how the Cargo features keep unused data out of a binary.

## Where the data comes from

All country data is the data of [`rinvex/countries`](https://github.com/rinvex/countries) v9.1.0
(commit `7ece45802399`), unchanged. It is compressed with gzip and compiled into the binary, so nothing is
read from disk at run time and nothing needs configuring. Each dataset is decompressed the first time it
is used and then kept in memory for the life of the process.

The data changes only with a new release of this crate that follows a new rinvex/countries release.

### Licences of the data

The data files keep the terms of their sources. The country data and the divisions come under MIT.
The SVG flags come with the upstream package, which is released under the MIT License;
mledoze/countries, which the upstream credits for them, says they are not licensed under the ODbL.
The translations and the boundaries are from
[mledoze/countries](https://github.com/mledoze/countries): its database is under the Open Database
License 1.0 and its contents under the Database Contents License 1.0. Read those terms before you
redistribute the files or build on them. They sit in folders of their own in the crate, which ships
both licence texts in `LICENSES/`. The time zone and locale tables are from the IANA time zone
database, which is in the public domain, and from ICU 72.1 data under `Unicode-DFS-2016`
(`LICENSES/Unicode-DFS-2016.txt`).
[`NOTICE`](https://github.com/bowerbird-si/laravel-rust-countries/blob/main/NOTICE) names every source.

## Three sources per country

Like the PHP package, the data holds each country in three places, and they don't always agree:

| Source | Read by | Holds |
| --- | --- | --- |
| The short list | `countries()`, `countries_hydrated()` | Name, ISO codes, calling code, currency code, emoji |
| The long list | `countries_long()`, `countries_long_hydrated()`, `where_countries()`, `where_eq()`, `currencies_long()` | Every attribute |
| The country's own record | `country()`, `country_raw()` | Every attribute |

For a few countries the long list and the country's own record differ; the Maldives' data protection
value is one example (`null` in the long list, `false` in its own record). Each function reads the source
PHP's equivalent reads, so it returns what PHP returns.

On the short list, the calling code and the currency are plain strings. A `Country` built from it
(`countries_hydrated()`) returns the calling code from `calling_code()`, and `None` from `currency()` and
`currencies()`.

## Cargo features

Six datasets are optional. All are on by default; turn the defaults off and list the ones you use:

```toml
[dependencies]
laravel-rust-countries = { version = "0.2", default-features = false, features = ["flags", "translations"] }
```

| Feature | Adds | Compressed size |
| --- | --- | --- |
| `divisions` | `Country::divisions()` and `Country::division()`, for 198 countries | about 230 KB |
| `flags` | `Country::flag()`, the flag as SVG text, for all 250 countries | about 1.2 MB |
| `geodata` | `Country::geojson()`, the country's outline as GeoJSON text | about 2.9 MB |
| `translations` | `Country::translations()` and `Country::translation()` | about 35 KB |
| `timezones` | `Country::timezones()`, IANA time zone identifiers | about 6 KB, with `locales` |
| `locales` | `Country::locales()`, ICU locale identifiers | shared with `timezones` |

Without a feature, its methods don't exist, so code that calls them doesn't compile. Names, ISO codes,
currencies, languages, geography, dialling codes and the `extra` attributes are always there.
`laravel-rust-countries-core` has the same six features.

## Time zones and locales

PHP doesn't take these two lists from the package. It asks the server: `DateTimeZone::listIdentifiers()`
for the time zones and ICU for the locales, so the answer depends on the server's tzdata and ICU versions.

This crate returns the lists that PHP returned in the pinned conformance environment: PHP 8.5.12 with
ICU 72.1 and PHP's time zone database 2026.5 (the values `conformance/fixtures/manifest.json` records).
They are the same on every machine, and they change only when the fixtures are regenerated in a newer
environment. If you need the lists of your own system's time zone database, use a time zone crate.

PHP throws a `ValueError` for any alpha-2 code of another byte length than two, except `""` and
`"0"`, which give `null`, and gives an empty list for two bytes that name no country. `timezones()`
gives an empty list where PHP throws, and `None` for those two. Kosovo (`xk`) has no time zones in
tzdata, so its list is empty, in PHP too.

## How the data is checked

The repository's conformance suite runs the PHP package's loaders, filters and getters on all 250
countries and commits PHP's output as fixtures. The tests compare this crate's output with them, and with
a SHA-256 of every data file PHP read. `parity.toml` lists each PHP ability with the tests that cover it.

Next: [Migrating from PHP](migrating-from-php.md).
