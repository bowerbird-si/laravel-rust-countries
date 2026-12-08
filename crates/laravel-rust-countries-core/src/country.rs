//! A hydrated country and its accessors.
//!
//! Mirrors `Rinvex\Country\Country`. A country keeps every attribute untyped and in order, as
//! PHP does, and the accessors read from it without copying.
//!
//! Where PHP declares a return type and the upstream data holds another type, PHP throws a
//! `TypeError`; the accessor here returns `None` instead. After PHP's `json_decode`, an empty
//! list and an empty map are the same value, so each reads as the other too.

use indexmap::IndexMap;
use serde_json::{Map, Value};

#[cfg(feature = "translations")]
use std::cmp::Ordering;
use std::sync::LazyLock;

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
use crate::lookup::{Fold, folded_in};
#[cfg(feature = "translations")]
use crate::where_eval::PhpKey;
use crate::where_eval::{array_key, lookup};

static EMPTY_MAP: LazyLock<Map<String, Value>> = LazyLock::new(Map::new);

/// A country with all of its attributes, hydrated from one of the lists or from its own record.
///
/// Mirrors `Rinvex\Country\Country`.
#[derive(Debug, Clone, PartialEq)]
pub struct Country {
    attributes: IndexMap<String, Value>,
}

impl Country {
    /// Hydrate a country from its attributes.
    ///
    /// Mirrors `Country::__construct($attributes)`: the six mandatory attributes must not be
    /// empty, whichever of the two shapes the attributes have.
    ///
    /// # Errors
    /// Returns [`CountryError::MissingMandatoryAttributes`] when a mandatory attribute is empty.
    pub fn new(attributes: IndexMap<String, Value>) -> Result<Self, CountryError> {
        let country = Self { attributes };
        if [
            country.name(),
            country.official_name(),
            country.native_name(None),
            country.native_official_name(None),
            country.iso_alpha2(),
            country.iso_alpha3(),
        ]
        .into_iter()
        .any(is_falsy)
        {
            return Err(CountryError::MissingMandatoryAttributes);
        }
        Ok(country)
    }

    /// Replace every attribute, without the check [`Country::new`] runs.
    ///
    /// Mirrors `Country::setAttributes($attributes)`.
    pub fn set_attributes(&mut self, attributes: IndexMap<String, Value>) -> &mut Self {
        self.attributes = attributes;
        self
    }

    /// Every attribute, in the order the record holds them. Mirrors `Country::getAttributes()`
    /// and `Country::get(null)`.
    #[must_use]
    pub fn attributes(&self) -> &IndexMap<String, Value> {
        &self.attributes
    }

    /// Set one attribute under a literal key, which may contain dots.
    ///
    /// Mirrors `Country::set($key, $value)`.
    pub fn set(&mut self, key: impl Into<String>, value: impl Into<Value>) -> &mut Self {
        self.attributes.insert(key.into(), value.into());
        self
    }

    /// Read an attribute by a literal or a dotted key, or `default` when there is none.
    ///
    /// Mirrors `Country::get($key, $default)`. A literal top-level key that holds `null` gives the
    /// default; a `null` at the end of a dotted path is returned.
    pub fn get_or<'a>(&'a self, key: &str, default: &'a Value) -> &'a Value {
        if let Some(value) = self.attributes.get(key) {
            return if value.is_null() { default } else { value };
        }
        self.walk(key).unwrap_or(default)
    }

