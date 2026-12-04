//! Conformance tests verifying `laravel-rust-countries-core` against the pinned PHP oracle fixtures.

use std::path::Path;

use indexmap::IndexMap;
use laravel_rust_countries_core::{
    Country, CountryError, WhereKey, WhereOp, countries, countries_hydrated, countries_long,
    countries_long_hydrated, country, country_raw, currencies, currencies_long, is_valid_country,
    is_valid_currency, where_countries, where_eq,
};
use serde_json::Value;
use sha2::{Digest, Sha256};

fn load_fixture(name: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../conformance/fixtures")
        .join(name);
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("failed to read fixture {}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("failed to parse fixture {}: {e}", path.display()))
}

#[test]
fn loader_country_and_lists_match_php() {
    let fx = load_fixture("loader.json");

    // Valid single country lookups (including the 5 per-country override files)
    let valid = fx["country_valid"].as_object().unwrap();
    for (label, expected) in valid {
        let code = label.split('_').next().unwrap();
        let raw = country_raw(code).unwrap();
        let actual = Value::Object(raw.into_iter().collect());
        assert_eq!(&actual, expected, "country_raw({code}) mismatch for {label}");

        let hydrated = country(code).unwrap();
        let actual_h = Value::Object(hydrated.attributes().clone().into_iter().collect());
        assert_eq!(&actual_h, expected, "country({code}) mismatch for {label}");
    }

    // Invalid country lookups
    assert!(matches!(country("xx"), Err(CountryError::InvalidCountry { .. })));
    assert!(matches!(country(""), Err(CountryError::InvalidCountry { .. })));
    assert!(matches!(country("usa"), Err(CountryError::InvalidCountry { .. })));
    // Path traversal blocked
    assert!(matches!(
        country("../shortlist"),
        Err(CountryError::InvalidCountry { .. })
    ));

    // Shortlist
    let short = countries();
    assert_eq!(short.len(), fx["shortlist"]["count"].as_u64().unwrap() as usize);
    let expected_keys: Vec<String> = fx["shortlist"]["keys"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect();
    let actual_keys: Vec<String> = short.keys().cloned().collect();
    assert_eq!(actual_keys, expected_keys);
    for (code, expected) in fx["shortlist"]["samples"].as_object().unwrap() {
        assert_eq!(short.get(code).unwrap(), expected, "shortlist[{code}]");
    }

    // Hydrated shortlist succeeds for all 250 countries
    let short_h = countries_hydrated().unwrap();
    assert_eq!(short_h.len(), 250);
    assert_eq!(short_h["eg"].name(), Some("Egypt"));

    // Longlist
    let long = countries_long();
    assert_eq!(long.len(), fx["longlist"]["count"].as_u64().unwrap() as usize);
    for (code, expected) in fx["longlist"]["diffs_from_file"].as_object().unwrap() {
        assert_eq!(long.get(code).unwrap(), expected, "longlist[{code}]");
    }

    // Hydrated longlist succeeds for all 250 countries
    let long_h = countries_long_hydrated().unwrap();
    assert_eq!(long_h.len(), 250);
    assert_eq!(long_h["nl"].iso_alpha2(), Some("NL"));

    // Currencies shortlist & longlist
    let cur_short = currencies();
    assert_eq!(
        cur_short.len(),
        fx["currencies_shortlist"]["count"].as_u64().unwrap() as usize
    );
    let expected_cur_short = fx["currencies_shortlist"]["data"].as_object().unwrap();
    for (k, v) in expected_cur_short {
        assert_eq!(cur_short.get(k).map(String::as_str), v.as_str());
    }

    let cur_long = currencies_long();
    assert_eq!(
        cur_long.len(),
        fx["currencies_longlist"]["count"].as_u64().unwrap() as usize
    );
    let expected_cur_long = fx["currencies_longlist"]["data"].as_object().unwrap();
    for (k, v) in expected_cur_long {
        assert_eq!(cur_long.get(k), Some(v), "currencies_long[{k}]");
    }
}

#[test]
fn where_queries_match_php() {
    let fx = load_fixture("where.json");
    for case in fx["cases"].as_array().unwrap() {
        let id = case["id"].as_str().unwrap();
        let args = case["args"].as_array().unwrap();
        let expected_codes: Vec<String> = case["codes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_owned())
            .collect();

        let key = match &args[0] {
            Value::Null => WhereKey::Null,
            Value::String(s) => WhereKey::Dot(s.clone()),
            Value::Array(arr) => {
                WhereKey::Segments(arr.iter().map(|v| v.as_str().unwrap().to_owned()).collect())
            }
            other => panic!("unexpected key in {id}: {other}"),
        };

        let result = if args.len() == 2 {
            where_eq(key, args[1].clone())
        } else {
            let op = WhereOp::from(args[1].as_str().unwrap());
            where_countries(key, op, args[2].clone())
        };

        let actual_codes: Vec<String> = result.keys().cloned().collect();
        assert_eq!(actual_codes, expected_codes, "where case `{id}` failed");
    }
}

#[test]
fn country_getters_and_edge_cases_match_php() {
    let fx = load_fixture("country_getters.json");
    let samples = fx["samples"].as_object().unwrap();

    for (code, row) in samples {
        let c = country(code).unwrap();

        macro_rules! check_str {
            ($php:expr, $rust:expr) => {
                if row[$php]["ok"].as_bool().unwrap() {
                    let exp = row[$php]["value"].as_str();
                    assert_eq!($rust, exp, "{code}::{}", $php);
                }
            };
        }

        check_str!("getName", c.name());
        check_str!("getOfficialName", c.official_name());
        check_str!("getNativeName", c.native_name(None));
        check_str!("getNativeOfficialName", c.native_official_name(None));
        check_str!("getDemonym", c.demonym());
        check_str!("getCapital", c.capital());
        check_str!("getIsoAlpha2", c.iso_alpha2());
        check_str!("getIsoAlpha3", c.iso_alpha3());
        check_str!("getIsoNumeric", c.iso_numeric());
        check_str!("getTld", c.tld());
        check_str!("getLanguage", c.language(None));
        check_str!("getContinent", c.continent());
        check_str!("getLatitude", c.latitude());
        check_str!("getLongitude", c.longitude());
        check_str!("getLatitudeDesc", c.latitude_desc());
        check_str!("getLongitudeDesc", c.longitude_desc());
        check_str!("getMaxLatitude", c.max_latitude());
        check_str!("getMaxLongitude", c.max_longitude());
        check_str!("getMinLatitude", c.min_latitude());
        check_str!("getMinLongitude", c.min_longitude());
        check_str!("getRegion", c.region());
        check_str!("getSubregion", c.subregion());
        check_str!("getWorldRegion", c.world_region());
        check_str!("getRegionCode", c.region_code());
        check_str!("getSubregionCode", c.subregion_code());
        check_str!("isIndependent", c.is_independent());
        check_str!("getCallingCode", c.calling_code());
        check_str!("getNationalPrefix", c.national_prefix());
        check_str!("getInternationalPrefix", c.international_prefix());
        check_str!("getEdgar", c.edgar());
        check_str!("getItu", c.itu());
        check_str!("getMarc", c.marc());
        check_str!("getWmo", c.wmo());
        check_str!("getDs", c.ds());
        check_str!("getFifa", c.fifa());
        check_str!("getFips", c.fips());
        check_str!("getIoc", c.ioc());
        check_str!("getCowc", c.cowc());
        check_str!("getAr5", c.ar5());
        check_str!("getAddressFormat", c.address_format());
        check_str!("getDataProtection", c.data_protection());
        check_str!("getEmoji", c.emoji());

        if row["usesPostalCode"]["ok"].as_bool().unwrap() {
            assert_eq!(c.uses_postal_code(), row["usesPostalCode"]["value"].as_bool());
        }
        if row["isLandlocked"]["ok"].as_bool().unwrap() {
            assert_eq!(c.is_landlocked(), row["isLandlocked"]["value"].as_bool());
        }
        if row["isEuMember"]["ok"].as_bool().unwrap() {
            assert_eq!(c.is_eu_member(), row["isEuMember"]["value"].as_bool());
        }
        if row["getArea"]["ok"].as_bool().unwrap() {
            assert_eq!(c.area(), row["getArea"]["value"].as_f64(), "{code}::getArea");
        }
        if row["getGeonameid"]["ok"].as_bool().unwrap() {
            assert_eq!(c.geonameid(), row["getGeonameid"]["value"].as_i64());
        }
        if row["getGaul"]["ok"].as_bool().unwrap() {
            assert_eq!(c.gaul(), row["getGaul"]["value"].as_i64());
        }
        if row["getCown"]["ok"].as_bool().unwrap() {
            assert_eq!(c.cown(), row["getCown"]["value"].as_i64());
        }
        if row["getFao"]["ok"].as_bool().unwrap() {
            assert_eq!(c.fao(), row["getFao"]["value"].as_i64());
        }
        if row["getImf"]["ok"].as_bool().unwrap() {
            assert_eq!(c.imf(), row["getImf"]["value"].as_i64());
        }

        // Flag SHA-256 byte-for-byte parity
        let flag = c.flag();
        assert_eq!(flag.is_some(), row["getFlag_meta"]["present"].as_bool().unwrap());
        if let Some(svg) = flag {
            let hash = format!("{:x}", Sha256::digest(svg.as_bytes()));
            assert_eq!(Some(hash.as_str()), row["getFlag_meta"]["sha256"].as_str());
        }

        // GeoJSON SHA-256 byte-for-byte parity
        let geojson = c.geojson();
        assert_eq!(
            geojson.is_some(),
            row["getGeoJson_meta"]["present"].as_bool().unwrap()
        );
        if let Some(gj) = geojson {
            let hash = format!("{:x}", Sha256::digest(gj.as_bytes()));
            assert_eq!(Some(hash.as_str()), row["getGeoJson_meta"]["sha256"].as_str());
        }

        // Divisions presence & count
        let divs = c.divisions();
        assert_eq!(
            divs.is_some(),
            row["getDivisions_meta"]["present"].as_bool().unwrap()
        );
    }

    // Edge cases
    let edges = &fx["edge_cases"];
    let mut partial = IndexMap::new();
    partial.insert("name".to_owned(), serde_json::json!({"common": "Test"}));
    assert!(matches!(
        Country::new(partial),
        Err(CountryError::MissingMandatoryAttributes)
    ));

    let eg = country("eg").unwrap();
    let ch = country("ch").unwrap();
    let mut custom = eg.clone();
    custom.set("a.b", "literal_dotted");
    custom.set("null_key", Value::Null);
    assert_eq!(
        custom.get_or(Some("a.b"), Value::Null),
        edges["get_literal_dotted_wins"]
    );
    assert_eq!(
        custom.get_or(Some("null_key"), Value::String("fallback".to_owned())),
        edges["get_literal_null_uses_default"]
    );
    assert_eq!(
        eg.get_or(Some("extra.eu_member"), Value::String("fallback".to_owned())),
        edges["get_nested_null_survives"]
    );
    assert_eq!(
        eg.get_or(Some("does.not.exist"), Value::String("fallback".to_owned())),
        edges["get_missing_uses_default"]
    );

    assert_eq!(
        ch.native_name(Some("deu")),
        edges["native_name_specific_lang"]["ch_deu"].as_str()
    );
    assert_eq!(
        ch.native_name(Some("DEU")),
        edges["native_name_specific_lang"]["ch_DEU_upper"].as_str()
    );
    assert_eq!(
        ch.native_name(Some("zzz")),
        edges["native_name_specific_lang"]["ch_missing_fallback"].as_str()
    );

    assert_eq!(
        ch.language(Some("fra")),
        edges["language_specific"]["ch_fra"].as_str()
    );
    assert_eq!(
        ch.language(Some("FRA")),
        edges["language_specific"]["ch_FRA_upper"].as_str()
    );
    assert_eq!(
        ch.language(Some("zzz")),
        edges["language_specific"]["ch_missing_fallback"].as_str()
    );

    assert_eq!(
        eg.currency(Some("egp")),
        Some(&edges["currency_specific"]["eg_egp_lower"])
    );
    assert_eq!(
        eg.currency(Some("zzz")),
        Some(&edges["currency_specific"]["eg_missing_fallback"])
    );

    // Translations
    let eg_trans = eg.translations();
    assert_eq!(
        eg_trans.len(),
        edges["translations_eg"]["keys_count"].as_u64().unwrap() as usize
    );
    assert_eq!(
        eg.translation(Some("eng")),
        Some(edges["translations_eg"]["eng"].clone())
    );
    assert_eq!(
        eg.translation(Some("ENG")),
        Some(edges["translations_eg"]["ENG_case_sensitive_fallback"].clone())
    );
    assert_eq!(
        eg.translation(None),
        Some(edges["translations_eg"]["null_fallback"].clone())
    );

    // Divisions
    assert_eq!(eg.division("C"), Some(&edges["divisions_eg"]["C"]));
    assert_eq!(eg.division("c"), None);
    assert_eq!(eg.division("NOPE"), None);
    let is_c = country("is").unwrap();
    assert_eq!(is_c.division("0"), Some(&edges["divisions_is_list"]["0"]));
}

#[test]
fn timezones_and_locales_match_php_oracle_for_all_250_countries() {
    let fx = load_fixture("timezones_locales.json");
    let tz_map = fx["timezones"].as_object().unwrap();
    let loc_map = fx["locales"].as_object().unwrap();

    for (code, expected_tz) in tz_map {
        let c = country(code).unwrap();
        let actual_tz: Vec<Value> = c
            .timezones()
            .unwrap()
            .iter()
            .map(|s| Value::String(s.clone()))
            .collect();
        assert_eq!(&Value::Array(actual_tz), expected_tz, "timezones({code})");

        let actual_loc: Vec<Value> = c
            .locales()
            .unwrap()
            .iter()
            .map(|s| Value::String(s.clone()))
            .collect();
        assert_eq!(&Value::Array(actual_loc), &loc_map[code], "locales({code})");
    }
}

#[test]
fn validation_predicates_match_php() {
    let fx = load_fixture("validation.json");
    for case in fx["country"].as_array().unwrap() {
        if let Some(s) = case["value"].as_str() {
            assert_eq!(
                is_valid_country(s),
                case["valid"].as_bool().unwrap(),
                "country rule `{}`",
                case["id"]
            );
        }
    }
    for case in fx["currency"].as_array().unwrap() {
        if let Some(s) = case["value"].as_str() {
            assert_eq!(
                is_valid_currency(s),
                case["valid"].as_bool().unwrap(),
                "currency rule `{}`",
                case["id"]
            );
        }
    }
}
