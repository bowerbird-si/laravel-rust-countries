# Getting started

This page installs laravel-rust-countries, looks up and filters countries, lists currencies and validates country and currency codes.

## Install
The Laravel adapter requires Laravel for Rust 0.3.

```toml
[dependencies]
laravel-rust-countries = "0.2"
```

Flags, outlines, divisions, translations, time zones and locales are Cargo features, all on by
default; [The data and Cargo features](data-and-features.md) says how to leave them out.

Code that doesn't use Laravel for Rust can depend on `laravel-rust-countries-core` instead. It has the
same functions, without the validation rules.

## Look up a country

`country` takes an ISO 3166-1 alpha-2 code, in any case, and returns a `Country`:

```rust
use laravel_rust_countries::{CountryError, country};

fn main() -> Result<(), CountryError> {
    let belgium = country("BE")?;

    assert_eq!(belgium.name(), Some("Belgium"));
    assert_eq!(belgium.official_name(), Some("Kingdom of Belgium"));
    assert_eq!(belgium.iso_alpha3(), Some("BEL"));
    assert_eq!(belgium.iso_numeric(), Some("056"));
    assert_eq!(belgium.capital(), Some("Brussels"));
    assert_eq!(belgium.calling_code(), Some("32"));
    assert_eq!(belgium.area(), Some(30528.0));
    assert_eq!(belgium.is_eu_member(), Some(true));
    assert_eq!(belgium.language(Some("nld")), Some("Dutch"));

    assert!(matches!(country("xx"), Err(CountryError::InvalidCountry { .. })));
    Ok(())
}
```

