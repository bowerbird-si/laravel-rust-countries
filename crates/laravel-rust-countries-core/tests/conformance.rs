//! The port against the PHP fixtures. Every assertion names its case's id.
//!
//! PHP floats that are whole numbers stay floats in the fixtures (`9.0`), so a comparison can tell
//! them from ints. After PHP's `json_decode`, an empty list and an empty map are one value, so
//! [`deep_equal`] treats them as equal.

use std::collections::BTreeSet;

use indexmap::IndexMap;
use laravel_rust_countries_core::{
    Country, CountryError, WhereKey, WhereOp, countries, countries_hydrated, countries_long,
    countries_long_hydrated, country, country_raw, currencies, currencies_long, is_valid_country,
    is_valid_currency, where_countries, where_eq,
};
use std::collections::BTreeMap;

use serde_json::{Map, Value, json};
#[cfg(any(feature = "flags", feature = "geodata"))]
use sha2::{Digest, Sha256};

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../conformance/fixtures");

fn fixture(name: &str) -> Value {
    let path = std::path::Path::new(FIXTURES).join(name);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|error| panic!("{name}: {error}"))
}

/// The cases of a `.jsonl` fixture, one per line.
fn cases(name: &str) -> Vec<Value> {
    let path = std::path::Path::new(FIXTURES).join(name);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    text.lines()
        .map(|line| serde_json::from_str(line).unwrap_or_else(|error| panic!("{name}: {error}")))
        .collect()
}

/// The row named `id` in a fixture's array of cases.
fn case<'a>(rows: &'a Value, id: &str) -> &'a Value {
    rows.as_array()
        .into_iter()
        .flatten()
        .find(|row| row["id"] == id)
        .unwrap_or_else(|| panic!("no case {id}"))
}

/// Equal as JSON values, except that an int and a float of the same value are equal too, and so
/// are an empty list and an empty map. The port returns a float for every area, and PHP's
/// `json_decode` doesn't tell an empty list from an empty map.
fn deep_equal(actual: &Value, expected: &Value) -> bool {
    match (actual, expected) {
        (Value::Array(a), Value::Array(e)) => {
            a.len() == e.len() && a.iter().zip(e).all(|(a, e)| deep_equal(a, e))
        }
        (Value::Object(a), Value::Object(e)) => {
            a.len() == e.len()
                && a.iter()
                    .all(|(key, value)| e.get(key).is_some_and(|e| deep_equal(value, e)))
        }
        (Value::Array(a), Value::Object(e)) | (Value::Object(e), Value::Array(a)) => {
            a.is_empty() && e.is_empty()
        }
        (a, e) => match (a.as_f64(), e.as_f64()) {
            (Some(a), Some(e)) => a == e,
            _ => a == e,
        },
    }
}

/// Equal to PHP's value, and a map in the same key order: PHP's `current()` reads the first entry.
fn assert_same(actual: &Value, expected: &Value, label: &str) {
    assert!(
        deep_equal(actual, expected),
        "{label}: {actual} is not PHP's {expected}"
    );
    if let (Value::Object(actual), Value::Object(expected)) = (actual, expected) {
        assert_eq!(
            actual.keys().collect::<Vec<_>>(),
            expected.keys().collect::<Vec<_>>(),
            "{label}: key order"
        );
    }
}

fn attributes(value: &Value) -> IndexMap<String, Value> {
    match value {
        // PHP gives an empty attribute list as `[]`.
        Value::Array(items) if items.is_empty() => IndexMap::new(),
        Value::Object(map) => map
            .iter()
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect(),
        other => panic!("expected an object, got {other}"),
    }
}

fn text(value: Option<&str>) -> Value {
    value.map_or(Value::Null, |value| Value::String(value.to_owned()))
}

fn list(values: Option<&[Value]>) -> Value {
    values.map_or(Value::Null, |values| Value::Array(values.to_vec()))
}

fn map(value: Option<&Map<String, Value>>) -> Value {
    value.map_or(Value::Null, |map| Value::Object(map.clone()))
}

/// A fresh instance of a country with attributes changed the way an application would.
fn modified(code: &str, attributes: &[(&str, Value)]) -> Country {
    let mut country = country(code).unwrap_or_else(|error| panic!("{code}: {error}"));
    for (key, value) in attributes {
        country.set(*key, value.clone());
    }
    country
}

/// The same value with every list written as a JSON object with int keys: PHP's `json_decode()`
/// makes one array of both.
fn object_form(value: &Value) -> Value {
    match value {
        Value::Array(items) => Value::Object(
            items
                .iter()
                .enumerate()
                .map(|(index, value)| (index.to_string(), object_form(value)))
                .collect(),
        ),
        Value::Object(map) => Value::Object(
            map.iter()
                .map(|(key, value)| (key.clone(), object_form(value)))
                .collect(),
        ),
        other => other.clone(),
    }
}

#[cfg(any(feature = "timezones", feature = "locales"))]
fn strings(values: Option<&[String]>) -> Value {
    Value::Array(
        values
            .unwrap_or(&[])
            .iter()
            .map(|value| Value::String(value.clone()))
            .collect(),
    )
}

#[cfg(any(feature = "flags", feature = "geodata"))]
fn sha256(text: &str) -> String {
    format!("{:x}", Sha256::digest(text.as_bytes()))
}

#[cfg(any(feature = "flags", feature = "geodata"))]
/// The digest the sweep records for a file the package returns as it is.
fn digest(value: Option<&str>) -> Value {
    value.map_or(
        Value::Null,
        |value| json!({"sha256": sha256(value), "bytes": value.len()}),
    )
}

/// Whether a Cargo feature gates this getter off. The sweep then can't ask for it.
fn gated_off(getter: &str) -> bool {
    match getter {
        "getTranslations" | "getTranslation" => !cfg!(feature = "translations"),
        "getGeoJson" => !cfg!(feature = "geodata"),
        "getFlag" => !cfg!(feature = "flags"),
        "getDivisions" => !cfg!(feature = "divisions"),
        "getTimezones" => !cfg!(feature = "timezones"),
        "getLocales" => !cfg!(feature = "locales"),
        _ => false,
    }
}

