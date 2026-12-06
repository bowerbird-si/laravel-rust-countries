//! The loaders.
//!
//! Mirrors `Rinvex\Country\CountryLoader`, `Rinvex\Country\CurrencyLoader`, the helper functions
//! of `src/helpers.php`, and the two validation rules `CountryServiceProvider` registers.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

use indexmap::IndexMap;
use serde_json::Value;

use crate::country::Country;
use crate::data;
use crate::error::CountryError;
use crate::lookup::{Fold, folded_contains};
use crate::where_eval::{Numbers, Path, Side, WhereKey, WhereOp, evaluate_against};

/// Hydrate the country with the ISO 3166-1 alpha-2 code `code`, in any case.
///
/// Mirrors `CountryLoader::country($code, true)` and the helper `country($code)`. The attributes
/// come from the country's own record, `data/<code>.json`, which differs from the long list for
/// a few countries.
///
/// # Errors
/// Returns [`CountryError::InvalidCountry`] when no country has the code. Unlike PHP, a code is
/// only ever looked up: PHP builds a file path from it, so `../translations/eg` makes it read
/// another of the package's files.
pub fn country(code: &str) -> Result<Country, CountryError> {
    Country::new(country_raw(code)?)
}

/// The attributes of the country with the ISO 3166-1 alpha-2 code `code`, in any case.
///
/// Mirrors `CountryLoader::country($code, false)` and the helper `country($code, false)`.
///
/// # Errors
/// Returns [`CountryError::InvalidCountry`] when no country has the code.
pub fn country_raw(code: &str) -> Result<IndexMap<String, Value>, CountryError> {
    data::country(code).ok_or_else(|| CountryError::invalid_country(code))
}

/// Every country of the short list, by lower-case alpha-2 code.
///
/// Mirrors `CountryLoader::countries(false, false)` and the helper `countries()`. Each record
/// holds the name, the ISO codes, the calling code, the currency and the emoji, nothing else.
#[must_use]
pub fn countries() -> &'static IndexMap<String, Value> {
    data::shortlist()
}

/// Every country of the long list, by lower-case alpha-2 code.
///
/// Mirrors `CountryLoader::countries(true, false)` and the helper `countries(true)`.
#[must_use]
pub fn countries_long() -> &'static IndexMap<String, Value> {
    data::longlist()
}

/// Every country of the short list, hydrated.
///
/// Mirrors `CountryLoader::countries(false, true)`.
///
/// # Errors
/// Returns [`CountryError::MissingMandatoryAttributes`] when a record can't be hydrated.
pub fn countries_hydrated() -> Result<IndexMap<String, Country>, CountryError> {
    hydrate(countries())
}

/// Every country of the long list, hydrated.
///
/// Mirrors `CountryLoader::countries(true, true)`.
///
/// # Errors
/// Returns [`CountryError::MissingMandatoryAttributes`] when a record can't be hydrated.
pub fn countries_long_hydrated() -> Result<IndexMap<String, Country>, CountryError> {
    hydrate(countries_long())
}

fn hydrate(list: &'static IndexMap<String, Value>) -> Result<IndexMap<String, Country>, CountryError> {
    list.iter()
        .map(|(code, record)| {
            let attributes = match record {
                Value::Object(record) => record
                    .iter()
                    .map(|(key, value)| (key.clone(), value.clone()))
                    .collect(),
                _ => IndexMap::new(),
            };
            Ok((code.clone(), Country::new(attributes)?))
        })
        .collect()
}

