//! The embedded data and its caches.
//!
//! Provenance: each bundle holds every file of one resource folder of `rinvex/countries` v9.1.0
//! (`7ece458023997be0a1ea2b547b3919818b70a6c1`), keyed by ISO 3166-1 alpha-2 code and stored
//! as raw text, byte for byte as PHP reads it. `scripts/embed-data` rebuilds the bundles. The
//! translations and the boundaries are mledoze/countries data and keep its terms: each sits in a
//! folder of its own, and `NOTICE` and `LICENSES/` in the crate have them. The SVG flags, which
//! the upstream credits to the same project, come with the upstream package and sit in a folder
//! of their own too.
//!
//! `timezones_locales.json.gz` is not upstream data: PHP computes those two lists from its runtime
//! (ICU and tzdata), not from the package. The bundle holds what the pinned conformance image
//! returned, and names that runtime in its `provenance` object.
//!
//! The bundles are compile-time constants that the tests compare with the PHP fixtures. A bundle
//! that fails to decompress or parse is therefore a packaging error: it panics at first use
//! instead of making every accessor fallible.

use std::io::Read;
use std::sync::LazyLock;

use flate2::read::GzDecoder;
use indexmap::IndexMap;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::lookup::{Fold, folded_get};

/// A resource folder before decoding: alpha-2 code -> raw file text.
type RawBundle = IndexMap<String, String>;

#[cfg(any(feature = "translations", feature = "divisions"))]
/// A resource folder after decoding: alpha-2 code -> decoded JSON.
type Maps = IndexMap<String, Value>;

static COUNTRIES: LazyLock<RawBundle> = LazyLock::new(|| decode(include_bytes!("../data/countries.json.gz")));

static SHORTLIST: LazyLock<IndexMap<String, Value>> = LazyLock::new(|| parse(countries_file("shortlist")));

static LONGLIST: LazyLock<IndexMap<String, Value>> = LazyLock::new(|| parse(countries_file("longlist")));

#[cfg(feature = "translations")]
static TRANSLATIONS: LazyLock<Maps> =
    LazyLock::new(|| decode_values(include_bytes!("../data/translations/translations.json.gz")));

#[cfg(feature = "divisions")]
static DIVISIONS: LazyLock<Maps> =
    LazyLock::new(|| decode_values(include_bytes!("../data/divisions.json.gz")));

#[cfg(feature = "flags")]
static FLAGS: LazyLock<RawBundle> = LazyLock::new(|| decode(include_bytes!("../data/flags/flags.json.gz")));

#[cfg(feature = "geodata")]
static GEODATA: LazyLock<RawBundle> =
    LazyLock::new(|| decode(include_bytes!("../data/geojson/geodata.json.gz")));

#[cfg(any(feature = "timezones", feature = "locales"))]
#[derive(serde::Deserialize)]
struct RuntimeLists {
    #[cfg(feature = "timezones")]
    timezones: IndexMap<String, Vec<String>>,
    #[cfg(feature = "locales")]
    locales: IndexMap<String, Vec<String>>,
}

#[cfg(any(feature = "timezones", feature = "locales"))]
static RUNTIME_LISTS: LazyLock<RuntimeLists> =
    LazyLock::new(|| decode(include_bytes!("../data/timezones_locales.json.gz")));

/// Fail because a bundle isn't what `scripts/embed-data` writes. Unreachable otherwise; see the
/// module docs.
#[cold]
fn corrupt(message: impl std::fmt::Display) -> ! {
    panic!("the embedded country data is corrupt: {message}")
}

fn decode<T: DeserializeOwned>(compressed: &'static [u8]) -> T {
    let mut json = Vec::new();
    if let Err(error) = GzDecoder::new(compressed).read_to_end(&mut json) {
        corrupt(error);
    }
    match serde_json::from_slice(&json) {
        Ok(value) => value,
        Err(error) => corrupt(error),
    }
}

#[cfg(any(feature = "translations", feature = "divisions"))]
fn decode_values(compressed: &'static [u8]) -> Maps {
    decode::<RawBundle>(compressed)
        .into_iter()
        .map(|(code, raw)| (code, parse(&raw)))
        .collect()
}

fn parse<T: DeserializeOwned>(raw: &str) -> T {
    match serde_json::from_str(raw) {
        Ok(value) => value,
        Err(error) => corrupt(error),
    }
}

fn countries_file(stem: &str) -> &'static str {
    match COUNTRIES.get(stem) {
        Some(raw) => raw,
        None => corrupt(format_args!("data/{stem}.json is missing")),
    }
}

/// Decode `data/<code>.json`, PHP's source for `CountryLoader::country($code, false)`. As in
/// PHP, the code is matched without regard to case. Only a code of two characters is looked up:
/// PHP reads `data/longlist.json` for `longlist`, decodes every country once and then fails on
/// the mandatory attributes, on every call.
pub(crate) fn country(code: &str) -> Option<IndexMap<String, Value>> {
    if code.chars().count() != 2 {
        return None;
    }
    folded_get(&COUNTRIES, code, Fold::Lower).map(|raw| parse(raw))
}

/// `data/shortlist.json`: every country with its short list of attributes.
pub(crate) fn shortlist() -> &'static IndexMap<String, Value> {
    &SHORTLIST
}