/// Call one getter of the sweep by its PHP name and return what it gave, as JSON.
fn call_getter(country: &Country, getter: &str) -> Value {
    let int = |value: Option<i64>| value.map_or(Value::Null, |value| json!(value));
    let boolean = |value: Option<bool>| value.map_or(Value::Null, Value::Bool);
    match getter {
        "getName" => text(country.name()),
        "getOfficialName" => text(country.official_name()),
        "getNativeName" => text(country.native_name(None)),
        "getNativeOfficialName" => text(country.native_official_name(None)),
        "getNativeNames" => map(country.native_names()),
        "getDemonym" => text(country.demonym()),
        "getCapital" => text(country.capital()),
        "getIsoAlpha2" => text(country.iso_alpha2()),
        "getIsoAlpha3" => text(country.iso_alpha3()),
        "getIsoNumeric" => text(country.iso_numeric()),
        "getCurrency" => map(country.currency(None)),
        "getCurrencies" => map(country.currencies()),
        "getTld" => text(country.tld()),
        "getTlds" => list(country.tlds()),
        "getAltSpellings" => list(country.alt_spellings()),
        "getLanguage" => text(country.language(None)),
        "getLanguages" => map(country.languages()),
        #[cfg(feature = "translations")]
        "getTranslations" => Value::Object(country.translations().into_iter().collect()),
        #[cfg(feature = "translations")]
        "getTranslation" => country.translation(None).map_or(Value::Null, Value::Object),
        "getGeodata" => map(country.geodata()),
        "getContinent" => text(country.continent()),
        "usesPostalCode" => boolean(country.uses_postal_code()),
        "getLatitude" => text(country.latitude()),
        "getLongitude" => text(country.longitude()),
        "getLatitudeDesc" => text(country.latitude_desc()),
        "getLongitudeDesc" => text(country.longitude_desc()),
        "getMaxLatitude" => text(country.max_latitude()),
        "getMaxLongitude" => text(country.max_longitude()),
        "getMinLatitude" => text(country.min_latitude()),
        "getMinLongitude" => text(country.min_longitude()),
        "getArea" => country.area().map_or(Value::Null, |area| json!(area)),
        "getRegion" => text(country.region()),
        "getSubregion" => text(country.subregion()),
        "getWorldRegion" => text(country.world_region()),
        "getRegionCode" => text(country.region_code()),
        "getSubregionCode" => text(country.subregion_code()),
        "isLandlocked" => boolean(country.is_landlocked()),
        "getBorders" => list(country.borders()),
        "isIndependent" => text(country.is_independent()),
        "getCallingCode" => text(country.calling_code()),
        "getCallingCodes" => list(country.calling_codes()),
        "getNationalPrefix" => text(country.national_prefix()),
        "getNationalNumberLength" => int(country.national_number_length()),
        "getNationalNumberLengths" => list(country.national_number_lengths()),
        "getNationalDestinationCodeLength" => int(country.national_destination_code_length()),
        "getnationaldestinationcodelengths" => list(country.national_destination_code_lengths()),
        "getInternationalPrefix" => text(country.international_prefix()),
        "getExtra" => map(country.extra()),
        "getGeonameid" => int(country.geonameid()),
        "getEdgar" => text(country.edgar()),
        "getItu" => text(country.itu()),
        "getMarc" => text(country.marc()),
        "getWmo" => text(country.wmo()),
        "getDs" => text(country.ds()),
        "getFifa" => text(country.fifa()),
        "getFips" => text(country.fips()),
        "getGaul" => int(country.gaul()),
        "getIoc" => text(country.ioc()),
        "getCowc" => text(country.cowc()),
        "getCown" => int(country.cown()),
        "getFao" => int(country.fao()),
        "getImf" => int(country.imf()),
        "getAr5" => text(country.ar5()),
        "getAddressFormat" => text(country.address_format()),
        "isEuMember" => boolean(country.is_eu_member()),
        "getDataProtection" => text(country.data_protection()),
        "getVatRates" => map(country.vat_rates()),
        "getEmoji" => text(country.emoji()),
        #[cfg(feature = "geodata")]
        "getGeoJson" => digest(country.geojson()),
        #[cfg(feature = "flags")]
        "getFlag" => digest(country.flag()),
        #[cfg(feature = "divisions")]
        "getDivisions" => country.divisions().cloned().unwrap_or(Value::Null),
        #[cfg(feature = "timezones")]
        "getTimezones" => strings(country.timezones()),
        #[cfg(feature = "locales")]
        "getLocales" => strings(country.locales()),
        other => panic!("the sweep asks for an unknown getter {other}"),
    }
}

#[test]
fn shortlist_longlist_and_country_files_match_php() {
    for (name, list) in [
        ("shortlist.jsonl", countries()),
        ("longlist.jsonl", countries_long()),
    ] {
        let rows = cases(name);
        let codes: Vec<&str> = rows.iter().map(|row| row["code"].as_str().unwrap()).collect();
        let keys: Vec<&str> = list.keys().map(String::as_str).collect();
        assert_eq!(keys, codes, "{name}: the order of the countries");
        for row in &rows {
            let code = row["code"].as_str().unwrap();
            assert_same(&list[code], &row["attributes"], row["id"].as_str().unwrap());
        }
    }

    // The code is upper case here: PHP lower-cases it before it opens the file.
    for row in cases("country_file.jsonl") {
        let id = row["id"].as_str().unwrap();
        let raw = country_raw(row["code"].as_str().unwrap()).unwrap_or_else(|error| panic!("{id}: {error}"));
        assert_same(&Value::Object(raw.into_iter().collect()), &row["attributes"], id);
    }
}