/// The countries of the long list whose attribute at `key` compares to `value` as `operator` says.
///
/// Mirrors `CountryLoader::where($key, $operator, $value)`. `key` is a dotted path into the
/// record; see [`WhereKey`] for the forms it takes and [`WhereOp`] for the comparison, which is
/// PHP's: a numeric string compares as a number. The countries come in the long list's order.
///
/// ```
/// use laravel_rust_countries_core::{WhereOp, where_countries};
///
/// let eu = where_countries("extra.eu_member", WhereOp::StrictEq, true);
/// assert_eq!(eu.len(), 27);
/// assert_eq!(eu["at"]["name"]["common"], "Austria");
/// ```
#[must_use]
pub fn where_countries<'a>(
    key: impl Into<WhereKey<'a>>,
    operator: impl Into<WhereOp>,
    value: impl Into<Value>,
) -> IndexMap<&'static str, &'static Value> {
    let (key, operator, value) = (key.into(), operator.into(), value.into());
    // Kept across the countries: the path is read once, and so is the number of every numeric
    // string in the compared value.
    let numbers = Numbers::of(&value);
    let request = Side::new(&value, &numbers);
    let mut matches = IndexMap::new();
    match key.segments() {
        None => {
            for (code, country) in data::longlist() {
                if evaluate_against(country, operator, &request) {
                    matches.insert(code.as_str(), country);
                }
            }
        }
        Some(segments) => {
            let path = Path::new(&segments);
            if path.has_wildcard() {
                for (code, country) in data::longlist() {
                    if evaluate_against(&path.get(country), operator, &request) {
                        matches.insert(code.as_str(), country);
                    }
                }
            } else {
                let null = Value::Null;
                for (code, country) in data::longlist() {
                    let retrieved = path.get_borrowed(country).unwrap_or(&null);
                    if evaluate_against(retrieved, operator, &request) {
                        matches.insert(code.as_str(), country);
                    }
                }
            }
        }
    }
    matches
}

/// The countries of the long list whose attribute at `key` is loosely equal to `value`.
///
/// Mirrors the two-argument form `CountryLoader::where($key, $value)`.
#[must_use]
pub fn where_eq<'a>(
    key: impl Into<WhereKey<'a>>,
    value: impl Into<Value>,
) -> IndexMap<&'static str, &'static Value> {
    where_countries(key, WhereOp::Eq, value)
}

/// Every ISO 4217 code of the short list's primary currencies, sorted.
///
/// Mirrors `CurrencyLoader::currencies(false)` and the helper `currencies()`.
#[must_use]
pub fn currencies() -> &'static BTreeSet<String> {
    &CURRENCIES
}

/// Every currency of the long list by ISO 4217 code, sorted, each with its details.
///
/// Mirrors `CurrencyLoader::currencies(true)` and the helper `currencies(true)`. Where countries
/// name the same code with different details, the last one in the long list wins, as in PHP.
#[must_use]
pub fn currencies_long() -> &'static BTreeMap<String, Value> {
    &CURRENCIES_LONG
}

static CURRENCIES: LazyLock<BTreeSet<String>> = LazyLock::new(|| {
    data::shortlist()
        .values()
        .filter_map(|country| country.get("currency"))
        // `if ($country['currency'])`: Antarctica holds `false` and is skipped.
        .filter(|currency| !is_falsy(currency))
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect()
});

static CURRENCIES_LONG: LazyLock<BTreeMap<String, Value>> = LazyLock::new(|| {
    let mut currencies = BTreeMap::new();
    for country in data::longlist().values() {
        if let Some(list) = country.get("currency").and_then(Value::as_object) {
            for (code, details) in list {
                if code.is_empty() || code == "0" {
                    continue;
                }
                currencies.insert(code.clone(), details.clone());
            }
        }
    }
    currencies
});

/// Whether `code` is a two-character ISO 3166-1 alpha-2 code of a country, in any case.
///
/// Mirrors the `country` validation rule of `CountryServiceProvider::boot()`, which counts
/// characters and lower-cases the code. It doesn't trim: `"us "` is not a country.
#[must_use]
pub fn is_valid_country(code: &str) -> bool {
    code.chars().count() == 2 && data::in_list(data::shortlist(), code).is_some()
}

/// Whether `code` is a three-character ISO 4217 code of a currency, in any case.
///
/// Mirrors the `currency` validation rule of `CountryServiceProvider::boot()`.
#[must_use]
pub fn is_valid_currency(code: &str) -> bool {
    code.chars().count() == 3 && folded_contains(&CURRENCIES, code, Fold::Upper)
}

/// PHP's truthiness of a JSON value.
fn is_falsy(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::Bool(b) => !b,
        Value::Number(n) => n.as_f64() == Some(0.0),
        Value::String(s) => s.is_empty() || s == "0",
        Value::Array(items) => items.is_empty(),
        Value::Object(map) => map.is_empty(),
    }
}