    /// Read an attribute by a literal or a dotted key, or `None` when it is absent or `null`.
    ///
    /// Mirrors `Country::get($key)`.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&Value> {
        const NULL: Value = Value::Null;
        match self.get_or(key, &NULL) {
            value if std::ptr::eq(value, &NULL) => None,
            // A null stored at the end of a dotted path reads as absent, as it does in PHP.
            value if value.is_null() => None,
            value => Some(value),
        }
    }

    /// The attribute at a dotted path. The first segment names a top-level attribute; a later
    /// segment may be a list index, as PHP's `array_key_exists` finds it.
    fn walk(&self, key: &str) -> Option<&Value> {
        self.walk_only(key.split('.'))
    }

    fn walk_only<'s, 'k>(&'s self, segments: impl Iterator<Item = &'k str>) -> Option<&'s Value> {
        let mut segments = segments;
        let mut current = self.attributes.get(segments.next()?)?;
        for segment in segments {
            current = lookup(current, array_key(segment))?;
        }
        Some(current)
    }

    /// `get("{$head}.{$code}.{$tail}")` as `getNativeName()`, `getLanguage()` and `getCurrency()`
    /// build it. PHP interpolates the code into a dotted path, so a code with dots in it is
    /// walked too. As in `Country::get()`, a literal top-level key with the whole path wins
    /// over the walk.
    fn get_folded(&self, head: &str, code: &str, fold: Fold, tail: &[&str]) -> Option<&Value> {
        if self.has_dotted_literal_key()
            && let Some(literal) = self.attributes.get(&folded_path(head, code, fold, tail))
        {
            return Some(literal);
        }
        self.walk_only(head.split('.'))
            .and_then(|map| walk_folded(map, code, fold))
            .and_then(|entry| {
                tail.iter()
                    .try_fold(entry, |value, segment| lookup(value, array_key(segment)))
            })
    }

    /// Whether an attribute key contains a dot, as one set with `set("a.b", ..)` does. Only then
    /// can a literal key win over a dotted path.
    fn has_dotted_literal_key(&self) -> bool {
        self.attributes.keys().any(|key| key.contains('.'))
    }

    /// The value at a key when it is a string.
    fn string_at(&self, key: &str) -> Option<&str> {
        self.get(key).and_then(Value::as_str)
    }

    /// `get($key) ?: get($fallback)`: the first string PHP's `?:` keeps, else the second.
    fn string_or(&self, key: &str, fallback: &str) -> Option<&str> {
        match self.get(key) {
            Some(Value::String(s)) if !is_falsy(Some(s)) => Some(s),
            Some(value) if is_falsy_value(value) => self.string_at(fallback),
            None => self.string_at(fallback),
            // A truthy value of another type makes PHP's typed getter throw.
            Some(_) => None,
        }
    }

    /// `get($key, [])`: the array PHP's `current()` reads, or `None` when PHP throws instead
    /// because the attribute is `null` or a scalar. A missing attribute is an empty list, on
    /// which `current()` gives `false`.
    fn current_source(&self, key: &str) -> Option<&Value> {
        const MISSING: Value = Value::Null;
        match self.get_or(key, &MISSING) {
            value if std::ptr::eq(value, &MISSING) => Some(&EMPTY_ARRAY),
            list @ (Value::Array(_) | Value::Object(_)) => Some(list),
            _ => None,
        }
    }

    /// `current(get($key, [])) ?: null`: the first string of a list, when PHP's `?:` keeps it.
    fn first_string_at(&self, key: &str) -> Option<&str> {
        self.current_source(key)
            .and_then(first_entry)
            .and_then(Value::as_str)
            .filter(|s| !is_falsy(Some(s)))
    }

    /// `current(get($key, [])) ?: null` for an integer.
    fn first_int_at(&self, key: &str) -> Option<i64> {
        self.current_source(key)
            .and_then(first_entry)
            .and_then(Value::as_i64)
            .filter(|&int| int != 0)
    }

    /// The value at a key when it is an integer.
    fn int_at(&self, key: &str) -> Option<i64> {
        self.get(key).and_then(Value::as_i64)
    }

    /// The value at a key when it is a list. An empty map reads as an empty list, as in PHP.
    fn list_at(&self, key: &str) -> Option<&[Value]> {
        match self.get(key)? {
            Value::Array(items) => Some(items),
            Value::Object(map) if map.is_empty() => Some(&[]),
            _ => None,
        }
    }

    /// The value at a key when it is a map. An empty list reads as an empty map, as in PHP.
    fn map_at(&self, key: &str) -> Option<&Map<String, Value>> {
        match self.get(key)? {
            Value::Object(map) => Some(map),
            Value::Array(items) if items.is_empty() => Some(&EMPTY_MAP),
            _ => None,
        }
    }

    /// The common name. Mirrors `Country::getName()`.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        self.string_or("name.common", "name")
    }

    /// The official name. Mirrors `Country::getOfficialName()`.
    #[must_use]
    pub fn official_name(&self) -> Option<&str> {
        self.string_or("name.official", "official_name")
    }

    /// The common name in `language_code` (in any case), or the first native name. Without an
    /// argument, the first native name. Mirrors `Country::getNativeName($languageCode)`.
    #[must_use]
    pub fn native_name(&self, language_code: Option<&str>) -> Option<&str> {
        match self.native_name_step(language_code, "common") {
            Step::Found(name) => Some(name),
            // A value of another type makes PHP's typed getter throw: no fallback.
            Step::Failed => None,
            Step::Fallback => self.native_field_or_flat("common", "native_name"),
        }
    }

    /// The official name in `language_code` (in any case), or the first native official name.
    /// Without an argument, the first native official name.
    ///
    /// Mirrors `Country::getNativeOfficialName($languageCode)`.
    #[must_use]
    pub fn native_official_name(&self, language_code: Option<&str>) -> Option<&str> {
        match self.native_name_step(language_code, "official") {
            Step::Found(name) => Some(name),
            Step::Failed => None,
            Step::Fallback => self.native_field_or_flat("official", "native_official_name"),
        }
    }

    /// `get("name.native.{$languageCode}.{$field}")`: the field of the named native name, which
    /// the `??` of the getter leaves when it is `null`.
    fn native_name_step(&self, language_code: Option<&str>, field: &str) -> Step<&str> {
        let code = code_or_empty(language_code);
        match self.get_folded("name.native", code, Fold::Lower, &[field]) {
            Some(Value::String(name)) => Step::Found(name),
            None | Some(Value::Null) => Step::Fallback,
            Some(_) => Step::Failed,
        }
    }

    /// `current(get('name.native', []))[$field] ?? get($flat)`.
    fn native_field_or_flat(&self, field: &str, flat: &str) -> Option<&str> {
        // `current()` throws a TypeError on anything but an array: PHP never reaches the flat
        // attribute.
        let natives = self.current_source("name.native")?;
        // Under `??`, `[$field]` gives `null` for everything it can't read: no entry, a scalar,
        // or an array without the key.
        let field_value = first_entry(natives).and_then(|first| lookup(first, array_key(field)));
        match field_value {
            Some(Value::String(s)) => Some(s),
            Some(value) if !value.is_null() => None,
            _ => self.string_at(flat),
        }
    }

    /// Every native name by language code. Mirrors `Country::getNativeNames()`.
    #[must_use]
    pub fn native_names(&self) -> Option<&Map<String, Value>> {
        self.map_at("name.native")
    }

    /// The demonym. Mirrors `Country::getDemonym()`.
    #[must_use]
    pub fn demonym(&self) -> Option<&str> {
        self.string_at("demonym")
    }

    /// The capital. Mirrors `Country::getCapital()`.
    #[must_use]
    pub fn capital(&self) -> Option<&str> {
        self.string_at("capital")
    }

    /// The ISO 3166-1 alpha-2 code, in upper case. Mirrors `Country::getIsoAlpha2()`.
    #[must_use]
    pub fn iso_alpha2(&self) -> Option<&str> {
        self.string_at("iso_3166_1_alpha2")
    }

    /// The ISO 3166-1 alpha-3 code. Mirrors `Country::getIsoAlpha3()`.
    #[must_use]
    pub fn iso_alpha3(&self) -> Option<&str> {
        self.string_at("iso_3166_1_alpha3")
    }

    /// The ISO 3166-1 numeric code, three digits with leading zeros. Mirrors `Country::getIsoNumeric()`.
    #[must_use]
    pub fn iso_numeric(&self) -> Option<&str> {
        self.string_at("iso_3166_1_numeric")
    }

    /// The currency named by `currency_code` (in any case), or the country's first currency.
    /// Without an argument, the first currency. Mirrors `Country::getCurrency($currency)`.
    #[must_use]
    pub fn currency(&self, currency_code: Option<&str>) -> Option<&Map<String, Value>> {
        // `get("currency.{$currency}") ?: ...`, with the code in upper case.
        let code = code_or_empty(currency_code);
        if let Some(found) = self.get_folded("currency", code, Fold::Upper, &[])
            && !is_falsy_value(found)
        {
            // A truthy value that isn't a map makes PHP's `?array` getter throw.
            return found.as_object();
        }
        self.current_source("currency")
            .and_then(first_entry)
            .filter(|first| !is_falsy_value(first))
            .and_then(Value::as_object)
    }

    /// Every currency by ISO 4217 code. Mirrors `Country::getCurrencies()`.
    /// Returns `None` for a non-empty list and an empty map for an empty list.
    #[must_use]
    pub fn currencies(&self) -> Option<&Map<String, Value>> {
        self.map_at("currency")
    }

    /// The first top-level domain. Mirrors `Country::getTld()`.
    #[must_use]
    pub fn tld(&self) -> Option<&str> {
        self.first_string_at("tld")
    }

    /// Every top-level domain. Mirrors `Country::getTlds()`.
    #[must_use]
    pub fn tlds(&self) -> Option<&[Value]> {
        self.list_at("tld")
    }

    /// The alternative spellings of the name. Mirrors `Country::getAltSpellings()`.
    #[must_use]
    pub fn alt_spellings(&self) -> Option<&[Value]> {
        self.list_at("alt_spellings")
    }

    /// The language named by `language_code` (in any case), or the country's first language.
    /// Without an argument, the first language. Mirrors `Country::getLanguage($languageCode)`.
    #[must_use]
    pub fn language(&self, language_code: Option<&str>) -> Option<&str> {
        let code = code_or_empty(language_code);
        match self.get_folded("languages", code, Fold::Lower, &[]) {
            Some(Value::String(s)) if !is_falsy(Some(s)) => Some(s),
            // `?:`: a falsy value goes on to the first language.
            Some(value) if is_falsy_value(value) => self.first_string_at("languages"),
            // A truthy value of another type makes PHP's typed getter throw.
            Some(_) => None,
            None => self.first_string_at("languages"),
        }
    }

    /// Every language name by language code. Mirrors `Country::getLanguages()`.
    /// Returns `None` for a non-empty list and an empty map for an empty list.
    #[must_use]
    pub fn languages(&self) -> Option<&Map<String, Value>> {
        self.map_at("languages")
    }

    /// Every name of the country by language code, in PHP's order after its `ksort()`: an integer
    /// key compares as a number and a string key as PHP compares strings, so a numeric string
    /// ranks by its value among the numbers, and the other keys as text.
    ///
    /// Mirrors `Country::getTranslations()`: the package's translations, overridden by the native
    /// names, overridden by `eng`, which holds the English names. As in PHP's `array_merge()`, a
    /// name with an integer key gets a number of its own, from 0 in order of appearance.
    ///
    /// Native names that are neither a list nor a map are left out; PHP throws a `TypeError`
    /// for them. The order is PHP's for keys whose comparison is consistent: keys that make it
    /// circular (`" 10"`, `"!"`, `10`) or tie one way and differ another (two integers beyond
    /// PHP's range next to their decimal form) can come out in another order.
    #[cfg(feature = "translations")]
    #[must_use]
    pub fn translations(&self) -> IndexMap<String, Value> {
        let mut merged = IndexMap::new();
        let mut next_integer_key = 0;
        // A string key is overridden where it stands. An integer key is numbered from 0, in order
        // of appearance, across the three arrays as PHP's array_merge() does.
        let mut merge = |names: Vec<(String, Value)>| {
            for (code, name) in names {
                if php_integer_key(&code).is_some() {
                    merged.insert(next_integer_key.to_string(), name);
                    next_integer_key += 1;
                } else {
                    merged.insert(code, name);
                }
            }
        };
        if let Some(file) = self.translation_file().and_then(Value::as_object) {
            merge(
                file.iter()
                    .map(|(code, name)| (code.clone(), name.clone()))
                    .collect(),
            );
        }
        // `getNativeNames() ?: []`: a list or a map, each element an entry of PHP's array.
        match self.get("name.native") {
            Some(Value::Object(natives)) => {
                merge(
                    natives
                        .iter()
                        .map(|(code, name)| (code.clone(), name.clone()))
                        .collect(),
                );
            }
            Some(Value::Array(natives)) => {
                merge(
                    natives
                        .iter()
                        .enumerate()
                        .map(|(index, name)| (index.to_string(), name.clone()))
                        .collect(),
                );
            }
            _ => {}
        }
        merge(vec![(
            "eng".to_owned(),
            Value::Object(self.english_names().collect()),
        )]);
        // `ksort($result)` with its default flags: each key is classified once, and a stable
        // merge sort keeps PHP's stable order in n log n comparisons. It also keeps its head
        // where keys compare without a consistent order, where Rust's `sort_by` may panic and
        // PHP's order is its own.
        let mut codes: Vec<String> = merged.keys().cloned().collect();
        let keys: Vec<PhpKey<'_>> = codes.iter().map(|code| PhpKey::of(code)).collect();
        let mut names: Vec<Value> = merged.into_values().collect();
        let mut positions: Vec<usize> = (0..keys.len()).collect();
        let mut buffer = positions.clone();
        let mut width = 1;
        while width < positions.len() {
            let mut start = 0;
            while start < positions.len() {
                let middle = (start + width).min(positions.len());
                let end = (start + 2 * width).min(positions.len());
                let (mut left, mut right, mut out) = (start, middle, start);
                while left < middle && right < end {
                    // The left run goes first on a tie: that is what makes the sort stable.
                    let from_right = keys[positions[right]].compare(keys[positions[left]]) == Ordering::Less;
                    buffer[out] = positions[if from_right { right } else { left }];
                    if from_right {
                        right += 1;
                    } else {
                        left += 1;
                    }
                    out += 1;
                }
                let (rest, rest_end) = if left < middle {
                    (left, middle)
                } else {
                    (right, end)
                };
                buffer[out..end].copy_from_slice(&positions[rest..rest_end]);
                start = end;
            }
            std::mem::swap(&mut positions, &mut buffer);
            width *= 2;
        }
        positions
            .into_iter()
            .map(|position| {
                (
                    std::mem::take(&mut codes[position]),
                    std::mem::take(&mut names[position]),
                )
            })
            .collect()
    }

    /// The name of the country in `language_code`, which is case-sensitive as in PHP. An unknown
    /// code, or none, gives the first language of [`translations`](Self::translations).
    ///
    /// Mirrors `Country::getTranslation($languageCode)`. The map is a copy, as PHP returns an
    /// array by value.
    #[cfg(feature = "translations")]
    #[must_use]
    pub fn translation(&self, language_code: Option<&str>) -> Option<Map<String, Value>> {
        // A scalar there is a TypeError in `getNativeNames()`, which is typed `?array`.
        if self
            .get("name.native")
            .is_some_and(|natives| !natives.is_array() && !natives.is_object())
        {
            return None;
        }
        let merged = self.translations();
        // `?? current()`: a language that is missing or holds null gives the first one.
        let found = language_code
            .and_then(|code| merged.get(code))
            .filter(|name| !name.is_null())
            .or_else(|| merged.values().next());
        // PHP returns a list as it is, and throws a TypeError for a scalar. A map holds neither,
        // so this gives None either way.
        match found {
            Some(Value::Object(map)) => Some(map.clone()),
            _ => None,
        }
    }

    /// The package's translations for this country: `translations/<code>.json`, with the code
    /// matched without regard to case, as PHP lowercases it. Without a code, there is no file.
    #[cfg(feature = "translations")]
    fn translation_file(&self) -> Option<&'static Value> {
        data::translations(self.iso_alpha2()?)
    }

    /// `eng` holds the English names of `getName()` and `getOfficialName()`.
    #[cfg(feature = "translations")]
    fn english_names(&self) -> impl Iterator<Item = (String, Value)> {
        [
            (
                "common",
                self.name().map_or(Value::Null, |s| Value::String(s.to_owned())),
            ),
            (
                "official",
                self.official_name()
                    .map_or(Value::Null, |s| Value::String(s.to_owned())),
            ),
        ]
        .into_iter()
        .map(|(key, value)| (key.to_owned(), value))
    }

    /// The `geo` attributes. Mirrors `Country::getGeodata()`.
    #[must_use]
    pub fn geodata(&self) -> Option<&Map<String, Value>> {
        self.map_at("geo")
    }

    /// The name of the continent. Mirrors `Country::getContinent()`.
    #[must_use]
    pub fn continent(&self) -> Option<&str> {
        self.first_string_at("geo.continent")
    }

    /// Whether the country uses postal codes. Mirrors `Country::usesPostalCode()`.
    #[must_use]
    pub fn uses_postal_code(&self) -> Option<bool> {
        self.get("geo.postal_code").and_then(Value::as_bool)
    }

    /// The latitude, in degrees and minutes such as `27 00 N`. Mirrors `Country::getLatitude()`.
    #[must_use]
    pub fn latitude(&self) -> Option<&str> {
        self.string_at("geo.latitude")
    }

    /// The longitude, in degrees and minutes. Mirrors `Country::getLongitude()`.
    #[must_use]
    pub fn longitude(&self) -> Option<&str> {
        self.string_at("geo.longitude")
    }

    /// The decimal latitude. Mirrors `Country::getLatitudeDesc()`.
    #[must_use]
    pub fn latitude_desc(&self) -> Option<&str> {
        self.string_at("geo.latitude_desc")
    }

    /// The decimal longitude. Mirrors `Country::getLongitudeDesc()`.
    #[must_use]
    pub fn longitude_desc(&self) -> Option<&str> {
        self.string_at("geo.longitude_desc")
    }

    /// The maximum latitude. Mirrors `Country::getMaxLatitude()`.
    #[must_use]
    pub fn max_latitude(&self) -> Option<&str> {
        self.string_at("geo.max_latitude")
    }

    /// The maximum longitude. Mirrors `Country::getMaxLongitude()`.
    #[must_use]
    pub fn max_longitude(&self) -> Option<&str> {
        self.string_at("geo.max_longitude")
    }

    /// The minimum latitude. Mirrors `Country::getMinLatitude()`.
    #[must_use]
    pub fn min_latitude(&self) -> Option<&str> {
        self.string_at("geo.min_latitude")
    }

    /// The minimum longitude. Mirrors `Country::getMinLongitude()`.
    #[must_use]
    pub fn min_longitude(&self) -> Option<&str> {
        self.string_at("geo.min_longitude")
    }

    /// The area in square kilometres.
    ///
    /// Mirrors `Country::getArea()`, which PHP declares as `?int`. Three countries have a
    /// fractional area in the data, where PHP throws a `TypeError`; this returns the fraction.
    #[must_use]
    pub fn area(&self) -> Option<f64> {
        self.get("geo.area").and_then(Value::as_f64)
    }

    /// The region, such as `Africa`. Mirrors `Country::getRegion()`.
    #[must_use]
    pub fn region(&self) -> Option<&str> {
        self.string_at("geo.region")
    }

    /// The subregion. Mirrors `Country::getSubregion()`.
    #[must_use]
    pub fn subregion(&self) -> Option<&str> {
        self.string_at("geo.subregion")
    }

    /// The world region, such as `EMEA`. Mirrors `Country::getWorldRegion()`.
    #[must_use]
    pub fn world_region(&self) -> Option<&str> {
        self.string_at("geo.world_region")
    }

    /// The UN M49 region code. Mirrors `Country::getRegionCode()`.
    #[must_use]
    pub fn region_code(&self) -> Option<&str> {
        self.string_at("geo.region_code")
    }

    /// The UN M49 subregion code. Mirrors `Country::getSubregionCode()`.
    #[must_use]
    pub fn subregion_code(&self) -> Option<&str> {
        self.string_at("geo.subregion_code")
    }

    /// Whether the country has no coast. Mirrors `Country::isLandlocked()`.
    #[must_use]
    pub fn is_landlocked(&self) -> Option<bool> {
        self.get("geo.landlocked").and_then(Value::as_bool)
    }

    /// The ISO 3166-1 alpha-3 codes of the bordering countries. Mirrors `Country::getBorders()`.
    #[must_use]
    pub fn borders(&self) -> Option<&[Value]> {
        self.list_at("geo.borders")
    }

    /// The independence status, a free-form string such as `Yes`. Mirrors `Country::isIndependent()`.
    #[must_use]
    pub fn is_independent(&self) -> Option<&str> {
        self.string_at("geo.independent")
    }

    /// The first calling code, without the `00` prefix, such as `20`.
    ///
    /// Mirrors `Country::getCallingCode()`. On the short list's shape PHP throws a `TypeError`
    /// here; this returns the flat `calling_code` attribute instead.
    #[must_use]
    pub fn calling_code(&self) -> Option<&str> {
        match self.current_entry("dialling.calling_code") {
            // `current()` throws a TypeError on anything but an array: no fallback either.
            None => None,
            Some(Value::String(code)) if !is_falsy(Some(code)) => Some(code),
            // A truthy value of another type makes PHP's typed getter throw: no fallback.
            Some(value) if !is_falsy_value(value) => None,
            Some(_) => self.flat_calling_code(),
        }
    }

    /// `current(get($key, []))`: the first entry of the attribute, an empty list for an attribute
    /// that is missing or empty. `None` when the attribute is `null` or a scalar, which PHP's
    /// `current()` can't read.
    fn current_entry(&self, key: &str) -> Option<&Value> {
        self.current_source(key)
            .map(|list| first_entry(list).unwrap_or(&EMPTY_ARRAY))
    }

    /// `current(get('calling_code', [])) ?: null`. On the short list's shape the attribute is
    /// the code itself, where PHP throws a `TypeError`: the port returns the code.
    fn flat_calling_code(&self) -> Option<&str> {
        match self.get("calling_code") {
            Some(Value::String(s)) => (!is_falsy(Some(s))).then_some(s.as_str()),
            Some(list @ (Value::Array(_) | Value::Object(_))) => first_entry(list)
                .and_then(Value::as_str)
                .filter(|s| !is_falsy(Some(s))),
            _ => None,
        }
    }

    /// Every calling code. Mirrors `Country::getCallingCodes()`.
    #[must_use]
    pub fn calling_codes(&self) -> Option<&[Value]> {
        self.list_at("dialling.calling_code")
    }

    /// The national dialling prefix. Mirrors `Country::getNationalPrefix()`.
    #[must_use]
    pub fn national_prefix(&self) -> Option<&str> {
        self.string_at("dialling.national_prefix")
    }

    /// The first national phone number length.
    ///
    /// Mirrors `Country::getNationalNumberLength()`, which throws a `TypeError` for the one
    /// country whose data holds `null`; this returns `None`.
    #[must_use]
    pub fn national_number_length(&self) -> Option<i64> {
        self.first_int_at("dialling.national_number_lengths")
    }

    /// Every national phone number length. Mirrors `Country::getNationalNumberLengths()`.
    #[must_use]
    pub fn national_number_lengths(&self) -> Option<&[Value]> {
        self.list_at("dialling.national_number_lengths")
    }

    /// The first national destination code length.
    ///
    /// Mirrors `Country::getNationalDestinationCodeLength()`, which throws a `TypeError` for the
    /// one country whose data holds `null`; this returns `None`.
    #[must_use]
    pub fn national_destination_code_length(&self) -> Option<i64> {
        self.first_int_at("dialling.national_destination_code_lengths")
    }

    /// Every national destination code length. Mirrors `Country::getnationaldestinationcodelengths()`.
    #[must_use]
    pub fn national_destination_code_lengths(&self) -> Option<&[Value]> {
        self.list_at("dialling.national_destination_code_lengths")
    }

    /// The international dialling prefix, such as `00`. Mirrors `Country::getInternationalPrefix()`.
    #[must_use]
    pub fn international_prefix(&self) -> Option<&str> {
        self.string_at("dialling.international_prefix")
    }

    /// The `extra` attributes. Mirrors `Country::getExtra()`.
    #[must_use]
    pub fn extra(&self) -> Option<&Map<String, Value>> {
        self.map_at("extra")
    }

    /// The GeoNames ID. Mirrors `Country::getGeonameid()`.
    #[must_use]
    pub fn geonameid(&self) -> Option<i64> {
        self.int_at("extra.geonameid")
    }

    /// The SEC EDGAR code. Mirrors `Country::getEdgar()`.
    #[must_use]
    pub fn edgar(&self) -> Option<&str> {
        self.string_at("extra.edgar")
    }

    /// The ITU code. Mirrors `Country::getItu()`.
    #[must_use]
    pub fn itu(&self) -> Option<&str> {
        self.string_at("extra.itu")
    }

    /// The MARC code. Mirrors `Country::getMarc()`.
    #[must_use]
    pub fn marc(&self) -> Option<&str> {
        self.string_at("extra.marc")
    }

    /// The WMO code. Mirrors `Country::getWmo()`.
    #[must_use]
    pub fn wmo(&self) -> Option<&str> {
        self.string_at("extra.wmo")
    }

    /// The Distinguishing Signs code. Mirrors `Country::getDs()`.
    #[must_use]
    pub fn ds(&self) -> Option<&str> {
        self.string_at("extra.ds")
    }

    /// The FIFA code. Mirrors `Country::getFifa()`.
    #[must_use]
    pub fn fifa(&self) -> Option<&str> {
        self.string_at("extra.fifa")
    }

    /// The FIPS code. Mirrors `Country::getFips()`.
    #[must_use]
    pub fn fips(&self) -> Option<&str> {
        self.string_at("extra.fips")
    }

    /// The GAUL code. Mirrors `Country::getGaul()`.
    #[must_use]
    pub fn gaul(&self) -> Option<i64> {
        self.int_at("extra.gaul")
    }

    /// The IOC code. Mirrors `Country::getIoc()`.
    #[must_use]
    pub fn ioc(&self) -> Option<&str> {
        self.string_at("extra.ioc")
    }

    /// The COW letter code. Mirrors `Country::getCowc()`.
    #[must_use]
    pub fn cowc(&self) -> Option<&str> {
        self.string_at("extra.cowc")
    }

    /// The COW number. Mirrors `Country::getCown()`.
    #[must_use]
    pub fn cown(&self) -> Option<i64> {
        self.int_at("extra.cown")
    }

    /// The FAO code. Mirrors `Country::getFao()`.
    #[must_use]
    pub fn fao(&self) -> Option<i64> {
        self.int_at("extra.fao")
    }

    /// The IMF code. Mirrors `Country::getImf()`.
    #[must_use]
    pub fn imf(&self) -> Option<i64> {
        self.int_at("extra.imf")
    }

    /// The IPCC AR5 code. Mirrors `Country::getAr5()`.
    #[must_use]
    pub fn ar5(&self) -> Option<&str> {
        self.string_at("extra.ar5")
    }

    /// The postal address format. Mirrors `Country::getAddressFormat()`.
    #[must_use]
    pub fn address_format(&self) -> Option<&str> {
        self.string_at("extra.address_format")
    }

    /// Whether the country is an EU member. Mirrors `Country::isEuMember()`.
    #[must_use]
    pub fn is_eu_member(&self) -> Option<bool> {
        self.get("extra.eu_member").and_then(Value::as_bool)
    }

    /// The data protection regime, such as `GDPR`.
    ///
    /// Mirrors `Country::getDataProtection()`. The one country whose own record holds `false`
    /// gives `None`, where PHP returns `false`.
    #[must_use]
    pub fn data_protection(&self) -> Option<&str> {
        self.string_at("extra.data_protection")
    }

    /// The VAT rates. Mirrors `Country::getVatRates()`.
    #[must_use]
    pub fn vat_rates(&self) -> Option<&Map<String, Value>> {
        self.map_at("extra.vat_rates")
    }

    /// The flag emoji. Mirrors `Country::getEmoji()`.
    #[must_use]
    pub fn emoji(&self) -> Option<&str> {
        self.string_or("extra.emoji", "emoji")
    }

    /// The alpha-2 code as the asset getters use it: `None` when it is empty or `"0"`.
    #[cfg(any(
        feature = "divisions",
        feature = "flags",
        feature = "geodata",
        feature = "timezones",
        feature = "locales"
    ))]
    fn asset_code(&self) -> Option<&str> {
        self.iso_alpha2().filter(|code| !is_falsy(Some(code)))
    }

    /// The country's outline as GeoJSON: the text of `geodata/<code>.json`, byte for byte.
    ///
    /// Mirrors `Country::getGeoJson()`. The code is matched without regard to case, as in PHP.
    #[cfg(feature = "geodata")]
    #[must_use]
    pub fn geojson(&self) -> Option<&'static str> {
        data::geojson(self.asset_code()?)
    }

    /// The country's flag as an SVG document: the text of `flags/<code>.svg`, byte for byte.
    ///
    /// Mirrors `Country::getFlag()`. The code is matched without regard to case, as in PHP.
    #[cfg(feature = "flags")]
    #[must_use]
    pub fn flag(&self) -> Option<&'static str> {
        data::flag(self.asset_code()?)
    }

    /// The administrative divisions, `divisions/<code>.json` as decoded. Most countries key them
    /// by code; `is` and `pa` hold a list. `None` when the package has no file for the country.
    ///
    /// Mirrors `Country::getDivisions()`.
    #[cfg(feature = "divisions")]
    #[must_use]
    pub fn divisions(&self) -> Option<&'static Value> {
        data::divisions(self.asset_code()?)
    }

    /// One administrative division, by its key or, in a list, by its index, in the exact case.
    ///
    /// Mirrors `Country::getDivision($division)`.
    #[cfg(feature = "divisions")]
    #[must_use]
    pub fn division(&self, division: &str) -> Option<&'static Value> {
        let divisions = self.divisions()?;
        if is_empty_array(divisions) {
            return None;
        }
        lookup(divisions, array_key(division)).filter(|value| !value.is_null())
    }

    /// The IANA time zone identifiers of the country, in the order PHP lists them.
    ///
    /// Mirrors `Country::getTimezones()`. PHP reads them from the server's tzdata and matches the
    /// code exactly; these are the lists of the pinned conformance runtime, which
    /// `conformance/fixtures/manifest.json` names. Any code but two upper-case letters finds
    /// nothing: for another byte length PHP throws a `ValueError` and this gives an empty list,
    /// except for the falsy `""` and `"0"`, which give `None` here and `null` there.
    #[cfg(feature = "timezones")]
    #[must_use]
    pub fn timezones(&self) -> Option<&'static [String]> {
        let code = self.asset_code()?;
        if !is_region_code(code) {
            return Some(&[]);
        }
        Some(data::timezones(code).unwrap_or(&[]))
    }

    /// The ICU locale identifiers of the country, such as `ar_EG`.
    ///
    /// Mirrors `Country::getLocales()`. PHP compares the attribute with each locale's region,
    /// exactly: a country's two letters match, and so does a UN M49 region such as `001`. The
    /// lists are those of the pinned conformance runtime (`conformance/fixtures/manifest.json`).
    #[cfg(feature = "locales")]
    #[must_use]
    pub fn locales(&self) -> Option<&'static [String]> {
        // PHP compares the attribute with each locale's region, exactly, so it also finds the
        // locales of a UN M49 region such as `001`.
        Some(data::locales(self.asset_code()?).unwrap_or(&[]))
    }
}