#[test]
fn loader_errors_currencies_and_helpers_match_php() {
    let rows = &fixture("loader.json")["cases"];

    for (id, code) in [
        ("country-unknown-xx", "xx"),
        ("country-empty-code", ""),
        ("country-alpha3-code", "usa"),
    ] {
        let expected = case(rows, id)["value"].as_object().unwrap();
        assert_eq!(
            expected["error"], "Rinvex\\Country\\CountryLoaderException",
            "{id}"
        );
        for error in [country(code).unwrap_err(), country_raw(code).unwrap_err()] {
            assert!(
                matches!(error, CountryError::InvalidCountry { .. }),
                "{id}: {error:?}"
            );
            assert_eq!(error.to_string(), expected["message"].as_str().unwrap(), "{id}");
        }
    }

    // PHP builds a file path from the code, so these read other files. The port looks codes up.
    for (id, code) in [
        ("country-traversal-same-record", "./nl"),
        ("country-traversal-translations-raw", "../translations/eg"),
        ("country-traversal-translations-hydrated", "../translations/eg"),
        ("country-traversal-outside-package", "../../../../package"),
    ] {
        let expected = &case(rows, id)["value"];
        assert!(country_raw(code).is_err(), "{id}: PHP gave {expected}");
        assert!(country(code).is_err(), "{id}: PHP gave {expected}");
    }

    // PHP reads `data/longlist.json` for `longlist`: raw, it returns every country; hydrated, it
    // decodes them all and then throws on the mandatory attributes. The port looks a code of two
    // characters up, so these are not found at all.
    let expected = &case(rows, "country-named-like-the-long-list-raw")["value"];
    assert_eq!(
        expected,
        &json!({"ok": true, "value": 250}),
        "PHP returns the long list"
    );
    for (id, code) in [
        ("country-named-like-the-long-list-raw", "longlist"),
        ("country-named-like-the-long-list", "longlist"),
        ("country-named-like-the-short-list", "SHORTLIST"),
    ] {
        if id != "country-named-like-the-long-list-raw" {
            assert_eq!(case(rows, id)["value"]["error"], "Exception", "{id}: PHP throws");
        }
        for error in [country(code).unwrap_err(), country_raw(code).unwrap_err()] {
            assert!(
                matches!(error, CountryError::InvalidCountry { .. }),
                "{id}: {error:?}"
            );
        }
    }
    assert!(case(rows, "country-uppercase-code")["value"].as_bool().unwrap());
    assert!(deep_equal(
        &json!(country_raw("EG").unwrap()),
        &json!(country_raw("eg").unwrap())
    ));

    let short = case(rows, "currency-loader-shortlist")["value"]
        .as_object()
        .unwrap()
        .clone();
    assert_eq!(*currencies(), short.keys().cloned().collect::<BTreeSet<_>>());
    for (code, value) in &short {
        assert_eq!(value, code);
    }
    let long = case(rows, "currency-loader-longlist")["value"].clone();
    assert_same(&json!(currencies_long()), &long, "currency-loader-longlist");

    // The helpers go through the same functions as the loaders in the port. These cases hold
    // what the helper functions themselves gave PHP.
    let codes: Vec<String> = currencies().iter().cloned().collect();
    let expected_codes: Vec<String> = case(rows, "helper-currencies")["value"]
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect();
    assert_eq!(codes, expected_codes, "helper-currencies");
    assert_eq!(
        case(rows, "currency-loader-default-argument-is-shortlist")["value"],
        case(rows, "currency-loader-shortlist")["value"]
    );
    assert_same(
        &json!(currencies_long()),
        &case(rows, "helper-currencies-longlist")["value"],
        "helper-currencies-longlist",
    );
    assert_same(
        &json!(country_raw("EG").unwrap()),
        &case(rows, "helper-country")["value"],
        "helper-country",
    );
    assert_same(
        &json!(country("EG").unwrap().attributes()),
        &case(rows, "helper-country-hydrated")["value"],
        "helper-country-hydrated",
    );
    for (id, list, sample) in [
        ("helper-countries", countries(), "eg"),
        ("helper-countries-longlist", countries_long(), "sg"),
    ] {
        let expected = &case(rows, id)["value"];
        let keys: Vec<&str> = expected["keys"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|key| key.as_str().unwrap())
            .collect();
        assert_eq!(
            list.keys().map(String::as_str).collect::<Vec<_>>(),
            keys,
            "{id}: keys"
        );
        assert_same(&list[sample], &expected[sample], id);
    }
}

#[test]
fn where_matches_php() {
    for row in fixture("where.json")["cases"].as_array().into_iter().flatten() {
        let id = row["id"].as_str().unwrap();
        let spec = &row["value"];
        let Some(args) = spec["args"].as_array() else {
            continue;
        };
        let run = |key: WhereKey<'_>, value: &Value| {
            if args.len() == 2 {
                where_eq(key, value.clone())
            } else {
                where_countries(key, WhereOp::from(args[1].as_str().unwrap()), value.clone())
            }
        };
        let query = |value: &Value| match &args[0] {
            Value::Null => run(WhereKey::All, value),
            Value::String(key) => run(WhereKey::Dot(key), value),
            Value::Array(segments) => {
                // Rust's segment slice takes strings only. To migrate a PHP path with a null,
                // pass the prefix before it.
                let segments: Vec<&str> = segments
                    .iter()
                    .take_while(|segment| !segment.is_null())
                    .map(|segment| segment.as_str().unwrap())
                    .collect();
                run(WhereKey::Segments(&segments), value)
            }
            other => panic!("{id}: unexpected key {other}"),
        };
        let expected: Vec<&str> = spec["codes"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|code| code.as_str().unwrap())
            .collect();
        let value = &args[args.len() - 1];
        let result = query(value);
        assert_eq!(result.keys().copied().collect::<Vec<_>>(), expected, "{id}");
        // The same value with every list written as a JSON object with int keys: PHP's
        // `json_decode()` makes one array of both, so both find the same countries.
        let as_object = object_form(value);
        if &as_object != value {
            let codes: Vec<_> = query(&as_object).keys().copied().collect();
            assert_eq!(codes, expected, "{id}: lists as objects");
        }
        if let Some(flag) = spec.get("includes-nl-whose-own-file-says-9") {
            assert!(flag.as_bool().unwrap(), "{id}");
            // The match is the long list's own record, not a copy of the country's.
            assert!(std::ptr::eq(result["nl"], &countries_long()["nl"]), "{id}");
        }
    }
}

