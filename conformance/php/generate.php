<?php

declare(strict_types=1);

require __DIR__ . '/vendor/autoload.php';

use Rinvex\Country\Country;
use Rinvex\Country\CountryLoader;
use Rinvex\Country\CountryLoaderException;
use Rinvex\Country\CurrencyLoader;

$outDir = dirname(__DIR__) . '/fixtures';
if (! is_dir($outDir)) {
    mkdir($outDir, 0777, true);
}

function writeJson(string $path, mixed $data): void
{
    $json = json_encode($data, JSON_PRETTY_PRINT | JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES);
    if ($json === false) {
        throw new RuntimeException("Failed to encode JSON for {$path}: " . json_last_error_msg());
    }
    file_put_contents($path, $json . "\n");
}

function callSafe(callable $fn): array
{
    try {
        return ['ok' => true, 'value' => $fn()];
    } catch (Throwable $e) {
        return [
            'ok' => false,
            'error_class' => $e::class,
            'error_message' => $e->getMessage(),
        ];
    }
}

// 1. Provenance
$osTzdata = trim((string) @shell_exec("dpkg-query -W -f='\${Version}' tzdata 2>/dev/null"));
$provenance = [
    'upstream' => [
        'package' => 'rinvex/countries',
        'version' => 'v9.1.0',
    ],
    'php' => PHP_VERSION,
    'icu' => defined('INTL_ICU_VERSION') ? INTL_ICU_VERSION : null,
    'tzdb' => timezone_version_get(),
    'os_tzdata' => $osTzdata !== '' ? $osTzdata : null,
    'extensions' => [
        'intl' => extension_loaded('intl'),
        'mbstring' => extension_loaded('mbstring'),
    ],
];
writeJson("{$outDir}/provenance.json", $provenance);

// 2. Loader & Currencies
$shortlist = CountryLoader::countries(false, false);
$longlist = CountryLoader::countries(true, false);
$currenciesShort = CurrencyLoader::currencies(false);
$currenciesLong = CurrencyLoader::currencies(true);

$loaderCases = [
    'country_valid' => [
        'eg_lower' => CountryLoader::country('eg', false),
        'EG_upper' => CountryLoader::country('EG', false),
        'Us_mixed' => CountryLoader::country('Us', false),
        'nl_file' => CountryLoader::country('nl', false),
        'aq_file' => CountryLoader::country('aq', false),
        'lb_file' => CountryLoader::country('lb', false),
        'mv_file' => CountryLoader::country('mv', false),
        'sg_file' => CountryLoader::country('sg', false),
    ],
    'country_invalid' => [
        'unknown_xx' => callSafe(fn () => CountryLoader::country('xx')),
        'empty' => callSafe(fn () => CountryLoader::country('')),
        'too_long' => callSafe(fn () => CountryLoader::country('usa')),
    ],
    'shortlist' => [
        'count' => count($shortlist),
        'keys' => array_keys($shortlist),
        'samples' => [
            'eg' => $shortlist['eg'],
            'us' => $shortlist['us'],
            'aq' => $shortlist['aq'],
            'bv' => $shortlist['bv'],
            'hm' => $shortlist['hm'],
            'tf' => $shortlist['tf'],
            'um' => $shortlist['um'],
        ],
    ],
    'longlist' => [
        'count' => count($longlist),
        'keys' => array_keys($longlist),
        'diffs_from_file' => [
            'aq' => $longlist['aq'],
            'lb' => $longlist['lb'],
            'mv' => $longlist['mv'],
            'nl' => $longlist['nl'],
            'sg' => $longlist['sg'],
        ],
    ],
    'currencies_shortlist' => [
        'count' => count($currenciesShort),
        'data' => $currenciesShort,
    ],
    'currencies_longlist' => [
        'count' => count($currenciesLong),
        'data' => $currenciesLong,
    ],
];
writeJson("{$outDir}/loader.json", $loaderCases);