static EMPTY_ARRAY: LazyLock<Value> = LazyLock::new(|| Value::Array(Vec::new()));

/// One step of a lookup that PHP chains with `??` or `?:`.
enum Step<T> {
    /// The chain stops here, with this value.
    Found(T),
    /// PHP goes on to the fallback.
    Fallback,
    /// PHP throws a `TypeError`: the getter fails instead of falling back.
    Failed,
}

/// The code a PHP getter puts into its path: `$code ? mb_strtolower($code) : null`, and a null
/// code is an empty segment.
fn code_or_empty(code: Option<&str>) -> &str {
    code.filter(|code| !is_falsy(Some(code))).unwrap_or("")
}

/// Walk the segments of the code through `map`, each looked up with PHP's case folding. A code
/// that isn't ASCII is folded as a whole first, which keeps a word's final sigma.
fn walk_folded<'v>(map: &'v Value, code: &str, fold: Fold) -> Option<&'v Value> {
    if code.is_ascii() {
        return code
            .split('.')
            .try_fold(map, |value, segment| folded_entry(value, segment, fold));
    }
    let folded = match fold {
        Fold::Lower => code.to_lowercase(),
        Fold::Upper => code.to_uppercase(),
    };
    folded
        .split('.')
        .try_fold(map, |value, segment| folded_entry(value, segment, fold))
}

