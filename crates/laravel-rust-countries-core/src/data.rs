//! Embedded gzip-compressed country datasets and lazy `LazyLock` caches.
//!
//! Provenance: `rinvex/countries` v9.1.0 (`7ece458023997be0a1ea2b547b3919818b70a6c1`, MIT).

use std::io::Read;
use std::sync::LazyLock;

use flate2::read::GzDecoder;
use indexmap::IndexMap;
use serde::de::DeserializeOwned;
use serde_json::Value;

static SHORTLIST_GZ: &[u8] = include_bytes!("../data/shortlist.json.gz");
static LONGLIST_GZ: &[u8] = include_bytes!("../data/longlist.json.gz");
static OVERRIDES_GZ: &[u8] = include_bytes!("../data/per_country_overrides.json.gz");

#[cfg(feature = "translations")]
static TRANSLATIONS_GZ: &[u8] = include_bytes!("../data/translations.json.gz");

#[cfg(feature = "divisions")]
static DIVISIONS_GZ: &[u8] = include_bytes!("../data/divisions.json.gz");

#[cfg(feature = "flags")]
static FLAGS_GZ: &[u8] = include_bytes!("../data/flags.json.gz");

#[cfg(feature = "geodata")]
static GEODATA_GZ: &[u8] = include_bytes!("../data/geodata.json.gz");

#[cfg(any(feature = "timezones", feature = "locales"))]
static TIMEZONES_LOCALES_GZ: &[u8] = include_bytes!("../data/timezones_locales.json.gz");

fn decode_gz<T: DeserializeOwned>(bytes: &[u8]) -> T {
    let mut decoder = GzDecoder::new(bytes);
    let mut json = Vec::new();
    let _ = decoder.read_to_end(&mut json);
    match serde_json::from_slice(&json) {
        Ok(v) => v,
        Err(err) => panic!("invalid embedded dataset: {err}"),
    }
}

static SHORTLIST: LazyLock<IndexMap<String, Value>> = LazyLock::new(|| decode_gz(SHORTLIST_GZ));
static LONGLIST: LazyLock<IndexMap<String, Value>> = LazyLock::new(|| decode_gz(LONGLIST_GZ));
static OVERRIDES: LazyLock<IndexMap<String, Value>> = LazyLock::new(|| decode_gz(OVERRIDES_GZ));

#[cfg(feature = "translations")]
static TRANSLATIONS: LazyLock<IndexMap<String, Value>> = LazyLock::new(|| decode_gz(TRANSLATIONS_GZ));

#[cfg(feature = "divisions")]
static DIVISIONS: LazyLock<IndexMap<String, Value>> = LazyLock::new(|| decode_gz(DIVISIONS_GZ));

#[cfg(feature = "flags")]
static FLAGS: LazyLock<IndexMap<String, String>> = LazyLock::new(|| decode_gz(FLAGS_GZ));

#[cfg(feature = "geodata")]
static GEODATA: LazyLock<IndexMap<String, String>> = LazyLock::new(|| decode_gz(GEODATA_GZ));

#[cfg(any(feature = "timezones", feature = "locales"))]
#[derive(serde::Deserialize)]
struct TimezonesLocalesBundle {
    timezones: IndexMap<String, Vec<String>>,
    locales: IndexMap<String, Vec<String>>,
}

#[cfg(any(feature = "timezones", feature = "locales"))]
static TIMEZONES_LOCALES: LazyLock<TimezonesLocalesBundle> =
    LazyLock::new(|| decode_gz(TIMEZONES_LOCALES_GZ));

pub(crate) fn shortlist() -> &'static IndexMap<String, Value> {
    &SHORTLIST
}

pub(crate) fn longlist() -> &'static IndexMap<String, Value> {
    &LONGLIST
}

/// Look up a single country's raw attributes from per-country data (`resources/data/<code>.json`).
pub(crate) fn per_country(code_lower: &str) -> Option<&'static Value> {
    if let Some(v) = OVERRIDES.get(code_lower) {
        return Some(v);
    }
    LONGLIST.get(code_lower)
}

#[cfg(feature = "translations")]
pub(crate) fn translations(code_lower: &str) -> Option<&'static Value> {
    TRANSLATIONS.get(code_lower)
}

#[cfg(feature = "divisions")]
pub(crate) fn divisions(code_lower: &str) -> Option<&'static Value> {
    DIVISIONS.get(code_lower)
}

#[cfg(feature = "flags")]
pub(crate) fn flag(code_lower: &str) -> Option<&'static str> {
    FLAGS.get(code_lower).map(String::as_str)
}

#[cfg(feature = "geodata")]
pub(crate) fn geojson(code_lower: &str) -> Option<&'static str> {
    GEODATA.get(code_lower).map(String::as_str)
}

#[cfg(feature = "timezones")]
pub(crate) fn timezones(code_lower: &str) -> Option<&'static [String]> {
    TIMEZONES_LOCALES.timezones.get(code_lower).map(Vec::as_slice)
}

#[cfg(feature = "locales")]
pub(crate) fn locales(code_lower: &str) -> Option<&'static [String]> {
    TIMEZONES_LOCALES.locales.get(code_lower).map(Vec::as_slice)
}
