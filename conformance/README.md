# Conformance

PHP is the oracle. The pinned PHP project in `php/` runs every case through `rinvex/countries`
v9.1.0, and through Laravel's validator for the two validation rules, then writes the results to
`fixtures/`. The tests compare the package's output with those fixtures and name the case's id
when one differs.

```text
conformance/
├── php/            the Composer project: rinvex/countries v9.1.0 and laravel/framework, pinned by composer.lock
│   └── generate.php  writes every fixture; the cases are the calls it makes
├── fixtures/       PHP's output, generated and committed, never edited by hand
└── generate.sh     the regeneration command named in parity.toml
```

## The fixtures

Every case is an object with an `"id"`. A `.jsonl` file holds one case per line, for the sweeps
over all 250 countries; a `.json` file holds one pretty-printed document whose `cases` are the
rows of one section.

| File | What PHP did |
| --- | --- |
| `inventory.json` | Every public method the package declares, and its helper functions. No cases. |
| `resources.json` | A SHA-256 of every file of the release's `resources/`, as PHP read it. No cases. |
| `shortlist.jsonl`, `longlist.jsonl`, `country_file.jsonl` | The three country lists as PHP decoded them. |
| `loader.json` | Unknown and path-like codes, the two currency lists, the helper functions. |
| `getters_country.jsonl`, `getters_longlist.jsonl`, `getters_shortlist.jsonl` | Every no-argument getter of every country, from each list. A getter that throws is recorded as `ok: false`. |
| `where.json`, `loader_get.json`, `comparison.jsonl` | `CountryLoader::where()`: its dot and wildcard lookup, and PHP's comparison operators on every pair of a value matrix. |
| `country.json` | Construction, attribute access, lookups by language or currency code, translations, divisions, time zones and locales. |
| `validation.json` | The `country` and `currency` rules through Laravel's validator, with the provider booted. |
| `manifest.json` | Where the fixtures came from: PHP, packages, ICU and tzdata. |
| `timezones_locales.json` | A design vector for the Go port: the environment's full list of time zones and of locales. |

Whole floats stay floats in the fixtures (`9.0`), because PHP's `===` tells them from ints.

**A case is one object with an `"id"`, in any fixture file but `inventory.json`, `resources.json`
and `manifest.json`.** `parity.toml` gives that number as `[fixtures] count`, and
`manifest.json` repeats it as `cases`. The design vector has an id but doesn't count.

## Regenerate

Regenerate in the pinned image (`[environment] image` in `parity.toml`), then compare:

```sh
scripts/kit parity regenerate
scripts/kit parity check     # fails if the committed fixtures differ from what PHP generates
```

The time-zone and locale lists come from the image's tzdata and ICU. After committing fixtures
from a new image, rebuild the embedded data and check it in too:

```sh
conformance/generate.sh       # installs the pinned package into conformance/php/vendor/
scripts/embed-data            # rebuilds crates/laravel-rust-countries-core/data/*.gz
```

Never edit a fixture by hand. The php-parity skill describes diffs and differences from PHP.