// 3. CountryLoader::where() cases
$whereSpecs = [
    ['id' => 'two_arg_region_africa', 'args' => ['geo.region', 'Africa']],
    ['id' => 'eq_name_common', 'args' => ['name.common', '=', 'Egypt']],
    ['id' => 'loose_eq_numeric_string', 'args' => ['iso_3166_1_numeric', '==', '4']],
    ['id' => 'strict_eq_numeric_string_4', 'args' => ['iso_3166_1_numeric', '===', '4']],
    ['id' => 'strict_eq_numeric_string_004', 'args' => ['iso_3166_1_numeric', '===', '004']],
    ['id' => 'neq_eu_member_true', 'args' => ['extra.eu_member', '!=', true]],
    ['id' => 'diamond_region_europe', 'args' => ['geo.region', '<>', 'Europe']],
    ['id' => 'strict_neq_eu_member_null', 'args' => ['extra.eu_member', '!==', null]],
    ['id' => 'lt_area_10', 'args' => ['geo.area', '<', 10]],
    ['id' => 'lte_area_1', 'args' => ['geo.area', '<=', 1]],
    ['id' => 'gt_area_string', 'args' => ['geo.area', '>', '12345678']],
    ['id' => 'gte_area_10000000', 'args' => ['geo.area', '>=', 10000000]],
    ['id' => 'unknown_operator_fallback', 'args' => ['iso_3166_1_alpha2', '~=', 'EG']],
    ['id' => 'null_eq_false', 'args' => ['extra.eu_member', '=', false]],
    ['id' => 'null_strict_eq_false', 'args' => ['extra.eu_member', '===', false]],
    ['id' => 'null_strict_eq_null', 'args' => ['extra.eu_member', '===', null]],
    ['id' => 'empty_string_eq_false', 'args' => ['capital', '=', false]],
    ['id' => 'empty_string_strict_eq_empty', 'args' => ['capital', '===', '']],
    ['id' => 'zero_eq_false', 'args' => ['extra.edgar', '=', false]],
    ['id' => 'zero_strict_eq_int_0', 'args' => ['extra.edgar', '===', 0]],
    ['id' => 'wildcard_currency_code', 'args' => ['currency.*.iso_4217_code', '=', ['EGP']]],
    ['id' => 'wildcard_at_end', 'args' => ['tld.*', '=', ['.eg', '.مصر']]],
    ['id' => 'missing_key_default_null', 'args' => ['nonexistent.key', '===', null]],
    ['id' => 'segment_array_key', 'args' => [['geo', 'region'], '=', 'Oceania']],
    ['id' => 'array_eq_borders', 'args' => ['geo.borders', '=', ['ISR', 'LBY', 'SDN']]],
];

$whereResults = [];
foreach ($whereSpecs as $spec) {
    $res = CountryLoader::where(...$spec['args']);
    $whereResults[] = [
        'id' => $spec['id'],
        'args' => $spec['args'],
        'codes' => array_keys($res),
        'count' => count($res),
    ];
}
writeJson("{$outDir}/where.json", ['cases' => $whereResults]);

