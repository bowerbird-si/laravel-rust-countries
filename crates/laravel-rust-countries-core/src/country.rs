//! Hydrated country record and attribute accessors.
//!
//! Mirrors `Rinvex\Country\Country`.

#[cfg(feature = "translations")]
use std::collections::BTreeMap;

use indexmap::IndexMap;
use serde_json::{Map, Value};

#[cfg(any(
    feature = "translations",
    feature = "divisions",
    feature = "flags",
    feature = "geodata",
    feature = "timezones",
    feature = "locales"
))]
use crate::data;
use crate::error::CountryError;

/// A hydrated country backed by its lossless attribute map.
///
/// Mirrors `Rinvex\Country\Country`.
#[derive(Debug, Clone, PartialEq)]
pub struct Country {
    attributes: IndexMap<String, Value>,
}

impl Country {
    /// Construct a new [`Country`] from an attribute map, validating the six mandatory attributes.
    ///
    /// Mirrors `Country::__construct($attributes)`.
    ///
    /// # Errors
    /// Returns [`CountryError::MissingMandatoryAttributes`] if any of `name`, `official_name`,
    /// `native_name`, `native_official_name`, `iso_3166_1_alpha2`, or `iso_3166_1_alpha3` is empty.
    pub fn new(attributes: IndexMap<String, Value>) -> Result<Self, CountryError> {
        let country = Self { attributes };
        if is_empty_opt_str(country.name())
            || is_empty_opt_str(country.official_name())
            || is_empty_opt_str(country.native_name(None))
            || is_empty_opt_str(country.native_official_name(None))
            || is_empty_opt_str(country.iso_alpha2())
            || is_empty_opt_str(country.iso_alpha3())
        {
            return Err(CountryError::MissingMandatoryAttributes);
        }
        Ok(country)
    }

    /// Replace the underlying attribute map without re-running constructor validation.
    ///
    /// Mirrors `Country::setAttributes($attributes)`.
    pub fn set_attributes(&mut self, attributes: IndexMap<String, Value>) -> &mut Self {
        self.attributes = attributes;
        self
    }

    /// Return a reference to the underlying attribute map.
    ///
    /// Mirrors `Country::getAttributes()`.
    #[must_use]
    pub fn attributes(&self) -> &IndexMap<String, Value> {
        &self.attributes
    }

    /// Set a single literal top-level attribute key.
    ///
    /// Mirrors `Country::set($key, $value)`.
    pub fn set(&mut self, key: impl Into<String>, value: impl Into<Value>) -> &mut Self {
        self.attributes.insert(key.into(), value.into());
        self
    }

    /// Retrieve an attribute using dot notation, or `default` if absent (or if a literal top-level
    /// key holds `null`).
    ///
    /// Passing `None` returns all attributes as a JSON object, matching `Country::get(null)`.
    /// Mirrors `Country::get($key, $default = null)`.
    #[must_use]
    pub fn get_or(&self, key: Option<&str>, default: Value) -> Value {
        let Some(key) = key else {
            let mut map = Map::with_capacity(self.attributes.len());
            for (k, v) in &self.attributes {
                map.insert(k.clone(), v.clone());
            }
            return Value::Object(map);
        };

        if let Some(val) = self.attributes.get(key) {
            return if val.is_null() { default } else { val.clone() };
        }

        let mut segments = key.split('.');
        let Some(first) = segments.next() else {
            return default;
        };
        let Some(mut current) = self.attributes.get(first) else {
            return default;
        };
        for seg in segments {
            match current {
                Value::Object(map) => {
                    if let Some(next) = map.get(seg) {
                        current = next;
                    } else {
                        return default;
                    }
                }
                Value::Array(arr) => {
                    if let Ok(idx) = seg.parse::<usize>()
                        && let Some(next) = arr.get(idx)
                    {
                        current = next;
                    } else {
                        return default;
                    }
                }
                _ => return default,
            }
        }
        current.clone()
    }