/// `data/longlist.json`: every country with all its attributes.
pub(crate) fn longlist() -> &'static IndexMap<String, Value> {
    &LONGLIST
}

/// Find the country in a list, as `array_key_exists(mb_strtolower($code), ...)`.
pub(crate) fn in_list(list: &'static IndexMap<String, Value>, code: &str) -> Option<&'static Value> {
    folded_get(list, code, Fold::Lower)
}

/// `translations/<code>.json`, decoded.
#[cfg(feature = "translations")]
pub(crate) fn translations(code: &str) -> Option<&'static Value> {
    folded_get(&TRANSLATIONS, code, Fold::Lower)
}

/// `divisions/<code>.json`, decoded.
#[cfg(feature = "divisions")]
pub(crate) fn divisions(code: &str) -> Option<&'static Value> {
    folded_get(&DIVISIONS, code, Fold::Lower)
}

/// `flags/<code>.svg`.
#[cfg(feature = "flags")]
pub(crate) fn flag(code: &str) -> Option<&'static str> {
    folded_get(&FLAGS, code, Fold::Lower).map(String::as_str)
}

/// `geodata/<code>.json`.
#[cfg(feature = "geodata")]
pub(crate) fn geojson(code: &str) -> Option<&'static str> {
    folded_get(&GEODATA, code, Fold::Lower).map(String::as_str)
}

/// What `DateTimeZone::listIdentifiers(PER_COUNTRY, $code)` returned in the pinned image.
#[cfg(feature = "timezones")]
pub(crate) fn timezones(code: &str) -> Option<&'static [String]> {
    folded_get(&RUNTIME_LISTS.timezones, code, Fold::Lower).map(Vec::as_slice)
}

/// The locales `ResourceBundle::getLocales('')` listed for the region, by the region code as
/// `Locale::getRegion()` spells it: `EG` for a country, `001` for a UN M49 region.
#[cfg(feature = "locales")]
pub(crate) fn locales(region: &str) -> Option<&'static [String]> {
    RUNTIME_LISTS.locales.get(region).map(Vec::as_slice)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> serde_json::Value {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../conformance/fixtures")
            .join(name);
        let text =
            std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        serde_json::from_str(&text).unwrap_or_else(|error| panic!("{name}: {error}"))
    }

    /// Whether this build embeds `folder` at all: each but `data` has a Cargo feature.
    fn enabled(folder: &str) -> bool {
        let features = [
            ("translations", cfg!(feature = "translations")),
            ("divisions", cfg!(feature = "divisions")),
            ("flags", cfg!(feature = "flags")),
            ("geodata", cfg!(feature = "geodata")),
        ];
        folder == "data" || features.iter().any(|(name, on)| *name == folder && *on)
    }

    /// How many upstream files of `folder` (data, translations, divisions, flags, geodata) are embedded.
    fn embedded(folder: &str) -> usize {
        match folder {
            "data" => COUNTRIES.len(),
            #[cfg(feature = "translations")]
            "translations" => TRANSLATIONS.len(),
            #[cfg(feature = "divisions")]
            "divisions" => DIVISIONS.len(),
            #[cfg(feature = "flags")]
            "flags" => FLAGS.len(),
            #[cfg(feature = "geodata")]
            "geodata" => GEODATA.len(),
            _ => 0,
        }
    }

    /// The raw bytes of one embedded file that a bundle holds undecoded.
    fn raw(folder: &str, code: &str) -> Option<&'static str> {
        match folder {
            "data" => COUNTRIES.get(code).map(String::as_str),
            #[cfg(feature = "flags")]
            "flags" => FLAGS.get(code).map(String::as_str),
            #[cfg(feature = "geodata")]
            "geodata" => GEODATA.get(code).map(String::as_str),
            _ => None,
        }
    }

    #[derive(serde::Deserialize)]
    struct Resource {
        sha256: String,
        #[serde(rename = "bytes")]
        _bytes: u64,
    }

    /// `resources.json` hashes every file of the pinned release as PHP read it. Every file is
    /// embedded, and the ones the port returns undecoded are byte for byte the same.
    #[test]
    fn every_upstream_file_is_embedded_and_undecoded_files_are_byte_for_byte() {
        use sha2::{Digest, Sha256};
        use std::collections::BTreeMap;

        let files: BTreeMap<String, Resource> = fixture("resources.json")["files"]
            .as_object()
            .expect("files")
            .iter()
            .map(|(path, value)| {
                (
                    path.clone(),
                    serde_json::from_value(value.clone()).expect("resource"),
                )
            })
            .collect();

        for folder in ["data", "translations", "divisions", "flags", "geodata"] {
            if !enabled(folder) {
                continue;
            }
            let prefix = format!("{folder}/");
            let upstream: Vec<&String> = files.keys().filter(|path| path.starts_with(&prefix)).collect();
            assert_eq!(embedded(folder), upstream.len(), "embedded files in {folder}/");

            for path in upstream {
                let (folder, name) = path.split_once('/').expect("path");
                let code = name.split('.').next().expect("file name");
                if folder == "data" || folder == "flags" || folder == "geodata" {
                    let text = raw(folder, code).unwrap_or_else(|| panic!("{path} is not embedded"));
                    let digest = format!("{:x}", Sha256::digest(text.as_bytes()));
                    assert_eq!(digest, files[path].sha256, "{path}");
                }
            }
        }
    }
}
