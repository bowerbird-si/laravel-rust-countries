//! Country and currency loaders and validators.
//!
//! Mirrors `Rinvex\Country\CountryLoader`, `Rinvex\Country\CurrencyLoader`,
//! `src/helpers.php`, and the validation predicates from `CountryServiceProvider`.

use std::collections::BTreeMap;

use indexmap::IndexMap;
use serde_json::Value;

use crate::country::Country;
use crate::data;
use crate::error::CountryError;
use crate::where_eval::{WhereKey, WhereOp, get_by_key, php_compare};

/// Look up a country by its ISO 3166-1 alpha-2 code (case-insensitive) and return a hydrated [`Country`].
///
/// Mirrors `CountryLoader::country($code, true)` and the global helper `country($code)`.
///
/// # Errors
/// Returns [`CountryError::InvalidCountry`] if `code` is not a known ISO 3166-1 alpha-2 code.
pub fn country(code: &str) -> Result<Country, CountryError> {
    let raw = country_raw(code)?;
    Country::new(raw)
}

/// Look up a country by its ISO 3166-1 alpha-2 code (case-insensitive) and return its raw attribute map.
///
/// Mirrors `CountryLoader::country($code, false)` and `country($code, false)`.
///
/// # Errors
/// Returns [`CountryError::InvalidCountry`] if `code` is not a known ISO 3166-1 alpha-2 code.
pub fn country_raw(code: &str) -> Result<IndexMap<String, Value>, CountryError> {
    let lower = code.to_lowercase();
    let Some(Value::Object(map)) = data::per_country(&lower) else {
        return Err(CountryError::invalid_country(code));
    };
    Ok(map.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
}

/// Return all 250 countries as the short-listed raw attribute map keyed by lowercase alpha-2 code.
///
/// Mirrors `CountryLoader::countries(false, false)` and `countries()`.
#[must_use]
pub fn countries() -> IndexMap<String, Value> {
    data::shortlist().clone()
}

/// Return all 250 countries from the shortlist hydrated as [`Country`] instances.
///
/// Mirrors `CountryLoader::countries(false, true)` and `countries(false, true)`.
///
/// # Errors
/// Returns [`CountryError::MissingMandatoryAttributes`] if any record fails validation.
pub fn countries_hydrated() -> Result<IndexMap<String, Country>, CountryError> {
    hydrate_map(data::shortlist())
}

/// Return all 250 countries as the long-listed raw attribute map keyed by lowercase alpha-2 code.
///
/// Mirrors `CountryLoader::countries(true, false)` and `countries(true)`.
#[must_use]
pub fn countries_long() -> IndexMap<String, Value> {
    data::longlist().clone()
}

/// Return all 250 countries from the longlist hydrated as [`Country`] instances.
///
/// Mirrors `CountryLoader::countries(true, true)` and `countries(true, true)`.
///
/// # Errors
/// Returns [`CountryError::MissingMandatoryAttributes`] if any record fails validation.
pub fn countries_long_hydrated() -> Result<IndexMap<String, Country>, CountryError> {
    hydrate_map(data::longlist())
}

fn hydrate_map(source: &IndexMap<String, Value>) -> Result<IndexMap<String, Country>, CountryError> {
    let mut out = IndexMap::with_capacity(source.len());
    for (code, val) in source {
        if let Value::Object(map) = val {
            let attrs: IndexMap<String, Value> = map.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
            out.insert(code.clone(), Country::new(attrs)?);
        }
    }
    Ok(out)
}

/// Filter long-listed countries by a dot-notation / wildcard key, operator, and value.
///
/// Preserves country keys and source order, matching `CountryLoader::where($key, $operator, $value)`.
#[must_use]
pub fn where_countries(
    key: impl Into<WhereKey>,
    operator: impl Into<WhereOp>,
    value: impl Into<Value>,
) -> IndexMap<String, Value> {
    let key = key.into();
    let op = operator.into();
    let target_val = value.into();
    let mut out = IndexMap::new();
    for (code, item) in data::longlist() {
        let retrieved = get_by_key(item, &key);
        if php_compare(&retrieved, op, &target_val) {
            out.insert(code.clone(), item.clone());
        }
    }
    out
}

/// Filter long-listed countries by loose equality (`=`).
///
/// Mirrors the two-argument form `CountryLoader::where($key, $value)`.
#[must_use]
pub fn where_eq(key: impl Into<WhereKey>, value: impl Into<Value>) -> IndexMap<String, Value> {
    where_countries(key, WhereOp::Eq, value)
}

/// Return all primary ISO 4217 currency codes sorted alphabetically (`code => code`).
///
/// Mirrors `CurrencyLoader::currencies(false)` and `currencies()`.
#[must_use]
pub fn currencies() -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for item in data::shortlist().values() {
        if let Some(code) = item.get("currency").and_then(Value::as_str)
            && !code.is_empty()
        {
            out.insert(code.to_owned(), code.to_owned());
        }
    }
    out
}

/// Return all ISO 4217 currencies with full details sorted alphabetically by code.
///
/// Mirrors `CurrencyLoader::currencies(true)` and `currencies(true)`.
/// Built in `longlist.json` order so later entries replace earlier details, matching PHP.
#[must_use]
pub fn currencies_long() -> BTreeMap<String, Value> {
    let mut out = BTreeMap::new();
    for item in data::longlist().values() {
        if let Some(Value::Object(map)) = item.get("currency") {
            for (code, details) in map {
                if !code.is_empty() {
                    out.insert(code.clone(), details.clone());
                }
            }
        }
    }
    out
}

/// Return `true` if `value` is a valid 2-character ISO 3166-1 alpha-2 country code.
///
/// Matches PHP's `country` validation rule (`mb_strlen($value) === 2 && array_key_exists(mb_strtolower($value), countries())`).
#[must_use]
pub fn is_valid_country(value: &str) -> bool {
    value.chars().count() == 2 && data::shortlist().contains_key(&value.to_lowercase())
}

/// Return `true` if `value` is a valid 3-character ISO 4217 currency code.
///
/// Matches PHP's `currency` validation rule (`mb_strlen($value) === 3 && array_key_exists(mb_strtoupper($value), currencies())`).
#[must_use]
pub fn is_valid_currency(value: &str) -> bool {
    value.chars().count() == 3 && currencies().contains_key(&value.to_uppercase())
}