    /// Retrieve an attribute using dot notation, defaulting to `Value::Null`.
    ///
    /// Mirrors `Country::get($key)`.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&Value> {
        if let Some(val) = self.attributes.get(key) {
            return if val.is_null() { None } else { Some(val) };
        }
        let mut segments = key.split('.');
        let first = segments.next()?;
        let mut current = self.attributes.get(first)?;
        for seg in segments {
            match current {
                Value::Object(map) => current = map.get(seg)?,
                Value::Array(arr) => {
                    let idx = seg.parse::<usize>().ok()?;
                    current = arr.get(idx)?;
                }
                _ => return None,
            }
        }
        Some(current)
    }

    fn get_str(&self, key: &str) -> Option<&str> {
        self.get(key).and_then(Value::as_str)
    }

    fn get_non_empty_str(&self, key: &str) -> Option<&str> {
        self.get_str(key).filter(|s| !s.is_empty())
    }

    fn get_i64(&self, key: &str) -> Option<i64> {
        self.get(key).and_then(Value::as_i64)
    }

    fn get_bool(&self, key: &str) -> Option<bool> {
        self.get(key).and_then(Value::as_bool)
    }

    /// Common name (`Country::getName()`).
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        self.get_non_empty_str("name.common")
            .or_else(|| self.get_str("name"))
    }

    /// Official name (`Country::getOfficialName()`).
    #[must_use]
    pub fn official_name(&self) -> Option<&str> {
        self.get_non_empty_str("name.official")
            .or_else(|| self.get_str("official_name"))
    }

    /// Native common name for `language_code` (case-insensitive) or first native name (`Country::getNativeName()`).
    #[must_use]
    pub fn native_name(&self, language_code: Option<&str>) -> Option<&str> {
        if let Some(lang) = language_code {
            let key = format!("name.native.{}.common", lang.to_lowercase());
            if let Some(s) = self.get_str(&key) {
                return Some(s);
            }
        }
        if let Some(Value::Object(natives)) = self.get("name.native")
            && let Some((_, first)) = natives.iter().next()
            && let Some(s) = first.get("common").and_then(Value::as_str)
        {
            return Some(s);
        }
        self.get_str("native_name")
    }

    /// Native official name for `language_code` (case-insensitive) or first native official name (`Country::getNativeOfficialName()`).
    #[must_use]
    pub fn native_official_name(&self, language_code: Option<&str>) -> Option<&str> {
        if let Some(lang) = language_code {
            let key = format!("name.native.{}.official", lang.to_lowercase());
            if let Some(s) = self.get_str(&key) {
                return Some(s);
            }
        }
        if let Some(Value::Object(natives)) = self.get("name.native")
            && let Some((_, first)) = natives.iter().next()
            && let Some(s) = first.get("official").and_then(Value::as_str)
        {
            return Some(s);
        }
        self.get_str("native_official_name")
    }

    /// All native names map (`Country::getNativeNames()`).
    #[must_use]
    pub fn native_names(&self) -> Option<&Map<String, Value>> {
        self.get("name.native").and_then(Value::as_object)
    }

    /// Demonym (`Country::getDemonym()`).
    #[must_use]
    pub fn demonym(&self) -> Option<&str> {
        self.get_str("demonym")
    }

    /// Capital city (`Country::getCapital()`).
    #[must_use]
    pub fn capital(&self) -> Option<&str> {
        self.get_str("capital")
    }

    /// ISO 3166-1 alpha-2 code (`Country::getIsoAlpha2()`).
    #[must_use]
    pub fn iso_alpha2(&self) -> Option<&str> {
        self.get_str("iso_3166_1_alpha2")
    }

    /// ISO 3166-1 alpha-3 code (`Country::getIsoAlpha3()`).
    #[must_use]
    pub fn iso_alpha3(&self) -> Option<&str> {
        self.get_str("iso_3166_1_alpha3")
    }

    /// ISO 3166-1 numeric code (`Country::getIsoNumeric()`).
    #[must_use]
    pub fn iso_numeric(&self) -> Option<&str> {
        self.get_str("iso_3166_1_numeric")
    }

    /// Currency detail object for `currency_code` (case-insensitive) or first currency (`Country::getCurrency()`).
    #[must_use]
    pub fn currency(&self, currency_code: Option<&str>) -> Option<&Value> {
        if let Some(code) = currency_code {
            let key = format!("currency.{}", code.to_uppercase());
            if let Some(v) = self.get(&key)
                && !v.is_null()
            {
                return Some(v);
            }
        }
        match self.get("currency") {
            Some(Value::Object(map)) => map.values().next(),
            _ => None,
        }
    }

    /// All currencies map (`Country::getCurrencies()`).
    #[must_use]
    pub fn currencies(&self) -> Option<&Value> {
        self.get("currency").filter(|v| !v.is_null())
    }

    /// First top-level domain (`Country::getTld()`).
    #[must_use]
    pub fn tld(&self) -> Option<&str> {
        self.get("tld")
            .and_then(Value::as_array)
            .and_then(|arr| arr.first())
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
    }

    /// All top-level domains (`Country::getTlds()`).
    #[must_use]
    pub fn tlds(&self) -> Option<Vec<&str>> {
        self.get("tld")
            .and_then(Value::as_array)
            .map(|arr| arr.iter().filter_map(Value::as_str).collect())
    }

    /// Alternative spellings (`Country::getAltSpellings()`).
    #[must_use]
    pub fn alt_spellings(&self) -> Option<Vec<&str>> {
        self.get("alt_spellings")
            .and_then(Value::as_array)
            .map(|arr| arr.iter().filter_map(Value::as_str).collect())
    }

    /// Language name for `language_code` (case-insensitive) or first language (`Country::getLanguage()`).
    #[must_use]
    pub fn language(&self, language_code: Option<&str>) -> Option<&str> {
        if let Some(lang) = language_code {
            let key = format!("languages.{}", lang.to_lowercase());
            if let Some(s) = self.get_non_empty_str(&key) {
                return Some(s);
            }
        }
        self.get("languages")
            .and_then(Value::as_object)
            .and_then(|map| map.values().next())
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
    }

    /// All languages map (`Country::getLanguages()`).
    #[must_use]
    pub fn languages(&self) -> Option<&Value> {
        self.get("languages").filter(|v| !v.is_null())
    }

    /// All translations merged in PHP precedence order (`translations` < `native` < `eng`), sorted by key.
    ///
    /// Mirrors `Country::getTranslations()`.
    #[cfg(feature = "translations")]
    #[must_use]
    pub fn translations(&self) -> BTreeMap<String, Value> {
        let mut merged = BTreeMap::new();
        if let Some(code) = self.iso_alpha2()
            && let Some(Value::Object(file_map)) = data::translations(&code.to_lowercase())
        {
            for (k, v) in file_map {
                merged.insert(k.clone(), v.clone());
            }
        }
        if let Some(natives) = self.native_names() {
            for (k, v) in natives {
                merged.insert(k.clone(), v.clone());
            }
        }
        let mut eng = Map::new();
        eng.insert(
            "common".to_owned(),
            self.name().map_or(Value::Null, |s| Value::String(s.to_owned())),
        );
        eng.insert(
            "official".to_owned(),
            self.official_name()
                .map_or(Value::Null, |s| Value::String(s.to_owned())),
        );
        merged.insert("eng".to_owned(), Value::Object(eng));
        merged
    }

    /// Translation for `language_code` (case-sensitive, falling back to first sorted entry).
    ///
    /// Mirrors `Country::getTranslation($languageCode = null)`.
    #[cfg(feature = "translations")]
    #[must_use]
    pub fn translation(&self, language_code: Option<&str>) -> Option<Value> {
        let all = self.translations();
        if let Some(code) = language_code
            && let Some(v) = all.get(code)
        {
            return Some(v.clone());
        }
        all.into_values().next()
    }

    /// Raw `geo` object (`Country::getGeodata()`).
    #[must_use]
    pub fn geodata(&self) -> Option<&Map<String, Value>> {
        self.get("geo").and_then(Value::as_object)
    }

    /// Continent name (`Country::getContinent()`).
    #[must_use]
    pub fn continent(&self) -> Option<&str> {
        self.get("geo.continent")
            .and_then(Value::as_object)
            .and_then(|map| map.values().next())
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
    }

    /// Whether the country uses postal codes (`Country::usesPostalCode()`).
    #[must_use]
    pub fn uses_postal_code(&self) -> Option<bool> {
        self.get_bool("geo.postal_code")
    }

    /// Latitude string (`Country::getLatitude()`).
    #[must_use]
    pub fn latitude(&self) -> Option<&str> {
        self.get_str("geo.latitude")
    }

    /// Longitude string (`Country::getLongitude()`).
    #[must_use]
    pub fn longitude(&self) -> Option<&str> {
        self.get_str("geo.longitude")
    }

    /// Decimal latitude string (`Country::getLatitudeDesc()`).
    #[must_use]
    pub fn latitude_desc(&self) -> Option<&str> {
        self.get_str("geo.latitude_desc")
    }

    /// Decimal longitude string (`Country::getLongitudeDesc()`).
    #[must_use]
    pub fn longitude_desc(&self) -> Option<&str> {
        self.get_str("geo.longitude_desc")
    }

    /// Maximum latitude (`Country::getMaxLatitude()`).
    #[must_use]
    pub fn max_latitude(&self) -> Option<&str> {
        self.get_str("geo.max_latitude")
    }

    /// Maximum longitude (`Country::getMaxLongitude()`).
    #[must_use]
    pub fn max_longitude(&self) -> Option<&str> {
        self.get_str("geo.max_longitude")
    }

    /// Minimum latitude (`Country::getMinLatitude()`).
    #[must_use]
    pub fn min_latitude(&self) -> Option<&str> {
        self.get_str("geo.min_latitude")
    }

    /// Minimum longitude (`Country::getMinLongitude()`).
    #[must_use]
    pub fn min_longitude(&self) -> Option<&str> {
        self.get_str("geo.min_longitude")
    }

    /// Area in square kilometres (`Country::getArea()`).
    ///
    /// Returns `f64` so countries with fractional areas (`MC`, `UM`, `VA`) succeed without
    /// PHP's `TypeError`.
    #[must_use]
    pub fn area(&self) -> Option<f64> {
        self.get("geo.area").and_then(Value::as_f64)
    }

    /// Region (`Country::getRegion()`).
    #[must_use]
    pub fn region(&self) -> Option<&str> {
        self.get_str("geo.region")
    }

    /// Subregion (`Country::getSubregion()`).
    #[must_use]
    pub fn subregion(&self) -> Option<&str> {
        self.get_str("geo.subregion")
    }

    /// World region (`Country::getWorldRegion()`).
    #[must_use]
    pub fn world_region(&self) -> Option<&str> {
        self.get_str("geo.world_region")
    }

    /// Region code (`Country::getRegionCode()`).
    #[must_use]
    pub fn region_code(&self) -> Option<&str> {
        self.get_str("geo.region_code")
    }

    /// Subregion code (`Country::getSubregionCode()`).
    #[must_use]
    pub fn subregion_code(&self) -> Option<&str> {
        self.get_str("geo.subregion_code")
    }

    /// Whether the country is landlocked (`Country::isLandlocked()`).
    #[must_use]
    pub fn is_landlocked(&self) -> Option<bool> {
        self.get_bool("geo.landlocked")
    }

    /// Bordering country ISO alpha-3 codes (`Country::getBorders()`).
    #[must_use]
    pub fn borders(&self) -> Option<Vec<&str>> {
        self.get("geo.borders")
            .and_then(Value::as_array)
            .map(|arr| arr.iter().filter_map(Value::as_str).collect())
    }

    /// Independence status string (`Country::isIndependent()`).
    #[must_use]
    pub fn is_independent(&self) -> Option<&str> {
        self.get_str("geo.independent")
    }

    /// Primary calling code (`Country::getCallingCode()`).
    #[must_use]
    pub fn calling_code(&self) -> Option<&str> {
        self.get("dialling.calling_code")
            .and_then(Value::as_array)
            .and_then(|arr| arr.first())
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .or_else(|| {
                self.get("calling_code").and_then(|v| match v {
                    Value::String(s) if !s.is_empty() => Some(s.as_str()),
                    Value::Array(arr) => arr.first().and_then(Value::as_str).filter(|s| !s.is_empty()),
                    _ => None,
                })
            })
    }

    /// All calling codes (`Country::getCallingCodes()`).
    #[must_use]
    pub fn calling_codes(&self) -> Option<Vec<&str>> {
        self.get("dialling.calling_code")
            .and_then(Value::as_array)
            .map(|arr| arr.iter().filter_map(Value::as_str).collect())
    }

    /// National dialling prefix (`Country::getNationalPrefix()`).
    #[must_use]
    pub fn national_prefix(&self) -> Option<&str> {
        self.get_str("dialling.national_prefix")
    }

    /// Primary national number length (`Country::getNationalNumberLength()`).
    #[must_use]
    pub fn national_number_length(&self) -> Option<i64> {
        self.get("dialling.national_number_lengths")
            .and_then(Value::as_array)
            .and_then(|arr| arr.first())
            .and_then(Value::as_i64)
            .filter(|&n| n != 0)
    }

    /// All national number lengths (`Country::getNationalNumberLengths()`).
    #[must_use]
    pub fn national_number_lengths(&self) -> Option<Vec<i64>> {
        self.get("dialling.national_number_lengths")
            .and_then(Value::as_array)
            .map(|arr| arr.iter().filter_map(Value::as_i64).collect())
    }

    /// Primary national destination code length (`Country::getNationalDestinationCodeLength()`).
    #[must_use]
    pub fn national_destination_code_length(&self) -> Option<i64> {
        self.get("dialling.national_destination_code_lengths")
            .and_then(Value::as_array)
            .and_then(|arr| arr.first())
            .and_then(Value::as_i64)
            .filter(|&n| n != 0)
    }

    /// All national destination code lengths (`Country::getnationaldestinationcodelengths()`).
    #[must_use]
    pub fn national_destination_code_lengths(&self) -> Option<Vec<i64>> {
        self.get("dialling.national_destination_code_lengths")
            .and_then(Value::as_array)
            .map(|arr| arr.iter().filter_map(Value::as_i64).collect())
    }

    /// International dialling prefix (`Country::getInternationalPrefix()`).
    #[must_use]
    pub fn international_prefix(&self) -> Option<&str> {
        self.get_str("dialling.international_prefix")
    }

    /// Raw `extra` object (`Country::getExtra()`).
    #[must_use]
    pub fn extra(&self) -> Option<&Map<String, Value>> {
        self.get("extra").and_then(Value::as_object)
    }

    /// GeoNames ID (`Country::getGeonameid()`).
    #[must_use]
    pub fn geonameid(&self) -> Option<i64> {
        self.get_i64("extra.geonameid")
    }

    /// EDGAR code (`Country::getEdgar()`).
    #[must_use]
    pub fn edgar(&self) -> Option<&str> {
        self.get_str("extra.edgar")
    }

    /// ITU code (`Country::getItu()`).
    #[must_use]
    pub fn itu(&self) -> Option<&str> {
        self.get_str("extra.itu")
    }

    /// MARC code (`Country::getMarc()`).
    #[must_use]
    pub fn marc(&self) -> Option<&str> {
        self.get_str("extra.marc")
    }

    /// WMO code (`Country::getWmo()`).
    #[must_use]
    pub fn wmo(&self) -> Option<&str> {
        self.get_str("extra.wmo")
    }

    /// DS code (`Country::getDs()`).
    #[must_use]
    pub fn ds(&self) -> Option<&str> {
        self.get_str("extra.ds")
    }

    /// FIFA code (`Country::getFifa()`).
    #[must_use]
    pub fn fifa(&self) -> Option<&str> {
        self.get_str("extra.fifa")
    }

    /// FIPS code (`Country::getFips()`).
    #[must_use]
    pub fn fips(&self) -> Option<&str> {
        self.get_str("extra.fips")
    }

    /// GAUL code (`Country::getGaul()`).
    #[must_use]
    pub fn gaul(&self) -> Option<i64> {
        self.get_i64("extra.gaul")
    }

    /// IOC code (`Country::getIoc()`).
    #[must_use]
    pub fn ioc(&self) -> Option<&str> {
        self.get_str("extra.ioc")
    }

    /// COWC code (`Country::getCowc()`).
    #[must_use]
    pub fn cowc(&self) -> Option<&str> {
        self.get_str("extra.cowc")
    }

    /// COWN code (`Country::getCown()`).
    #[must_use]
    pub fn cown(&self) -> Option<i64> {
        self.get_i64("extra.cown")
    }

    /// FAO code (`Country::getFao()`).
    #[must_use]
    pub fn fao(&self) -> Option<i64> {
        self.get_i64("extra.fao")
    }

    /// IMF code (`Country::getImf()`).
    #[must_use]
    pub fn imf(&self) -> Option<i64> {
        self.get_i64("extra.imf")
    }

    /// AR5 code (`Country::getAr5()`).
    #[must_use]
    pub fn ar5(&self) -> Option<&str> {
        self.get_str("extra.ar5")
    }

    /// Postal address format template (`Country::getAddressFormat()`).
    #[must_use]
    pub fn address_format(&self) -> Option<&str> {
        self.get_str("extra.address_format")
    }

    /// Whether the country is an EU member (`Country::isEuMember()`).
    #[must_use]
    pub fn is_eu_member(&self) -> Option<bool> {
        self.get_bool("extra.eu_member")
    }

    /// Data protection regime (`Country::getDataProtection()`).
    #[must_use]
    pub fn data_protection(&self) -> Option<&str> {
        self.get_str("extra.data_protection")
    }

    /// VAT rates object (`Country::getVatRates()`).
    #[must_use]
    pub fn vat_rates(&self) -> Option<&Map<String, Value>> {
        self.get("extra.vat_rates").and_then(Value::as_object)
    }

    /// Flag emoji (`Country::getEmoji()`).
    #[must_use]
    pub fn emoji(&self) -> Option<&str> {
        self.get_non_empty_str("extra.emoji")
            .or_else(|| self.get_str("emoji"))
    }

    /// Raw GeoJSON string (`Country::getGeoJson()`).
    #[cfg(feature = "geodata")]
    #[must_use]
    pub fn geojson(&self) -> Option<&'static str> {
        let code = self.iso_alpha2()?;
        data::geojson(&code.to_lowercase())
    }

    /// Raw SVG flag string (`Country::getFlag()`).
    #[cfg(feature = "flags")]
    #[must_use]
    pub fn flag(&self) -> Option<&'static str> {
        let code = self.iso_alpha2()?;
        data::flag(&code.to_lowercase())
    }

    /// Administrative divisions (`Country::getDivisions()`).
    #[cfg(feature = "divisions")]
    #[must_use]
    pub fn divisions(&self) -> Option<&'static Value> {
        let code = self.iso_alpha2()?;
        data::divisions(&code.to_lowercase())
    }

    /// Single administrative division by case-sensitive key or index (`Country::getDivision($division)`).
    #[cfg(feature = "divisions")]
    #[must_use]
    pub fn division(&self, division: &str) -> Option<&'static Value> {
        let divs = self.divisions()?;
        match divs {
            Value::Object(map) => map.get(division),
            Value::Array(arr) => division.parse::<usize>().ok().and_then(|i| arr.get(i)),
            _ => None,
        }
    }

    /// IANA timezone identifiers for this country (`Country::getTimezones()`).
    #[cfg(feature = "timezones")]
    #[must_use]
    pub fn timezones(&self) -> Option<&'static [String]> {
        let code = self.iso_alpha2()?;
        if code.is_empty() {
            return None;
        }
        Some(data::timezones(&code.to_lowercase()).unwrap_or(&[]))
    }

    /// ICU locale identifiers for this country (`Country::getLocales()`).
    #[cfg(feature = "locales")]
    #[must_use]
    pub fn locales(&self) -> Option<&'static [String]> {
        let code = self.iso_alpha2()?;
        if code.is_empty() {
            return None;
        }
        Some(data::locales(&code.to_lowercase()).unwrap_or(&[]))
    }
}

fn is_empty_opt_str(s: Option<&str>) -> bool {
    match s {
        None => true,
        Some(v) => v.is_empty() || v == "0",
    }
}