Every getter returns an `Option`, except `translations()` and `translation()`, which build a map. The
`Option` is `None` where PHP returns `null`, and also where the data holds a value of another type than
the getter's, where PHP throws a `TypeError` (see
[Migrating from PHP](migrating-from-php.md#differences)). Getters that take a language or currency
code, such as `language` and `currency`, take an `Option<&str>`; `None` gives the first entry, as PHP
does without an argument.

Lists and maps come back as `serde_json` values, borrowed from the data:

```rust
use laravel_rust_countries::{CountryError, country};

fn main() -> Result<(), CountryError> {
    let belgium = country("be")?;

    let borders = belgium.borders().unwrap_or_default();
    assert_eq!(borders, ["FRA", "DEU", "LUX", "NLD"]);

    let euro = belgium.currency(None).expect("Belgium has a currency");
    assert_eq!(euro["iso_4217_code"], "EUR");
    assert_eq!(euro["iso_4217_minor_unit"], 2);

    Ok(())
}
```

To read an attribute that has no getter, or to read one as raw JSON, use `get` with a dotted path.
`country_raw` returns all attributes without building a `Country`:

```rust
use laravel_rust_countries::{CountryError, country, country_raw};

fn main() -> Result<(), CountryError> {
    let belgium = country("be")?;
    assert_eq!(belgium.get("geo.region").and_then(|v| v.as_str()), Some("Europe"));
    assert_eq!(belgium.get("geo.no_such_key"), None);

    let attributes = country_raw("be")?;
    assert_eq!(attributes["iso_3166_1_alpha3"], "BEL");
    Ok(())
}
```

## List countries

`countries()` is the short list and `countries_long()` the long list. Both are maps keyed by the
lower-case alpha-2 code, in the data's order, holding `serde_json::Value` records. They are built once and
borrowed for the life of the program.

```rust
use laravel_rust_countries::{CountryError, countries, countries_long, countries_long_hydrated};

fn main() -> Result<(), CountryError> {
    assert_eq!(countries().len(), 250);
    assert_eq!(countries()["be"]["name"], "Belgium");
    assert_eq!(countries_long()["be"]["name"]["official"], "Kingdom of Belgium");

    for (code, country) in countries_long_hydrated()? {
        if country.is_landlocked() == Some(true) && country.region() == Some("Europe") {
            println!("{code}: {}", country.name().unwrap_or_default());
        }
    }
    Ok(())
}
```

The short list holds the name, the ISO codes, the calling code, the currency code and the emoji. The long
list holds every attribute. `countries_hydrated()` and `countries_long_hydrated()` return `Country`
values instead of JSON; they build a new map on every call.

## Filter countries

`where_countries` filters the long list, as PHP's `CountryLoader::where` does. The key is a dotted path
into the record; `*` maps the rest of the path over every entry and compares the resulting list. The
operator is a `WhereOp` or PHP's operator as a string. The result keeps the long list's order.

Segment slices take strings only. If no wildcard comes before a null segment in a PHP path, pass
only the preceding segments. If a wildcard comes first, PHP can inspect the rest of the path for
another wildcard and flatten the result, even if that later wildcard comes after the null.
See [Differences](migrating-from-php.md#differences) for an example. Use `WhereKey::All` to compare the
whole record, like a top-level null key in PHP.

```rust
use laravel_rust_countries::{WhereOp, where_countries, where_eq};

let eu = where_countries("extra.eu_member", WhereOp::StrictEq, true);
assert_eq!(eu.len(), 27);
assert_eq!(eu["be"]["name"]["common"], "Belgium");

let large = where_countries("geo.area", ">", 5_000_000);
assert!(large.contains_key("br"));

let euro_only = where_countries("currency.*.iso_4217_code", "=", vec!["EUR"]);
assert!(euro_only.contains_key("be"));

let africa = where_eq("geo.region", "Africa");
assert_eq!(africa.len(), 59);
```

Comparisons follow PHP 8: a numeric string compares as a number under the loose operators, and the strict
ones (`===`, `!==`) also compare the type. Two arrays compare as PHP compares them, by walking the first
one's keys, so with arrays `<` and `>` can both be true, as in PHP.

```rust
use laravel_rust_countries::{WhereOp, where_countries, where_eq};

// "056" == 56 in PHP, but "056" !== 56.
assert!(where_eq("iso_3166_1_numeric", 56).contains_key("be"));
assert!(where_countries("iso_3166_1_numeric", WhereOp::StrictEq, 56).is_empty());
```

An operator string PHP doesn't know falls back to `=`, as in PHP.

## Currencies

```rust
use laravel_rust_countries::{currencies, currencies_long};

let codes = currencies();
assert_eq!(codes.len(), 156);
assert!(codes.contains("EUR"));

let euro = &currencies_long()["EUR"];
assert_eq!(euro["iso_4217_name"], "Euro");
assert_eq!(euro["iso_4217_numeric"], 978);
```

`currencies()` is a sorted set of the ISO 4217 codes of each country's main currency. `currencies_long()`
maps every currency of the long list to its name, numeric code and minor unit.

## Flags, outlines and other data

Each of these needs its Cargo feature, all on by default:

```rust
use laravel_rust_countries::{CountryError, country};

fn main() -> Result<(), CountryError> {
    let belgium = country("be")?;

    let svg = belgium.flag().unwrap_or_default();
    assert!(svg.contains("<svg"));

    let outline = belgium.geojson().unwrap_or_default();
    assert!(outline.contains("\"Polygon\"") || outline.contains("\"MultiPolygon\""));

    let brussels = belgium.division("BRU").expect("Belgium has this division");
    assert_eq!(brussels["name"], "Brussels");

    let names = belgium.translations();
    assert_eq!(names["fra"]["common"], "Belgique");

    assert_eq!(belgium.timezones().unwrap_or_default(), ["Europe/Brussels"]);
    assert_eq!(belgium.locales().unwrap_or_default(), ["de_BE", "en_BE", "fr_BE", "nl_BE"]);
    Ok(())
}
```

`flag()` and `geojson()` return the package's file text, byte for byte. `divisions()` returns the decoded
file: a map keyed by division code for most countries, a list for Iceland and Panama.

## Validate country and currency codes

`CountryRule` accepts an ISO 3166-1 alpha-2 country code and `CurrencyRule` an ISO 4217 code, in any case.
Both implement Laravel for Rust's `ValidationRule`. Put them on the fields of a validated type:

```rust
use laravel::validation::{Validate, ValidationError};
use laravel_rust_countries::{CountryRule, CurrencyRule};

#[derive(Debug, Validate)]
#[validate(anyone)]
struct Checkout {
    #[validate(required, CountryRule)]
    country: String,
    #[validate(required, CurrencyRule)]
    currency: String,
}

#[tokio::main]
async fn main() {
    let valid = Checkout { country: "BE".into(), currency: "eur".into() };
    assert!(valid.validate().await.is_ok());

    let invalid = Checkout { country: "Belgium".into(), currency: "XX".into() };
    let Err(ValidationError::Invalid(errors)) = invalid.validate().await else {
        panic!("the input should not validate");
    };
    assert_eq!(
        errors.errors()["country"],
        ["The country must be a valid ISO 3166-1 alpha-2 country code."]
    );
}
```

For input that isn't a struct, pass the rules to `Rules::field`. `.message(…)` replaces the default
message; `:attribute` stands for the field's name:

```rust
use laravel::validation::{Rule, Rules};
use laravel_rust_countries::{CountryRule, CurrencyRule};
use serde_json::json;

#[tokio::main]
async fn main() {
    let rules = Rules::new()
        .field("country", [Rule::required(), CountryRule::new().message("Pick a country from the list.")])
        .field("currency", [Rule::from(CurrencyRule::new())]);

    let input = json!({ "country": "BE", "currency": "EUR" });
    assert!(rules.validate(input.as_object().unwrap()).await.is_ok());

    let input = json!({ "country": "XX", "currency": "EUR" });
    assert!(rules.validate(input.as_object().unwrap()).await.is_err());
}
```

As in PHP, the rules don't trim (`"be "` fails) and aren't implicit: a missing or blank field passes
unless `required` comes first, while a submitted `null` fails. The default messages are the constants
`INVALID_COUNTRY_MESSAGE` and `INVALID_CURRENCY_MESSAGE`. Outside a validator, `is_valid_country` and
`is_valid_currency` give the same answer as a `bool`:

```rust
use laravel_rust_countries::{is_valid_country, is_valid_currency};

assert!(is_valid_country("be"));
assert!(!is_valid_country("be "));
assert!(is_valid_currency("eur"));
assert!(!is_valid_currency("EURO"));
```

There is no service provider to register.

Next: [The data and Cargo features](data-and-features.md).
