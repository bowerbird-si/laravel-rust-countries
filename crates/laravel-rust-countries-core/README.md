# laravel-rust-countries-core

Rust port of [`rinvex/countries`](https://github.com/rinvex/countries) v9.1.0, without a framework: ISO
3166-1 data for 250 countries (names, ISO codes, currencies, languages, calling codes, geography, flags,
outlines, divisions, translations, time zones, locales), ISO 4217 currencies, and filtering with the
operators of PHP's `CountryLoader::where`. The data is compiled into the binary.

```rust
use laravel_rust_countries_core::{CountryError, WhereOp, country, where_countries};

fn main() -> Result<(), CountryError> {
    let egypt = country("eg")?;
    assert_eq!(egypt.capital(), Some("Cairo"));
    assert_eq!(where_countries("extra.eu_member", WhereOp::StrictEq, true).len(), 27);
    Ok(())
}
```

Flags, outlines, divisions, translations, time zones and locales are Cargo features, all on by default.
For the validation rules of Laravel for Rust, use
[`laravel-rust-countries`](https://github.com/bowerbird-si/laravel-rust-countries), which re-exports this
crate. The [guide](https://github.com/bowerbird-si/laravel-rust-countries/blob/main/docs/index.md) covers
both.

Community package, not affiliated with Laravel. The code is MIT licensed, see [LICENSE](LICENSE). The
embedded translations and boundaries are from [mledoze/countries](https://github.com/mledoze/countries)
and keep its licences, the Open Database License 1.0 and the Database Contents License 1.0, whose
texts are in [`LICENSES/`](LICENSES/). The SVG flags come with the upstream package, which is released
under the MIT License; mledoze/countries, which the upstream credits for them, says they are not
licensed under the ODbL. [`NOTICE`](NOTICE) has every data credit.