/// The entry named `code` in a map or a list, after PHP's `mb_strtolower` or `mb_strtoupper`.
fn folded_entry<'v>(map: &'v Value, code: &str, fold: Fold) -> Option<&'v Value> {
    match map {
        Value::Object(map) => folded_in(map.iter().map(|(name, value)| (name.as_str(), value)), code, fold),
        // A list has int keys only: a numeric segment is an index, as in array_key_exists().
        Value::Array(_) => lookup(map, array_key(code)),
        _ => None,
    }
}

/// A path with a folded code in the middle, such as `name.native.eng.common`.
fn folded_path(head: &str, code: &str, fold: Fold, tail: &[&str]) -> String {
    let folded = match fold {
        Fold::Lower => code.to_lowercase(),
        Fold::Upper => code.to_uppercase(),
    };
    let mut path = format!("{head}.{folded}");
    for segment in tail {
        path.push('.');
        path.push_str(segment);
    }
    path
}

/// The first entry of a list or a map: what PHP's `current()` gives.
fn first_entry(value: &Value) -> Option<&Value> {
    match value {
        Value::Array(items) => items.first(),
        Value::Object(map) => map.values().next(),
        _ => None,
    }
}

/// PHP's `empty()`, for what a `?string` getter returned.
fn is_falsy(value: Option<&str>) -> bool {
    match value {
        None => true,
        Some(value) => value.is_empty() || value == "0",
    }
}