#[test]
fn every_getter_matches_php_on_every_country() {
    let long_hydrated = countries_long_hydrated().unwrap();
    let short_hydrated = countries_hydrated().unwrap();
    assert_eq!(long_hydrated.len(), 250);
    assert_eq!(short_hydrated.len(), 250);

    /// Where the instance of a sweep comes from.
    #[derive(Clone, Copy)]
    enum From {
        OwnRecord,
        Longlist,
        Shortlist,
    }
    let source = |from| match from {
        From::OwnRecord => "getters_country",
        From::Longlist => "getters_longlist",
        From::Shortlist => "getters_shortlist",
    };
    let mut failures: BTreeMap<(&'static str, String), usize> = BTreeMap::new();

    for (name, from) in [
        ("getters_country.jsonl", From::OwnRecord),
        ("getters_longlist.jsonl", From::Longlist),
        ("getters_shortlist.jsonl", From::Shortlist),
    ] {
        for row in cases(name) {
            let id = row["id"].as_str().unwrap();
            let code = row["code"].as_str().unwrap();
            let country = match from {
                From::OwnRecord => country(code).unwrap(),
                From::Longlist => long_hydrated[code].clone(),
                From::Shortlist => short_hydrated[code].clone(),
            };
            for (getter, expected) in row["getters"].as_object().unwrap() {
                let label = format!("{id} {getter}");
                if gated_off(getter) {
                    continue;
                }
                let actual = call_getter(&country, getter);
                if matches!(getter.as_str(), "getFlag" | "getGeoJson") {
                    // Whole files: the sweep holds their digest.
                    assert_eq!(actual["sha256"], expected["sha256"], "{label}");
                    assert_eq!(actual["bytes"], expected["bytes"], "{label}");
                } else if getter == "getDataProtection" && expected["value"] == Value::Bool(false) {
                    // The one deliberate difference in value: the Maldives' own record holds
                    // `false`, which PHP's untyped getter returns as it is.
                    assert!(actual.is_null(), "{label}: PHP returned false");
                } else if expected["ok"].as_bool().unwrap() {
                    assert_same(&actual, &expected["value"], &label);
                } else {
                    // PHP threw on this record. The oracle records no failure but a TypeError,
                    // and the port repairs those as documented.
                    assert_eq!(expected["error"], "TypeError", "{label}");
                    *failures.entry((source(from), getter.clone())).or_insert(0) += 1;
                    let repair = match getter.as_str() {
                        // A fractional area: the number itself.
                        "getArea" => country.get("geo.area").cloned().unwrap_or(Value::Null),
                        // The short list's shape: the flat attribute is the calling code.
                        "getCallingCode" => match country.get("calling_code") {
                            Some(Value::String(code)) if !code.is_empty() && code != "0" => {
                                Value::String(code.clone())
                            }
                            _ => Value::Null,
                        },
                        _ => Value::Null,
                    };
                    assert_same(
                        &actual,
                        &repair,
                        &format!("{label}: PHP threw {}", expected["error"]),
                    );
                }
            }
        }
    }

    // PHP fails on exactly these getters, for exactly this many countries. A getter that starts
    // failing in a later release of the package shows up here, not as a silently repaired `None`.
    let mut expected_failures: BTreeMap<(&'static str, String), usize> = BTreeMap::new();
    for source in ["getters_country", "getters_longlist"] {
        for (getter, count) in [
            ("getArea", 3),
            ("getEdgar", 46),
            ("getFifa", 12),
            ("getInternationalPrefix", 3),
            ("getItu", 16),
            ("getMarc", 4),
            ("getNationalDestinationCodeLength", 1),
            ("getNationalNumberLength", 1),
        ] {
            expected_failures.insert((source, getter.to_owned()), count);
        }
    }
    for (getter, count) in [
        ("getCallingCode", 250),
        ("getCurrency", 250),
        ("getCurrencies", 250),
    ] {
        expected_failures.insert(("getters_shortlist", getter.to_owned()), count);
    }
    assert_eq!(failures, expected_failures, "the getters PHP fails on");
}

#[test]
fn construction_matches_php() {
    for row in fixture("country.json")["construct"]
        .as_array()
        .into_iter()
        .flatten()
    {
        let id = row["id"].as_str().unwrap();
        let result = Country::new(attributes(&row["attributes"]));
        if row["result"]["ok"].as_bool().unwrap() {
            assert!(result.is_ok(), "{id}");
        } else {
            // A missing attribute gives PHP's Exception and a mistyped one a TypeError. Both are
            // the port's typed error.
            assert_eq!(
                result,
                Err(CountryError::MissingMandatoryAttributes),
                "{id}: PHP threw {}",
                row["result"]["error"]
            );
        }
    }
}

#[test]
fn attribute_access_matches_php() {
    let rows = &fixture("country.json")["attributes"];
    let value_of = |id: &str| case(rows, id)["value"].clone();

    let egypt = country("eg").unwrap();
    let expected = &cases("country_file.jsonl")
        .into_iter()
        .find(|row| row["code"] == "EG")
        .unwrap()["attributes"];
    assert_eq!(value_of("country-get-null-returns-all-attributes"), json!(true));
    assert_eq!(value_of("country-get-attributes"), json!(true));
    let egypt_attributes = json!(egypt.attributes());
    assert_same(&egypt_attributes, expected, "the attributes of Egypt");
    assert_eq!(
        egypt.attributes().keys().collect::<Vec<_>>(),
        expected.as_object().unwrap().keys().collect::<Vec<_>>(),
        "the order of the attributes"
    );

    let mut subject = egypt.clone();
    for row in rows.as_array().into_iter().flatten() {
        let id = row["id"].as_str().unwrap();
        let Some(key) = id.strip_prefix("country-get:") else {
            continue;
        };
        let expected = &row["value"];
        // A stored null and a missing key both read as None: `Some(Null)` is not the same.
        if expected["value"].is_null() {
            assert_eq!(subject.get(key), None, "{id}: null");
        } else {
            assert_same(subject.get(key).unwrap(), &expected["value"], id);
        }
        assert_eq!(
            subject.get_or(key, &json!("DEFAULT")),
            &expected["with-default"],
            "{id} with a default"
        );
    }

    // The `set` cases follow each other on one instance, as they do in PHP.
    subject.set("a.b", "literal_dotted");
    subject.set("null_key", Value::Null);
    subject.set("capital", "New Capital");
    let value = value_of("country-set-literal-dotted-key");
    assert_eq!(subject.get("a.b"), Some(&value[0]));
    assert_eq!(
        subject.attributes().contains_key("a.b"),
        value[1].as_bool().unwrap()
    );

    let value = value_of("country-set-null-then-get-uses-default");
    assert!(value[0].is_null());
    assert_eq!(subject.get("null_key"), None);
    assert_eq!(subject.get_or("null_key", &json!("DEFAULT")), &value[1]);

    let value = value_of("country-set-overwrites-and-getters-follow");
    assert_eq!(subject.get("capital"), Some(&value[0]));
    assert_eq!(subject.capital(), value[1].as_str());

    assert_eq!(value_of("country-set-returns-the-same-instance"), json!(true));
    assert!(std::ptr::eq(subject.set("k", 1), &subject));

    let value = value_of("country-set-attributes-replaces-without-validation");
    subject.set_attributes(attributes(&json!({"foo": "bar"})));
    assert_same(&json!(subject.attributes()), &value[0], "set-attributes");
    assert_eq!(subject.get("foo"), Some(&value[1]));
    assert_eq!(subject.get("capital"), None);
    assert_eq!(subject.capital(), None);
}

#[test]
fn currency_and_language_map_getters_reject_nonempty_lists() {
    let mut eg = country("eg").unwrap();
    eg.set("currency", json!(["test", 42]))
        .set("languages", json!(["first", 42]));
    assert!(eg.currencies().is_none());
    assert!(eg.languages().is_none());

    eg.set("currency", json!([])).set("languages", json!([]));
    assert!(eg.currencies().is_some_and(Map::is_empty));
    assert!(eg.languages().is_some_and(Map::is_empty));
}

#[test]
fn lookups_by_code_match_php() {
    let eg = country("eg").unwrap();
    let ch = country("ch").unwrap();
    let us = country("us").unwrap();
    let aq = country("aq").unwrap();
    let shortlist = countries_hydrated().unwrap();
    let short = &shortlist["eg"];

    for row in fixture("country.json")["by_code"]
        .as_array()
        .into_iter()
        .flatten()
    {
        let id = row["id"].as_str().unwrap();
        let expected = &row["result"];
        let actual = match id {
            "country-native-name-eg-ara" => text(eg.native_name(Some("ara"))),
            "country-native-name-eg-upper" => text(eg.native_name(Some("ARA"))),
            "country-native-name-ch-deu" => text(ch.native_name(Some("deu"))),
            "country-native-name-ch-upper" => text(ch.native_name(Some("DEU"))),
            "country-native-name-ch-unknown-falls-back-to-first" => text(ch.native_name(Some("zzz"))),
            "country-native-name-ch-none" => text(ch.native_name(None)),
            "country-native-name-shortlist-shape" => json!([
                text(short.native_name(None)),
                text(short.native_name(Some("deu")))
            ]),
            "country-native-official-name-ch-fra" => text(ch.native_official_name(Some("fra"))),
            "country-native-official-name-ch-upper" => text(ch.native_official_name(Some("FRA"))),
            "country-native-official-name-ch-unknown" => text(ch.native_official_name(Some("zzz"))),
            "country-native-official-name-shortlist-shape" => text(short.native_official_name(None)),
            "country-language-ch-fra" => text(ch.language(Some("fra"))),
            "country-language-ch-upper" => text(ch.language(Some("FRA"))),
            "country-language-ch-unknown-falls-back-to-first" => text(ch.language(Some("zzz"))),
            "country-language-us-upper" => text(us.language(Some("ENG"))),
            "country-language-aq-has-none" => {
                json!([text(aq.language(None)), text(aq.language(Some("eng")))])
            }
            "country-language-shortlist-shape" => text(short.language(None)),
            "country-currency-eg-lower" => map(eg.currency(Some("egp"))),
            "country-currency-eg-upper" => map(eg.currency(Some("EGP"))),
            "country-currency-eg-unknown-falls-back-to-first" => map(eg.currency(Some("zzz"))),
            "country-currency-aq-has-none" => json!([map(aq.currency(None)), map(aq.currency(Some("ZZZ")))]),
            // PHP throws a TypeError on the short list's shape, where the currency is a code.
            "country-currency-shortlist-shape" => map(short.currency(None)),
            // It throws for the calling code too. The port returns the code itself.
            "country-calling-code-shortlist-shape" => {
                json!([text(short.calling_code()), text(shortlist["aq"].calling_code())])
            }
            // A record with two currencies: the named lookup, then the fallback to the first.
            "country-currency-named-second-of-two" => {
                let two = modified(
                    "eg",
                    &[(
                        "currency",
                        json!({"EUR": {"iso_4217_code": "EUR"}, "USD": {"iso_4217_code": "USD"}}),
                    )],
                );
                json!([
                    map(two.currency(Some("usd"))),
                    map(two.currency(Some("EUR"))),
                    map(two.currency(Some("chf"))),
                    map(two.currency(None)),
                    map(two.currency(Some("zzz"))),
                ])
            }
            // A literal top-level key with a dotted name wins over the path, as in PHP's get().
            "country-native-name-literal-dotted-key" => {
                let c = modified("be", &[("name.native.eng.common", json!("literal-native"))]);
                json!([
                    text(c.native_name(Some("ENG"))),
                    text(c.native_name(Some("deu"))),
                    text(c.native_name(None))
                ])
            }
            "country-native-official-name-literal-dotted-key" => {
                let c = modified("be", &[("name.native.deu.official", json!("literal-official"))]);
                json!([
                    text(c.native_official_name(Some("DEU"))),
                    text(c.native_official_name(Some("fra")))
                ])
            }
            "country-language-literal-dotted-key" => {
                let c = modified("be", &[("languages.nld", json!("LITERAL-DUTCH"))]);
                json!([
                    text(c.language(Some("NLD"))),
                    text(c.language(Some("fra"))),
                    text(c.language(Some("ENG")))
                ])
            }
            "country-language-literal-dotted-key-other-case" => {
                text(modified("be", &[("languages.NLD", json!("UPPER-LITERAL"))]).language(Some("nld")))
            }
            "country-currency-literal-dotted-key" => map(modified(
                "eg",
                &[("currency.USD", json!({"iso_4217_code": "USD", "literal": true}))],
            )
            .currency(Some("usd"))),
            "country-currency-literal-dotted-key-other-case" => {
                map(modified("eg", &[("currency.usd", json!(["lower-case-literal"]))]).currency(Some("usd")))
            }
            // PHP's mb_strtolower keeps a word's final sigma.
            "country-language-final-sigma" => {
                let c = modified(
                    "be",
                    &[(
                        "languages",
                        json!({"fra": "fallback", "ας": "final sigma", "σ": "medial sigma", "οδος": "street"}),
                    )],
                );
                json!([
                    text(c.language(Some("ΑΣ"))),
                    text(c.language(Some("Σ"))),
                    text(c.language(Some("ΟΔΟΣ"))),
                    text(c.language(Some("σ")))
                ])
            }
            // A list getter on a map the application set itself: PHP returns the map.
            "country-tld-on-a-map" => {
                let c = modified("be", &[("tld", json!({"first": ".test"}))]);
                json!([text(c.tld()), list(c.tlds())])
            }
            // PHP interpolates the code into a dotted path, so a code with dots in it walks on.
            "country-language-dotted-code" => {
                let dotted = json!({"first": "fallback", "alt": {"name": "path"}, "alt.name": "literal"});
                let walked = modified("be", &[("languages", dotted.clone())]);
                let literal = modified("be", &[("languages", dotted), ("languages.alt.name", json!("top-literal"))]);
                let scalar = modified("be", &[("languages", json!({"eng": "plain", "eng.x": "flat"}))]);
                json!([
                    text(walked.language(Some("ALT.NAME"))),
                    text(literal.language(Some("ALT.NAME"))),
                    text(scalar.language(Some("ENG.X"))),
                ])
            }
            "country-language-dotted-code-int" => {
                text(modified("be", &[("languages", json!({"eng": {"x": 1}, "eng.x": "flat"}))])
                    .language(Some("ENG.X")))
            }
            "country-native-name-dotted-code" => text(
                modified(
                    "be",
                    &[(
                        "name.native",
                        json!({"deu": {"common": {"deep": "nested"}, "deu.common": "flat"}, "deu.common": "literal"}),
                    )],
                )
                .native_name(Some("DEU.COMMON")),
            ),
            "country-currency-dotted-code" => json!([
                map(modified(
                    "eg",
                    &[("currency", json!({"EGP": {"iso_4217_code": "EGP", "EGP.x": "flat"}, "EGP.x": "other"}))],
                )
                .currency(Some("EGP.X"))),
                map(modified("eg", &[("currency", json!({"EGP": {"iso_4217_code": {"deep": "d"}}}))])
                    .currency(Some("EGP.ISO_4217_CODE"))),
            ]),
            // A truthy value of another type makes PHP throw: the getter doesn't fall back.
            "country-calling-code-truthy-int-first" => text(
                modified("be", &[("dialling.calling_code", json!([123])), ("calling_code", json!(["flat"]))])
                    .calling_code(),
            ),
            "country-calling-code-falsy-first" => text(
                modified("be", &[("dialling.calling_code", json!(["0"])), ("calling_code", json!(["flat"]))])
                    .calling_code(),
            ),
            "country-calling-code-null-dialling" => {
                text(modified("be", &[("dialling.calling_code", Value::Null)]).calling_code())
            }
            "country-calling-code-string-flat" => text(
                modified("be", &[("dialling.calling_code", json!([])), ("calling_code", json!("20"))])
                    .calling_code(),
            ),
            "country-calling-code-bool-first" => {
                text(modified("be", &[("dialling.calling_code", json!([true]))]).calling_code())
            }
            // A null on the way falls through `??` or `?:`, as a missing key does.
            "country-native-name-null-field" => {
                let c = modified("be", &[("name.native.deu.common", Value::Null)]);
                json!([text(c.native_name(Some("DEU"))), text(c.native_name(Some("deu")))])
            }
            "country-language-null-literal" => {
                text(modified("be", &[("languages.fra", Value::Null)]).language(Some("FRA")))
            }
            "country-language-null-first" => {
                // A null native language in front of the others, as PHP's `+` keeps it.
                let mut languages = serde_json::Map::new();
                languages.insert("fra".to_owned(), Value::Null);
                let belgium = country("be").unwrap_or_else(|error| panic!("{error}"));
                for (key, value) in belgium.get("languages").and_then(Value::as_object).into_iter().flatten() {
                    languages.entry(key.clone()).or_insert(value.clone());
                }
                let c = modified("be", &[("languages", Value::Object(languages))]);
                json!([text(c.language(Some("fra"))), text(c.language(None))])
            }
            // A literal dotted key next to the map: `get()` finds it first, and so does language().
            "country-language-literal-key-beside-the-map" => {
                let mut attributes = country_raw("eg").unwrap();
                attributes.insert("languages.ara".to_owned(), json!("literal"));
                let c = Country::new(attributes).unwrap();
                json!([
                    text(c.get("languages.ara").and_then(Value::as_str)),
                    text(c.language(Some("ara"))),
                    text(c.language(Some("ARA"))),
                    text(c.language(Some("deu"))),
                ])
            }
            other => panic!("no lookup for {other}"),
        };
        if id == "country-tld-on-a-map" {
            // The first value is read as in PHP. The list getter gives `None` where PHP returns
            // the map: a documented difference, the getter is typed for a list.
            assert_eq!(actual[0], expected["value"][0], "{id}");
            assert!(actual[1].is_null(), "{id}");
        } else if id == "country-calling-code-string-flat" {
            // The flat attribute holds the code itself, where PHP's `current()` throws. The port
            // returns the code, its documented repair for the short list's shape.
            assert_eq!(actual, json!("20"), "{id}: PHP threw {}", expected["error"]);
        } else if id == "country-calling-code-shortlist-shape" {
            assert_eq!(
                actual,
                json!(["20", Value::Null]),
                "{id}: PHP threw {}",
                expected["error"]
            );
        } else if expected["ok"].as_bool().unwrap() {
            assert_same(&actual, &expected["value"], id);
        } else {
            assert!(
                actual.is_null(),
                "{id}: PHP threw {}, the port gave {actual}",
                expected["error"]
            );
        }
    }
}

#[test]
#[cfg(feature = "translations")]
fn translations_match_php() {
    for row in fixture("country.json")["translations"]
        .as_array()
        .into_iter()
        .flatten()
    {
        let id = row["id"].as_str().unwrap();
        let code = id.strip_prefix("country-translations-").unwrap();
        let country = country(code).unwrap();
        assert_same(&json!(country.translations()), &row["all"], id);
        for (name, language) in [
            ("eng", Some("eng")),
            ("ENG", Some("ENG")),
            ("none", None),
            ("unknown", Some("zzz")),
        ] {
            let translation = country.translation(language).map_or(Value::Null, Value::Object);
            assert_same(&translation, &row[name], &format!("{id}: {name}"));
        }
        // Every language, asked for by name.
        let named = row["named"].as_object().unwrap();
        assert_eq!(
            row["all"].as_object().unwrap().len(),
            named.len(),
            "{id}: one named result per language"
        );
        for (language, expected) in named {
            let translation = country
                .translation(Some(language))
                .map_or(Value::Null, Value::Object);
            assert_same(&translation, expected, &format!("{id}: {language}"));
        }
    }
}

#[test]
#[cfg(feature = "translations")]
fn translations_after_set_match_php() {
    let rows = &fixture("country.json")["translations_after_set"];
    // A native scalar: PHP throws a TypeError. The port gives None, without falling back to the
    // first language.
    let scalar = modified("aq", &[("name.native", json!({"fra": "oops"}))]);
    let result = &case(rows, "country-translation-native-scalar")["result"];
    assert_eq!(
        result["error"], "TypeError",
        "a native scalar is a TypeError in PHP"
    );
    assert!(scalar.translation(Some("fra")).is_none(), "native scalar");
    // The other languages are untouched.
    assert!(
        !scalar.translation(Some("deu")).is_none(),
        "another language still translates"
    );

    // A native list: PHP returns it. The port's map can hold neither a list nor a scalar, so it
    // gives None: a documented difference.
    let list = modified("aq", &[("name.native", json!({"fra": ["test"]}))]);
    assert_eq!(
        case(rows, "country-translation-native-list")["result"]["value"],
        json!([["test"], ["test"]])
    );
    assert!(list.translation(Some("fra")).is_none(), "native list");
    assert_eq!(
        list.translations()["fra"],
        json!(["test"]),
        "the merged map holds the list"
    );

    // A native null overrides the package's translation, and the `??` gives the first language.
    let null = modified("aq", &[("name.native", json!({"fra": Value::Null}))]);
    let expected = case(rows, "country-translation-native-null")["result"]["value"].clone();
    assert_same(
        &null.translation(Some("fra")).map_or(Value::Null, Value::Object),
        &expected,
        "native null",
    );
    assert!(
        null.translations()["fra"].is_null(),
        "the merged map holds the null"
    );

    // PHP renumbers an integer key in the merged translations. The port does the same.
    let numeric = modified(
        "aq",
        &[("name.native", json!({"10": {"common": "ten", "official": "ten"}}))],
    );
    let expected = case(rows, "country-translations-numeric-native-key")["result"]["value"].clone();
    assert_same(&json!(numeric.translations()), &expected, "integer native key");

    // PHP numbers integer keys from 0 in order of appearance, whatever their sign, and the name
    // is asked for by that number. A key beyond PHP's integer range stays a string, and a list
    // of names is merged under 0, 1, ... as well.
    for (id, natives) in [
        (
            "country-translations-integer-native-keys",
            json!({"20": {"common": "twenty"}, "10": {"common": "ten"}, "-2": {"common": "minus two"}}),
        ),
        (
            "country-translations-integer-key-limits",
            json!({
                "9223372036854775808": {"common": "over"},
                "-9223372036854775808": {"common": "under"},
                "05": {"common": "padded"},
                "20": {"common": "twenty"},
            }),
        ),
        (
            "country-translations-native-list-of-lists",
            json!([{"common": "first"}, {"common": "second"}]),
        ),
        (
            "country-translations-sort-order",
            json!({
                "20": {"common": "key 20"},
                "11": {"common": "key 11"},
                "9": {"common": "key 9"},
                "8": {"common": "key 8"},
                "7": {"common": "key 7"},
                "6": {"common": "key 6"},
                "5": {"common": "key 5"},
                "4": {"common": "key 4"},
                "3": {"common": "key 3"},
                "2": {"common": "key 2"},
                "10": {"common": "key 10"},
                "-0": {"common": "key -0"},
                "1.5": {"common": "key 1.5"},
                "1e3": {"common": "key 1e3"},
                "05": {"common": "key 05"},
            }),
        ),
        (
            "country-translations-overflow-integer-keys",
            json!({"9223372036854775809": {"common": "higher"}, "9223372036854775808": {"common": "lower"}}),
        ),
        (
            "country-translations-decimal-zero-key",
            json!({"+0.1": {"common": "plus tenth"}, "0.": {"common": "zero point"}}),
        ),
    ] {
        let value = &case(rows, id)["result"]["value"];
        let country = modified("aq", &[("name.native", natives)]);
        assert_same(&json!(country.translations()), &value["all"], id);
        for (language, expected) in value["named"].as_object().into_iter().flatten() {
            let translation = country
                .translation(Some(language))
                .map_or(Value::Null, Value::Object);
            assert_same(&translation, expected, &format!("{id}: {language}"));
        }
        let none = country.translation(None).map_or(Value::Null, Value::Object);
        assert_same(&none, &value["none"], &format!("{id}: none"));
    }
    // A key that was renumbered is gone: `-2` is now `2`, so PHP gives the first language.
    let integer_keys = modified(
        "aq",
        &[(
            "name.native",
            json!({"20": {"common": "twenty"}, "10": {"common": "ten"}, "-2": {"common": "minus two"}}),
        )],
    );
    let expected = &case(rows, "country-translations-integer-native-keys")["result"]["value"]["minus_two"];
    assert_same(
        &integer_keys
            .translation(Some("-2"))
            .map_or(Value::Null, Value::Object),
        expected,
        "minus two after renumbering",
    );

    // Native names that are a scalar: a TypeError in PHP, typed `?array` as `getNativeNames()` is.
    // `translation()` gives None; `translations()`, which can't fail, leaves the names out.
    let scalar_names = modified("aq", &[("name.native", json!("oops"))]);
    assert!(scalar_names.translation(Some("deu")).is_none(), "scalar natives");
    let result = &case(rows, "country-translation-native-names-scalar")["result"];
    assert_eq!(result["error"], "TypeError", "native names that are a scalar");
    let antarctica = country("aq").unwrap();
    let natives = antarctica.native_names();
    let expected = &mut fixture("country.json")["translations"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|row| row["id"] == "country-translations-aq")
        .unwrap()["all"]
        .clone();
    // The English names are always merged, with or without native names.
    for code in natives
        .into_iter()
        .flatten()
        .map(|(code, _)| code)
        .filter(|code| code.as_str() != "eng")
    {
        expected.as_object_mut().unwrap().shift_remove(code);
    }
    assert_same(
        &json!(scalar_names.translations()),
        expected,
        "translations() leaves a scalar out",
    );

    // Keys whose comparison is not a consistent order: " 10" is a number next to "0" and a text
    // next to "!", and two integers beyond PHP's range tie with their decimal form but not with
    // each other. PHP's sort of such a comparison is its own: the port holds the same names and
    // answers every one of them the same, and only which one comes first may differ.
    let sorted = |value: &Value| {
        let mut keys: Vec<String> = value.as_object().unwrap().keys().cloned().collect();
        keys.sort();
        keys
    };
    for (id, code, natives) in [
        (
            "country-translations-circular-keys",
            "aq",
            json!({" 10": {"common": "spaced ten"}, "!": {"common": "bang"}, "10": {"common": "ten"}}),
        ),
        (
            "country-translations-tied-overflow-keys",
            "eg",
            json!({
                "9223372036854775809": {"common": "9223372036854775809"},
                "9223372036854775808.0": {"common": "9223372036854775808.0"},
                "9223372036854775808": {"common": "9223372036854775808"},
            }),
        ),
    ] {
        let value = &case(rows, id)["result"]["value"];
        let country = modified(code, &[("name.native", natives)]);
        let merged = json!(country.translations());
        assert_eq!(sorted(&merged), sorted(&value["all"]), "{id}: the same names");
        for (language, expected) in value["named"].as_object().unwrap() {
            let translation = country
                .translation(Some(language))
                .map_or(Value::Null, Value::Object);
            assert_same(&translation, expected, &format!("{id}: {language}"));
        }
    }
}

#[test]
#[cfg(feature = "divisions")]
fn divisions_match_php() {
    for row in fixture("country.json")["divisions"]
        .as_array()
        .into_iter()
        .flatten()
    {
        let id = row["id"].as_str().unwrap();
        let code = id.strip_prefix("country-divisions-").unwrap();
        let country = country(code).unwrap();
        let divisions = country
            .divisions()
            .unwrap_or_else(|| panic!("{id}: no divisions"));
        let entries: Vec<(String, &Value)> = match divisions {
            Value::Object(map) => map.iter().map(|(key, value)| (key.clone(), value)).collect(),
            // Iceland and Panama hold a list, which PHP keys with ints.
            Value::Array(items) => items
                .iter()
                .enumerate()
                .map(|(index, value)| (index.to_string(), value))
                .collect(),
            other => panic!("{id}: {other}"),
        };
        let key_text = |key: &Value| match key {
            Value::String(key) => key.clone(),
            Value::Number(index) => index.to_string(),
            other => panic!("{id}: unexpected key {other}"),
        };
        let keys: Vec<String> = row["keys"]
            .as_array()
            .into_iter()
            .flatten()
            .map(key_text)
            .collect();
        assert_eq!(
            entries.iter().map(|(key, _)| key.clone()).collect::<Vec<_>>(),
            keys,
            "{id}: the keys"
        );

        let unnamed: Vec<&str> = entries
            .iter()
            .filter(|(_, division)| division.get("name") == Some(&Value::Null))
            .map(|(key, _)| key.as_str())
            .collect();
        let expected: Vec<&str> = row["null-name-keys"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|key| key.as_str().unwrap())
            .collect();
        assert_eq!(unnamed, expected, "{id}: divisions without a name");

        assert_same(entries[0].1, &row["first"], id);
        assert_same(
            &country.division("0").cloned().unwrap_or(Value::Null),
            &row["index-0"],
            id,
        );
        assert_same(
            &country.division("NOPE").cloned().unwrap_or(Value::Null),
            &row["missing"],
            id,
        );
        let lowercase = country
            .division(&keys[0].to_lowercase())
            .cloned()
            .unwrap_or(Value::Null);
        assert_same(&lowercase, &row["lowercase-first-key"], id);
    }
}

#[test]
fn runtime_lists_and_assets_match_php() {
    for row in fixture("country.json")["runtime_lists"]
        .as_array()
        .into_iter()
        .flatten()
    {
        let id = row["id"].as_str().unwrap();
        let mut country = country("eg").unwrap();
        country.set("iso_3166_1_alpha2", row["code"].as_str().unwrap());
        let _ = id;

        #[cfg(feature = "timezones")]
        {
            let expected = &row["timezones"];
            match (expected["ok"].as_bool().unwrap(), expected["value"].is_null()) {
                (true, false) => assert_same(&strings(country.timezones()), &expected["value"], id),
                // PHP returns null for an empty code.
                (true, true) => assert!(country.timezones().is_none(), "{id}"),
                // PHP throws a ValueError for another length. The port gives an empty list.
                (false, _) => assert_eq!(
                    country.timezones(),
                    Some(&[][..]),
                    "{id}: PHP threw {}",
                    expected["error"]
                ),
            }
        }
        #[cfg(feature = "locales")]
        {
            let expected = &row["locales"];
            match (expected["ok"].as_bool().unwrap(), expected["value"].is_null()) {
                (true, false) => assert_same(&strings(country.locales()), &expected["value"], id),
                (true, true) => assert!(country.locales().is_none(), "{id}"),
                (false, _) => panic!("{id}: the locale list can't fail"),
            }
        }

        // These rows hold a digest itself, not the digest object of the sweep.
        #[cfg(any(feature = "flags", feature = "geodata"))]
        let digest_text =
            |value: Option<&str>| value.map_or(Value::Null, |value| Value::String(sha256(value)));
        #[cfg(feature = "flags")]
        assert_eq!(digest_text(country.flag()), row["flag"], "{id}: flag");
        #[cfg(feature = "geodata")]
        assert_eq!(digest_text(country.geojson()), row["geojson"], "{id}: outline");
        #[cfg(feature = "divisions")]
        {
            let divisions = country.divisions().map(|divisions| match divisions {
                Value::Object(map) => map.len(),
                Value::Array(items) => items.len(),
                _ => 0,
            });
            assert_eq!(
                divisions.map(|count| json!(count)).unwrap_or(Value::Null),
                row["divisions"],
                "{id}: divisions"
            );
        }
    }
}

#[test]
fn validation_predicates_match_php() {
    let validation = fixture("validation.json");
    for (rule, predicate, length) in [
        ("country", is_valid_country as fn(&str) -> bool, 2),
        ("currency", is_valid_currency as fn(&str) -> bool, 3),
    ] {
        for row in validation["rules"][rule].as_array().into_iter().flatten() {
            let Some(value) = row["value"].as_str() else {
                continue;
            };
            // Laravel skips a blank value, so PHP passes it without asking the rule. The rule
            // itself counts characters, and a blank value never has enough of them.
            let expected = row["passes"].as_bool().unwrap() && value.chars().count() == length;
            assert_eq!(predicate(value), expected, "{}", row["id"].as_str().unwrap());
        }
    }
    let registered = &validation["provider"][0]["value"];
    assert_eq!(registered["country"], json!(true));
    assert_eq!(registered["currency"], json!(true));
}

#[test]
fn the_docs_name_the_pinned_runtime() {
    // The README and the data page state the ICU and time zone database versions of the
    // environment the embedded lists came from. They must follow the manifest.
    let manifest = fixture("manifest.json");
    let icu = manifest["icu"].as_str().unwrap();
    let tzdata = manifest["tzdata"].as_str().unwrap();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for file in ["README.md", "docs/data-and-features.md"] {
        let text = std::fs::read_to_string(root.join(file)).unwrap();
        assert!(
            text.contains(&format!("ICU {icu}")),
            "{file} doesn't name ICU {icu}"
        );
        assert!(
            text.contains(&format!("tzdata {tzdata}"))
                || text.contains(&format!("time zone database {tzdata}")),
            "{file} doesn't name time zone database {tzdata}"
        );
    }
}

#[test]
fn every_public_method_of_the_package_has_a_row_in_the_coverage_matrix() {
    let inventory = fixture("inventory.json");
    let matrix = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../parity.toml")).unwrap();
    for method in inventory["methods"].as_array().unwrap() {
        // `Rinvex\Country\Country::getName` ends in the short name the matrix quotes.
        let name = method["method"].as_str().unwrap().rsplit('\\').next().unwrap();
        assert!(
            matrix.contains(&format!("{name}(")),
            "{name} has no row in parity.toml"
        );
    }
    for helper in inventory["helpers"].as_array().unwrap() {
        // The matrix quotes a helper as, for instance, `country($code, $hydrate = true)`.
        let helper = format!("`{}(", helper.as_str().unwrap());
        assert!(
            matrix.contains(&helper),
            "helper {helper} has no row in parity.toml"
        );
    }

    // The count parity.toml promises is the number of cases the fixtures hold.
    let declared = matrix
        .lines()
        .find_map(|line| line.trim().strip_prefix("count = "))
        .and_then(|count| count.parse::<u64>().ok())
        .unwrap();
    assert_eq!(
        declared,
        fixture("manifest.json")["cases"].as_u64().unwrap(),
        "[fixtures] count"
    );
}