// 4. Country getters, constructor, get/set, translations, divisions, flags, geodata
$sampleCodes = ['eg', 'us', 'gb', 'nl', 'aq', 'va', 'za', 'xk', 'lb', 'mv', 'sg', 'mc', 'um', 'is', 'pa', 'ph', 'tm', 'bq', 'sh', 'uy', 'bo', 'bt'];
$getterNames = [
    'getName', 'getOfficialName', 'getNativeName', 'getNativeOfficialName', 'getNativeNames',
    'getDemonym', 'getCapital', 'getIsoAlpha2', 'getIsoAlpha3', 'getIsoNumeric',
    'getCurrency', 'getCurrencies', 'getTld', 'getTlds', 'getAltSpellings',
    'getLanguage', 'getLanguages', 'getContinent', 'usesPostalCode',
    'getLatitude', 'getLongitude', 'getLatitudeDesc', 'getLongitudeDesc',
    'getMaxLatitude', 'getMaxLongitude', 'getMinLatitude', 'getMinLongitude',
    'getArea', 'getRegion', 'getSubregion', 'getWorldRegion', 'getRegionCode', 'getSubregionCode',
    'isLandlocked', 'getBorders', 'isIndependent',
    'getCallingCode', 'getCallingCodes', 'getNationalPrefix',
    'getNationalNumberLength', 'getNationalNumberLengths',
    'getNationalDestinationCodeLength', 'getnationaldestinationcodelengths',
    'getInternationalPrefix',
    'getGeonameid', 'getEdgar', 'getItu', 'getMarc', 'getWmo', 'getDs',
    'getFifa', 'getFips', 'getGaul', 'getIoc', 'getCowc', 'getCown',
    'getFao', 'getImf', 'getAr5', 'getAddressFormat', 'isEuMember',
    'getDataProtection', 'getVatRates', 'getEmoji',
];

$countryGetters = [];
foreach ($sampleCodes as $code) {
    $c = CountryLoader::country($code);
    $row = [];
    foreach ($getterNames as $m) {
        $row[$m] = callSafe(fn () => $c->{$m}());
    }
    $row['getFlag_meta'] = [
        'present' => $c->getFlag() !== null,
        'len' => $c->getFlag() !== null ? strlen($c->getFlag()) : 0,
        'sha256' => $c->getFlag() !== null ? hash('sha256', $c->getFlag()) : null,
    ];
    $row['getGeoJson_meta'] = [
        'present' => $c->getGeoJson() !== null,
        'len' => $c->getGeoJson() !== null ? strlen($c->getGeoJson()) : 0,
        'sha256' => $c->getGeoJson() !== null ? hash('sha256', $c->getGeoJson()) : null,
    ];
    $divs = $c->getDivisions();
    $row['getDivisions_meta'] = [
        'present' => $divs !== null,
        'count' => is_array($divs) ? count($divs) : 0,
        'first_key' => is_array($divs) && count($divs) > 0 ? array_key_first($divs) : null,
    ];
    $countryGetters[$code] = $row;
}

// Special edge cases for Country methods
$eg = CountryLoader::country('eg');
$ch = CountryLoader::country('ch');
$custom = new Country($eg->getAttributes());
$custom->set('a.b', 'literal_dotted');
$custom->set('null_key', null);

$countryEdgeCases = [
    'construct_missing_mandatory' => callSafe(fn () => new Country(['name' => ['common' => 'Test']])),
    'get_null_returns_all_keys' => array_keys($eg->get(null)),
    'get_literal_dotted_wins' => $custom->get('a.b'),
    'get_literal_null_uses_default' => $custom->get('null_key', 'fallback'),
    'get_nested_null_survives' => $eg->get('extra.eu_member', 'fallback'),
    'get_missing_uses_default' => $eg->get('does.not.exist', 'fallback'),
    'native_name_specific_lang' => [
        'ch_deu' => $ch->getNativeName('deu'),
        'ch_DEU_upper' => $ch->getNativeName('DEU'),
        'ch_fra' => $ch->getNativeName('fra'),
        'ch_missing_fallback' => $ch->getNativeName('zzz'),
    ],
    'language_specific' => [
        'ch_fra' => $ch->getLanguage('fra'),
        'ch_FRA_upper' => $ch->getLanguage('FRA'),
        'ch_missing_fallback' => $ch->getLanguage('zzz'),
    ],
    'currency_specific' => [
        'eg_egp_lower' => $eg->getCurrency('egp'),
        'eg_missing_fallback' => $eg->getCurrency('zzz'),
    ],
    'translations_eg' => [
        'keys_count' => count($eg->getTranslations()),
        'first_key' => array_key_first($eg->getTranslations()),
        'eng' => $eg->getTranslation('eng'),
        'ENG_case_sensitive_fallback' => $eg->getTranslation('ENG'),
        'ara' => $eg->getTranslation('ara'),
        'null_fallback' => $eg->getTranslation(null),
    ],
    'divisions_eg' => [
        'C' => $eg->getDivision('C'),
        'c_case_sensitive' => $eg->getDivision('c'),
        'missing' => $eg->getDivision('NOPE'),
    ],
    'divisions_is_list' => [
        '0' => CountryLoader::country('is')->getDivision('0'),
        'first_key' => array_key_first(CountryLoader::country('is')->getDivisions()),
    ],
];

