# Migrating from PHP

This page maps each rinvex/countries call to its Rust equivalent, for code that moves from PHP and Laravel to Laravel for Rust.

Import what you use from the crate root:

```rust
use laravel_rust_countries::{CountryError, WhereOp, countries, country, currencies, where_countries};
```

PHP's helper functions and its static loader methods map to the same Rust functions. Where PHP takes a
boolean argument, Rust has a function per combination:

```php
$egypt = country('eg');
$capital = $egypt->getCapital();
$eu = \Rinvex\Country\CountryLoader::where('extra.eu_member', '===', true);
```

```rust
use laravel_rust_countries::{CountryError, WhereOp, country, where_countries};

fn main() -> Result<(), CountryError> {
    let egypt = country("eg")?;
    let capital = egypt.capital();
    let eu = where_countries("extra.eu_member", WhereOp::StrictEq, true);

    assert_eq!(capital, Some("Cairo"));
    assert_eq!(eu.len(), 27);
    Ok(())
}
```

## Loaders

| PHP | Rust |
| --- | --- |
| `country('eg')`, `CountryLoader::country('eg')` | `country("eg")?`, a `Country` |
| `country('eg', false)`, `CountryLoader::country('eg', false)` | `country_raw("eg")?`, the attributes as a map |
| `countries()`, `CountryLoader::countries()` | `countries()` |
| `countries(true)` | `countries_long()` |
| `countries(false, true)` | `countries_hydrated()?` |
| `countries(true, true)` | `countries_long_hydrated()?` |
| `CountryLoader::where('geo.region', 'Africa')` | `where_eq("geo.region", "Africa")` |
| `CountryLoader::where('geo.area', '>', 1000000)` | `where_countries("geo.area", ">", 1_000_000)`, or `WhereOp::Gt` |
| `CountryLoader::where('extra.eu_member', '===', true)` | `where_countries("extra.eu_member", WhereOp::StrictEq, true)` |
| `currencies()`, `CurrencyLoader::currencies()` | `currencies()`, a sorted set of codes |
| `currencies(true)`, `CurrencyLoader::currencies(true)` | `currencies_long()`, a sorted map of code to details |
| `new Country($attributes)` | `Country::new(attributes)?` |
| `CountryLoaderException` | `CountryError::InvalidCountry` |
| `Exception('Missing mandatory country attributes!')` | `CountryError::MissingMandatoryAttributes` |

What the lists return:

| PHP returns | Rust returns |
| --- | --- |
| An array of countries keyed by lower-case code | `&'static IndexMap<String, serde_json::Value>`, or `IndexMap<String, Country>` when hydrated |
| `where()`: an array of country arrays | `IndexMap<&'static str, &'static serde_json::Value>`, in the long list's order |
| `currencies()`: an array whose keys and values are the codes | `&'static BTreeSet<String>` |
| `currencies(true)`: an array of code to details | `&'static BTreeMap<String, serde_json::Value>` |

The error messages are PHP's, word for word.

## Validation

| PHP | Rust |
| --- | --- |
| `'country' => 'country'` in a rules array | `#[validate(CountryRule)]` on a field, or `Rule::from(CountryRule::new())` |
| `'currency' => 'currency'` | `#[validate(CurrencyRule)]`, or `Rule::from(CurrencyRule::new())` |
| the `validation.invalid_country` translation line | `INVALID_COUNTRY_MESSAGE`, or `CountryRule::new().message("…")` |
| the `validation.invalid_currency` translation line | `INVALID_CURRENCY_MESSAGE`, or `CurrencyRule::new().message("…")` |
| `CountryServiceProvider` | nothing to register |