/// PHP's truthiness, for any value.
fn is_falsy_value(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::Bool(b) => !b,
        Value::Number(n) => n.as_f64() == Some(0.0),
        Value::String(s) => is_falsy(Some(s)),
        Value::Array(items) => items.is_empty(),
        Value::Object(map) => map.is_empty(),
    }
}

#[cfg(feature = "divisions")]
fn is_empty_array(value: &Value) -> bool {
    match value {
        Value::Array(items) => items.is_empty(),
        Value::Object(map) => map.is_empty(),
        _ => true,
    }
}

/// Whether PHP stores `code` as an integer array key: a canonical decimal, with a `-` or without,
/// that fits its 64-bit integer. `-0` and a number beyond the range stay string keys.
#[cfg(feature = "translations")]
pub(crate) fn php_integer_key(code: &str) -> Option<i64> {
    let (negative, digits) = code
        .strip_prefix('-')
        .map_or((false, code), |digits| (true, digits));
    let canonical = match digits.as_bytes() {
        [b'0'] => !negative,
        [first, rest @ ..] => first.is_ascii_digit() && *first != b'0' && rest.iter().all(u8::is_ascii_digit),
        _ => false,
    };
    canonical.then(|| code.parse().ok()).flatten()
}

#[cfg(feature = "timezones")]
/// A code as PHP's `DateTimeZone::listIdentifiers(PER_COUNTRY, $code)` matches it: exactly two
/// upper-case ASCII letters.
fn is_region_code(code: &str) -> bool {
    code.len() == 2 && code.bytes().all(|byte| byte.is_ascii_uppercase())
}