writeJson("{$outDir}/country_getters.json", [
    'samples' => $countryGetters,
    'edge_cases' => $countryEdgeCases,
]);

// 5. Full timezones & locales oracle for all 250 countries
$timezones = [];
$locales = [];
foreach (array_keys($longlist) as $code) {
    $c = CountryLoader::country($code);
    $timezones[$code] = $c->getTimezones();
    $locales[$code] = $c->getLocales();
}
writeJson("{$outDir}/timezones_locales.json", [
    'provenance' => $provenance,
    'timezones' => $timezones,
    'locales' => $locales,
]);

// 6. Validation rules (country & currency)
$countryRule = fn (mixed $value): bool => is_string($value) && mb_strlen($value) === 2 && array_key_exists(mb_strtolower($value), $shortlist);
$currencyRule = fn (mixed $value): bool => is_string($value) && mb_strlen($value) === 3 && array_key_exists(mb_strtoupper($value), $currenciesShort);

$validationCases = [
    'country' => [
        ['id' => 'valid_lower', 'value' => 'us', 'valid' => $countryRule('us')],
        ['id' => 'valid_upper', 'value' => 'US', 'valid' => $countryRule('US')],
        ['id' => 'valid_mixed', 'value' => 'Eg', 'valid' => $countryRule('Eg')],
        ['id' => 'invalid_unknown', 'value' => 'xx', 'valid' => $countryRule('xx')],
        ['id' => 'invalid_alpha3', 'value' => 'USA', 'valid' => $countryRule('USA')],
        ['id' => 'invalid_short', 'value' => 'u', 'valid' => $countryRule('u')],
        ['id' => 'invalid_empty', 'value' => '', 'valid' => $countryRule('')],
        ['id' => 'invalid_whitespace', 'value' => 'US ', 'valid' => $countryRule('US ')],
        ['id' => 'invalid_int', 'value' => 12, 'valid' => $countryRule(12)],
        ['id' => 'invalid_null', 'value' => null, 'valid' => $countryRule(null)],
        ['id' => 'unicode_kelvin_kr', 'value' => "\u{212A}R", 'valid' => $countryRule("\u{212A}R")],
    ],
    'currency' => [
        ['id' => 'valid_upper', 'value' => 'USD', 'valid' => $currencyRule('USD')],
        ['id' => 'valid_lower', 'value' => 'usd', 'valid' => $currencyRule('usd')],
        ['id' => 'valid_mixed', 'value' => 'EgP', 'valid' => $currencyRule('EgP')],
        ['id' => 'invalid_unknown', 'value' => 'XXX', 'valid' => $currencyRule('XXX')],
        ['id' => 'invalid_short', 'value' => 'US', 'valid' => $currencyRule('US')],
        ['id' => 'invalid_empty', 'value' => '', 'valid' => $currencyRule('')],
        ['id' => 'invalid_int', 'value' => 840, 'valid' => $currencyRule(840)],
        ['id' => 'invalid_null', 'value' => null, 'valid' => $currencyRule(null)],
        ['id' => 'unicode_long_s_usd', 'value' => "u\u{017F}d", 'valid' => $currencyRule("u\u{017F}d")],
    ],
];
writeJson("{$outDir}/validation.json", $validationCases);

echo "Generated conformance fixtures in {$outDir}\n";