[Getting started](getting-started.md#validate-country-and-currency-codes) shows both forms.

## Country methods

Getters drop the `get` prefix and use snake case. Every getter returns an `Option`, except
`translations()`, which returns an owned map; `translation()` returns an owned map inside its `Option`.
The `Option` is `None` where PHP returns `null`, and where PHP would throw a `TypeError` on the data
(see [Differences](#differences)). Strings are `Option<&str>`, booleans `Option<bool>`, whole numbers
`Option<i64>`; lists are `Option<&[serde_json::Value]>` and maps
`Option<&serde_json::Map<String, serde_json::Value>>`, borrowed from the country.

Where PHP takes an optional language or currency code, Rust takes an `Option<&str>`. `None` gives the
first entry, as PHP does without an argument.

| PHP | Rust |
| --- | --- |
| `getAttributes()`, `get(null)` | `attributes()` |
| `get('geo.region')` | `get("geo.region")`, an `Option<&Value>` |
| `get('geo.region', $default)` | `get_or("geo.region", &default)` |
| `set($key, $value)`, `setAttributes($attributes)` | `set(key, value)`, `set_attributes(attributes)` |
| `getName()`, `getOfficialName()` | `name()`, `official_name()` |
| `getNativeName('ara')`, `getNativeOfficialName('ara')` | `native_name(Some("ara"))`, `native_official_name(Some("ara"))` |
| `getNativeNames()`, `getDemonym()`, `getCapital()` | `native_names()`, `demonym()`, `capital()` |
| `getIsoAlpha2()`, `getIsoAlpha3()`, `getIsoNumeric()` | `iso_alpha2()`, `iso_alpha3()`, `iso_numeric()` |
| `getCurrency('EGP')`, `getCurrencies()` | `currency(Some("EGP"))`, `currencies()` |
| `getTld()`, `getTlds()`, `getAltSpellings()` | `tld()`, `tlds()`, `alt_spellings()` |
| `getLanguage('ara')`, `getLanguages()` | `language(Some("ara"))`, `languages()` |
| `getTranslations()`, `getTranslation('fra')` | `translations()`, `translation(Some("fra"))` |
| `getGeodata()`, `getContinent()`, `usesPostalCode()` | `geodata()`, `continent()`, `uses_postal_code()` |
| `getLatitude()`, `getLongitude()` | `latitude()`, `longitude()` |
| `getLatitudeDesc()`, `getLongitudeDesc()` | `latitude_desc()`, `longitude_desc()` |
| `getMaxLatitude()`, `getMaxLongitude()` | `max_latitude()`, `max_longitude()` |
| `getMinLatitude()`, `getMinLongitude()` | `min_latitude()`, `min_longitude()` |
| `getArea()` | `area()`, an `Option<f64>` |
| `getRegion()`, `getSubregion()`, `getWorldRegion()` | `region()`, `subregion()`, `world_region()` |
| `getRegionCode()`, `getSubregionCode()` | `region_code()`, `subregion_code()` |
| `isLandlocked()`, `getBorders()`, `isIndependent()` | `is_landlocked()`, `borders()`, `is_independent()` |
| `getCallingCode()`, `getCallingCodes()` | `calling_code()`, `calling_codes()` |
| `getNationalPrefix()`, `getInternationalPrefix()` | `national_prefix()`, `international_prefix()` |
| `getNationalNumberLength()`, `getNationalNumberLengths()` | `national_number_length()`, `national_number_lengths()` |
| `getNationalDestinationCodeLength()` | `national_destination_code_length()` |
| `getnationaldestinationcodelengths()` (all lower case in PHP) | `national_destination_code_lengths()` |
| `getExtra()`, `getGeonameid()` | `extra()`, `geonameid()` |
| `getEdgar()`, `getItu()`, `getMarc()`, `getWmo()`, `getDs()` | `edgar()`, `itu()`, `marc()`, `wmo()`, `ds()` |
| `getFifa()`, `getFips()`, `getGaul()`, `getIoc()` | `fifa()`, `fips()`, `gaul()`, `ioc()` |
| `getCowc()`, `getCown()`, `getFao()`, `getImf()`, `getAr5()` | `cowc()`, `cown()`, `fao()`, `imf()`, `ar5()` |
| `getAddressFormat()`, `isEuMember()` | `address_format()`, `is_eu_member()` |
| `getDataProtection()`, `getVatRates()`, `getEmoji()` | `data_protection()`, `vat_rates()`, `emoji()` |
| `getGeoJson()` | `geojson()`, with the `geodata` feature |
| `getFlag()` | `flag()`, with the `flags` feature |
| `getDivisions()`, `getDivision('C')` | `divisions()`, `division("C")`, with the `divisions` feature |
| `getTimezones()` | `timezones()`, with the `timezones` feature |
| `getLocales()` | `locales()`, with the `locales` feature |

`is_independent()` returns a string such as `"Yes"`, as PHP's `isIndependent()` does.

## Differences

The README's [Differences from PHP](https://github.com/bowerbird-si/laravel-rust-countries#differences-from-php)
gives each one in full. In short:

- A code is only a lookup key. PHP builds a file path from it, so `country('../translations/eg', false)`
  reads another file; here that is an unknown code.
- Where PHP throws a `TypeError` on the data, the getter returns a value or `None`: `area()` is a float, so
  Monaco, the US Minor Outlying Islands and Vatican City have an area; `edgar()`, `itu()`, `fifa()`,
  `marc()` and `international_prefix()` give `None` where the data holds `0`; Kosovo's
  `national_number_length()` and `national_destination_code_length()` give `None`.
- On the short list (`countries_hydrated()`), `calling_code()` returns the calling code and
  `currency()` and `currencies()` return `None`. PHP throws a `TypeError` for all three.
- The list and map getters are typed. If you supply a different shape through `Country::new()`,
  `set_attributes()`, or `set()`, list getters return `None` for a non-empty map and an empty list for
  an empty map. `currencies()` and `languages()` return `None` for a non-empty list and an empty map
  for an empty list. PHP returns the original array. `translation()` returns `None` where PHP
  returns a list or throws.
- Rust's `WhereKey::Segments` only accepts strings. If no wildcard comes before a null segment,
  pass the preceding segments. For example, migrate `['geo', 'region', null, 'unused']` to
  `WhereKey::Segments(&["geo", "region"])`. An earlier wildcard can cause PHP to flatten the results
  if it sees a later wildcard in the remaining path, even after the null. In the shipped data,
  PHP's `where(['tld', '*', null, '*'], '=', [])` matches all 250 countries. Truncating to
  `["tld", "*"]` matches only three.
- `Country::new` returns `MissingMandatoryAttributes` for attributes PHP's constructor rejects with a
  `TypeError`.
- `data_protection()` gives `None` for the Maldives, where PHP returns `false`.
- `timezones()` and `locales()` are the lists of the pinned conformance environment, not of your server.
  For `timezones()`, a code of the wrong byte length gives an empty list where PHP throws a
  `ValueError`, except `""` and `"0"`, which give `None` as PHP gives `null`; `locales()` matches
  any region ICU knows, as in PHP.
- The rules ship an English message. PHP shows the untranslated key `validation.invalid_country` unless
  the application defines it.
- There is no service provider: the rules are types.
