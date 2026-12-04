# Migrating from PHP

This page lists each rinvex/countries call and its Rust equivalent, for code moving from PHP to Laravel for Rust.

Import what you use from the crate root: `use laravel_rust_countries::{country, countries, WhereOp, …};`.

## Loading countries

| PHP | Rust |
| --- | --- |
| `country('eg')`, `CountryLoader::country('eg')` | `country("eg")?` |
| `country('eg', false)` | `country_raw("eg")?` |
| `countries()` | `countries()` |
| `countries(true)` | `countries_long()` |
| `countries(false, true)` | `countries_hydrated()?` |
| `countries(true, true)` | `countries_long_hydrated()?` |
| `CountryLoader::where('geo.region', 'Africa')` | `where_eq("geo.region", "Africa")` |
| `CountryLoader::where('geo.area', '>', 1000000)` | `where_countries("geo.area", ">", 1_000_000)` or `WhereOp::Gt` |
| `CountryLoader::where('extra.eu_member', '===', true)` | `where_countries("extra.eu_member", WhereOp::StrictEq, true)` |
| `currencies()`, `CurrencyLoader::currencies()` | `currencies()` |
| `currencies(true)` | `currencies_long()` |
| `CountryLoaderException` | `CountryError::InvalidCountry` |
| `new Country($attributes)` | `Country::new(attributes)?` |

## Validation

| PHP | Rust |
| --- | --- |
| `'country' => 'country'` | `Rule::from(CountryRule::new())` |
| `'currency' => 'currency'` | `Rule::from(CurrencyRule::new())` |
| `validation.invalid_country` translation | `INVALID_COUNTRY_MESSAGE`, or `CountryRule::new().message("…")` |
| `validation.invalid_currency` translation | `INVALID_CURRENCY_MESSAGE`, or `CurrencyRule::new().message("…")` |
| `CountryServiceProvider` | `CountryServiceProvider::new()` |

## Country getters

Getters drop `get` and use snake case. They return `Option`: `None` where PHP returns `null`, and also
where PHP would throw a `TypeError` (see [the differences](#differences)).

| PHP | Rust |
| --- | --- |
| `get('geo.region')`, `get(null)` | `get("geo.region")`, `get_or(None, Value::Null)` |
| `set($key, $value)`, `setAttributes()`, `getAttributes()` | `set(key, value)`, `set_attributes()`, `attributes()` |
| `getName()`, `getOfficialName()` | `name()`, `official_name()` |
| `getNativeName('ara')`, `getNativeOfficialName()` | `native_name(Some("ara"))`, `native_official_name(None)` |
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
| `getArea()` | `area()`, an `f64` |
| `getRegion()`, `getSubregion()`, `getWorldRegion()` | `region()`, `subregion()`, `world_region()` |
| `getRegionCode()`, `getSubregionCode()` | `region_code()`, `subregion_code()` |
| `isLandlocked()`, `getBorders()`, `isIndependent()` | `is_landlocked()`, `borders()`, `is_independent()` |
| `getCallingCode()`, `getCallingCodes()` | `calling_code()`, `calling_codes()` |
| `getNationalPrefix()`, `getInternationalPrefix()` | `national_prefix()`, `international_prefix()` |
| `getNationalNumberLength()`, `getNationalNumberLengths()` | `national_number_length()`, `national_number_lengths()` |
| `getNationalDestinationCodeLength()` | `national_destination_code_length()` |
| `getnationaldestinationcodelengths()` | `national_destination_code_lengths()` |
| `getExtra()`, `getGeonameid()` | `extra()`, `geonameid()` |
| `getEdgar()`, `getItu()`, `getMarc()`, `getWmo()`, `getDs()` | `edgar()`, `itu()`, `marc()`, `wmo()`, `ds()` |
| `getFifa()`, `getFips()`, `getGaul()`, `getIoc()` | `fifa()`, `fips()`, `gaul()`, `ioc()` |
| `getCowc()`, `getCown()`, `getFao()`, `getImf()`, `getAr5()` | `cowc()`, `cown()`, `fao()`, `imf()`, `ar5()` |
| `getAddressFormat()`, `isEuMember()` | `address_format()`, `is_eu_member()` |
| `getDataProtection()`, `getVatRates()`, `getEmoji()` | `data_protection()`, `vat_rates()`, `emoji()` |
| `getGeoJson()` | `geojson()`, with the `geodata` feature |
| `getFlag()` | `flag()`, with the `flags` feature |
| `getDivisions()`, `getDivision('C')` | `divisions()`, `division("C")`, with the `divisions` feature |
| `getTimezones()`, `getLocales()` | `timezones()`, `locales()`, with the `timezones` and `locales` features |

Where PHP takes an optional language or currency code, Rust takes an `Option<&str>`; pass `None` for the
first entry, as PHP does without an argument.

## Differences

- Data is embedded at compile time. PHP reads a JSON file whose path includes the code you pass; here a
  code is only a lookup key and never reaches the file system.
- `area()` returns `f64`, so the fractional areas of Monaco, the US Minor Outlying Islands and Vatican
  City work. PHP throws a `TypeError` for them.
- String getters return `None` where the data holds `0` or `false` instead of a string. PHP throws a
  `TypeError` for the typed getters (`getEdgar`, `getItu`, `getFifa`, `getMarc`,
  `getInternationalPrefix`), and `getDataProtection()` returns `false` for the Maldives.
- `national_number_length()` and `national_destination_code_length()` return `None` for Kosovo, where PHP
  throws a `TypeError`.
- Validation rules are types, not registered strings, and their messages are constants you can replace per
  rule.
- Divisions, flags, geodata, translations, timezones and locales are Cargo features.

The README's [Differences from PHP](https://github.com/bowerbird-si/laravel-rust-countries#differences-from-php) section gives the reasons.
