<?php

/**
 * The PHP oracle for this port's conformance fixtures.
 *
 * Runs against the pinned rinvex/countries and laravel/framework in `composer.lock`, inside the
 * image named in `parity.toml`. Run it through `scripts/kit parity regenerate`, never by hand for
 * fixtures that get committed.
 *
 * Output contract (format version 2):
 * - `manifest.json` records where the fixtures came from;
 * - `inventory.json` lists every public method and helper the package exposes (it has no cases);
 * - `resources.json` hashes every upstream resource file (it has no cases);
 * - every other file holds cases: objects with an `"id"`, one JSON object per line (`.jsonl`)
 *   or one pretty-printed document (`.json`). `timezones_locales.json` is a design vector.
 */

declare(strict_types=1);

require __DIR__ . '/vendor/autoload.php';

// A Laravel application turns every warning into an exception (HandleExceptions). So does the
// oracle: a getter that only works because PHP ignores a warning is recorded as a failure.
set_error_handler(static function (int $number, string $message, string $file = '', int $line = 0): bool {
    if ((error_reporting() & $number) && ! in_array($number, [E_DEPRECATED, E_USER_DEPRECATED], true)) {
        throw new ErrorException($message, 0, $number, $file, $line);
    }

    return true;
});

use Composer\InstalledVersions;
use Illuminate\Foundation\Application;
use Illuminate\Support\Facades\Facade;
use Illuminate\Translation\ArrayLoader;
use Illuminate\Translation\Translator;
use Illuminate\Validation\ValidationServiceProvider;
use Rinvex\Country\Country;
use Rinvex\Country\CountryLoader;
use Rinvex\Country\CountryLoaderException;
use Rinvex\Country\CurrencyLoader;
use Rinvex\Country\Providers\CountryServiceProvider;

const GENERATOR = 'conformance/php/generate.php';
const FORMAT_VERSION = 2;
const WITHOUT_CASES = ['manifest.json', 'inventory.json', 'resources.json'];

$outDir = dirname(__DIR__) . '/fixtures';
if (! is_dir($outDir)) {
    mkdir($outDir, 0777, true);
}

/**
 * Encode for a fixture. Escapes nothing that JSON allows unescaped, fails loudly on bad input,
 * and keeps a whole float a float (`9.0`): PHP's `===` tells it from the int `9`.
 */
function j(mixed $value, int $flags = 0): string
{
    return json_encode(
        $value,
        JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES | JSON_THROW_ON_ERROR | JSON_PRESERVE_ZERO_FRACTION | $flags
    );
}

/** The files this run wrote, to count their cases and to delete anything left over. */
$written = [];

function writeJson(string $name, mixed $data): void
{
    file_put_contents(dirname(__DIR__) . "/fixtures/{$name}", j($data, JSON_PRETTY_PRINT) . "\n");
    $GLOBALS['written'][] = $name;
}

/** One case per line: stable, diffable and greppable by case id. */
function writeJsonl(string $name, iterable $rows): void
{
    $text = '';
    foreach ($rows as $row) {
        $text .= j($row) . "\n";
    }
    file_put_contents(dirname(__DIR__) . "/fixtures/{$name}", $text);
    $GLOBALS['written'][] = $name;
}

/**
 * Run a call that is expected to succeed or to fail with a typed error. Unexpected failures
 * propagate and stop the run; the caller says which with `$mayFail`.
 */
function outcome(callable $call, bool $mayFail = false): array
{
    try {
        return ['ok' => true, 'value' => $call()];
    } catch (Throwable $e) {
        if (! $mayFail) {
            throw $e;
        }
        return ['ok' => false, 'error' => $e::class, 'message' => $e->getMessage()];
    }
}

/** Turn `[id => value]` into `[{id, value}]` rows. */
function rows(array $cases): array
{
    return array_map(fn ($id, $value) => ['id' => $id, 'value' => $value], array_keys($cases), $cases);
}

// ---------------------------------------------------------------------------
// 1. Inventory: every public method and helper the package declares, so a test can check that
//    the coverage matrix leaves nothing out.
// ---------------------------------------------------------------------------
$inventory = ['methods' => [], 'helpers' => [], 'inherited' => []];
$sourceDir = realpath(dirname((new ReflectionClass(Country::class))->getFileName()));
$helperFile = $sourceDir . '/helpers.php';
$classes = [
    Country::class,
    CountryLoader::class,
    CurrencyLoader::class,
    CountryServiceProvider::class,
    CountryLoaderException::class,
];
foreach ($classes as $class) {
    foreach ((new ReflectionClass($class))->getMethods(ReflectionMethod::IS_PUBLIC) as $method) {
        $file = $method->getFileName();
        $declaredByPackage = $file !== false
            && str_starts_with(realpath($file), $sourceDir . DIRECTORY_SEPARATOR);
        $entry = [
            'method' => $class . '::' . $method->getName(),
            'parameters' => array_map(fn ($p) => '$' . $p->getName(), $method->getParameters()),
            'return' => (string) $method->getReturnType(),
        ];
        $inventory[$declaredByPackage ? 'methods' : 'inherited'][] = $entry;
    }
}
foreach (get_defined_functions()['user'] as $function) {
    if ((new ReflectionFunction($function))->getFileName() === $helperFile) {
        $inventory['helpers'][] = $function;
    }
}
sort($inventory['helpers']);
writeJson('inventory.json', $inventory);

// ---------------------------------------------------------------------------
// 2. Resources: a hash of every upstream file, as this PHP reads it from disk.
// ---------------------------------------------------------------------------
$resourcesDir = $sourceDir . '/../resources';
$files = [];
$iterator = new RecursiveIteratorIterator(
    new RecursiveDirectoryIterator($resourcesDir, FilesystemIterator::SKIP_DOTS)
);
foreach ($iterator as $file) {
    $relative = substr($file->getPathname(), strlen($resourcesDir) + 1);
    $files[$relative] = ['sha256' => hash_file('sha256', $file->getPathname()), 'bytes' => $file->getSize()];
}
ksort($files);
writeJson('resources.json', ['files' => $files]);

// ---------------------------------------------------------------------------
// 3. The three country lists, as PHP decodes them.
// ---------------------------------------------------------------------------
$shortlist = CountryLoader::countries(false, false);
$longlist = CountryLoader::countries(true, false);
$codes = array_keys($longlist);

writeJsonl('shortlist.jsonl', array_map(fn ($code) => [
    'id' => "shortlist:{$code}",
    'code' => $code,
    'attributes' => $shortlist[$code],
], array_keys($shortlist)));

writeJsonl('longlist.jsonl', array_map(fn ($code) => [
    'id' => "longlist:{$code}",
    'code' => $code,
    'attributes' => $longlist[$code],
], $codes));

writeJsonl('country_file.jsonl', array_map(fn ($code) => [
    'id' => "country-file:{$code}",
    'code' => $longlist[$code]['iso_3166_1_alpha2'],
    'attributes' => CountryLoader::country($code, false),
], $codes));

// ---------------------------------------------------------------------------
// 4. Loader: errors and path-like codes, the currency lists, the global helpers.
// ---------------------------------------------------------------------------
$currenciesShort = CurrencyLoader::currencies(false);
$currenciesLong = CurrencyLoader::currencies(true);
ksort($currenciesShort);
ksort($currenciesLong);

$loaderCases = [
    'country-unknown-xx' => outcome(fn () => CountryLoader::country('xx'), mayFail: true),
    'country-empty-code' => outcome(fn () => CountryLoader::country(''), mayFail: true),
    'country-alpha3-code' => outcome(fn () => CountryLoader::country('usa'), mayFail: true),
    'country-uppercase-code' => CountryLoader::country('EG', false) === CountryLoader::country('eg', false),
    // The code is concatenated into a file path, so `..` segments read other JSON files.
    'country-traversal-same-record' => CountryLoader::country('./nl', false) === CountryLoader::country('nl', false),
    'country-traversal-translations-raw' => outcome(fn () => CountryLoader::country('../translations/eg', false), mayFail: true),
    'country-traversal-translations-hydrated' => outcome(fn () => CountryLoader::country('../translations/eg'), mayFail: true),
    'country-traversal-outside-package' => outcome(fn () => CountryLoader::country('../../../../package', false), mayFail: true),
    // A code that names one of the package's own files: the whole list is decoded for it.
    'country-named-like-the-long-list-raw' => outcome(fn () => count(CountryLoader::country('longlist', false)), mayFail: true),
    'country-named-like-the-long-list' => outcome(fn () => CountryLoader::country('longlist'), mayFail: true),
    'country-named-like-the-short-list' => outcome(fn () => CountryLoader::country('SHORTLIST'), mayFail: true),
    'currency-loader-shortlist' => $currenciesShort,
    'currency-loader-longlist' => $currenciesLong,
    'currency-loader-default-argument-is-shortlist' => CurrencyLoader::currencies(),
    // The helpers' own outputs, each through the helper function.
    'helper-country' => country('eg', false),
    'helper-country-hydrated' => country('EG')->getAttributes(),
    'helper-countries' => ['keys' => array_keys(countries()), 'eg' => countries()['eg']],
    'helper-countries-longlist' => ['keys' => array_keys(countries(true)), 'sg' => countries(true)['sg']],
    'helper-currencies' => currencies(),
    'helper-currencies-longlist' => currencies(true),
];
writeJson('loader.json', ['cases' => rows($loaderCases)]);

// ---------------------------------------------------------------------------
// 5. Getter sweeps: every no-argument getter on every country, from each of the three sources.
// ---------------------------------------------------------------------------
$getters = [
    'getName', 'getOfficialName', 'getNativeName', 'getNativeOfficialName', 'getNativeNames',
    'getDemonym', 'getCapital', 'getIsoAlpha2', 'getIsoAlpha3', 'getIsoNumeric', 'getCurrency',
    'getCurrencies', 'getTld', 'getTlds', 'getAltSpellings', 'getLanguage', 'getLanguages',
    'getTranslations', 'getTranslation', 'getGeodata', 'getContinent', 'usesPostalCode',
    'getLatitude', 'getLongitude', 'getLatitudeDesc', 'getLongitudeDesc', 'getMaxLatitude',
    'getMaxLongitude', 'getMinLatitude', 'getMinLongitude', 'getArea', 'getRegion', 'getSubregion',
    'getWorldRegion', 'getRegionCode', 'getSubregionCode', 'isLandlocked', 'getBorders',
    'isIndependent', 'getCallingCode', 'getCallingCodes', 'getNationalPrefix',
    'getNationalNumberLength', 'getNationalNumberLengths', 'getNationalDestinationCodeLength',
    'getnationaldestinationcodelengths', 'getInternationalPrefix', 'getExtra', 'getGeonameid',
    'getEdgar', 'getItu', 'getMarc', 'getWmo', 'getDs', 'getFifa', 'getFips', 'getGaul', 'getIoc',
    'getCowc', 'getCown', 'getFao', 'getImf', 'getAr5', 'getAddressFormat', 'isEuMember',
    'getDataProtection', 'getVatRates', 'getEmoji', 'getGeoJson', 'getFlag', 'getDivisions',
    'getTimezones', 'getLocales',
];

/**
 * Call one getter. A `TypeError` is the only failure the oracle records: the upstream data holds a
 * few mistyped values. Any other failure stops the run: it isn't a result.
 */
function sweep(Country $country, string $getter): array
{
    try {
        $value = $country->{$getter}();
    } catch (TypeError $e) {
        return ['ok' => false, 'error' => 'TypeError', 'message' => $e->getMessage()];
    }
    // Flags and GeoJSON are whole files; the sweep carries their digest and resources.json the hash.
    if (in_array($getter, ['getFlag', 'getGeoJson'], true)) {
        return ['ok' => true, 'sha256' => hash('sha256', $value), 'bytes' => strlen($value)];
    }

    return ['ok' => true, 'value' => $value];
}

$sweepRow = fn (string $source, string $code, Country $country) => [
    'id' => "getters-{$source}:{$code}",
    'code' => $code,
    'getters' => array_combine($getters, array_map(fn ($getter) => sweep($country, $getter), $getters)),
];

writeJsonl('getters_country.jsonl', array_map(
    fn ($code) => $sweepRow('country', $code, CountryLoader::country($code)),
    $codes
));

$longlistHydrated = CountryLoader::countries(true, true);
writeJsonl('getters_longlist.jsonl', array_map(
    fn ($code) => $sweepRow('longlist', $code, $longlistHydrated[$code]),
    $codes
));

$shortlistHydrated = CountryLoader::countries(false, true);
writeJsonl('getters_shortlist.jsonl', array_map(
    fn ($code) => $sweepRow('shortlist', $code, $shortlistHydrated[$code]),
    array_keys($shortlist)
));

// ---------------------------------------------------------------------------
// 6. CountryLoader::where() over the longlist: every operator, wildcards and the type edges.
// ---------------------------------------------------------------------------
$eg = $longlist['eg'];
// Belgium's geography in another key order, with two values changed: PHP walks the first array's
// keys, so this is both greater and less than Belgium's own geography.
$reorderedGeo = array_reverse($longlist['be']['geo'], true);
$reorderedGeo['region'] = 'Z';
$reorderedGeo['subregion'] = 'A';
$whereSpecs = [
    'two-arg-region-africa' => ['geo.region', 'Africa'],
    'eq-name-common' => ['name.common', '=', 'Egypt'],
    'loose-eq-numeric-string-4' => ['iso_3166_1_numeric', '==', '4'],
    'strict-eq-numeric-string-004' => ['iso_3166_1_numeric', '===', '004'],
    'neq-eu-member-true' => ['extra.eu_member', '!=', true],
    'diamond-region-europe' => ['geo.region', '<>', 'Europe'],
    'strict-neq-eu-member-null' => ['extra.eu_member', '!==', null],
    'lt-area-10' => ['geo.area', '<', 10],
    'lte-area-1' => ['geo.area', '<=', 1],
    'gt-area-numeric-string' => ['geo.area', '>', '12345678'],
    'gte-area-10000000' => ['geo.area', '>=', 10000000],
    'lt-area-non-numeric-string' => ['geo.area', '<', '10x'],
    'unknown-operator-falls-back-to-equality' => ['iso_3166_1_alpha2', '~=', 'EG'],
    'eq-null-against-true' => ['extra.eu_member', '=', true],
    'eq-false-matches-null-and-false' => ['extra.eu_member', '=', false],
    'strict-eq-false' => ['extra.eu_member', '===', false],
    'strict-eq-null' => ['extra.eu_member', '===', null],
    'eq-empty-string-matches-null-and-empty' => ['capital', '=', ''],
    'strict-eq-empty-capital' => ['capital', '===', ''],
    'eq-zero-matches-null-zero-and-false' => ['extra.edgar', '=', 0],
    'strict-eq-edgar-zero' => ['extra.edgar', '===', 0],
    'eq-missing-key-default-null' => ['nonexistent.key', '=', null],
    'strict-eq-missing-key' => ['nonexistent.key', '===', null],
    'neq-missing-key' => ['nonexistent.key', '!=', null],
    'eq-whole-geo-of-egypt' => ['geo', '==', $eg['geo']],
    'lte-whole-geo-of-egypt' => ['geo', '<=', $eg['geo']],
    'gte-whole-geo-of-egypt' => ['geo', '>=', $eg['geo']],
    'gt-whole-geo-reordered' => ['geo', '>', $reorderedGeo],
    'lt-whole-geo-reordered' => ['geo', '<', $reorderedGeo],
    'eq-whole-name-of-egypt-strict' => ['name', '===', $eg['name']],
    'eq-borders-list' => ['geo.borders', '=', ['ISR', 'LBY', 'SDN']],
    'strict-eq-borders-list' => ['geo.borders', '===', ['ISR', 'LBY', 'SDN']],
    'lt-borders-list' => ['geo.borders', '<', ['ISR', 'LBY', 'SDN']],
    'lt-borders-shorter-list' => ['geo.borders', '<', ['ISR', 'LBY']],
    'strict-eq-list-index' => ['tld.0', '===', '.eg'],
    'leading-zero-index-is-not-a-key' => ['tld.00', '===', '.eg'],
    'strict-eq-empty-list' => ['tld', '===', []],
    'eq-currency-code-through-wildcard' => ['currency.*.iso_4217_code', '=', ['EGP']],
    'wildcard-at-end' => ['tld.*', '=', ['.eg', '.مصر']],
    'gt-currency-numeric-through-wildcard' => ['currency.*.iso_4217_numeric', '>', 800],
    'eq-native-common-through-wildcard' => ['name.native.*.common', '=', ['مصر']],
    'nested-wildcard-collapses' => ['name.native.*.*', '=', ['مصر', 'جمهورية مصر العربية']],
    'wildcard-on-continent-values' => ['geo.continent.*', '=', ['Africa']],
    'wildcard-mid-path-then-key' => ['geo.continent.*.x', '=', 'nope'],
    'wildcard-on-scalar-returns-null' => ['capital.*', '=', null],
    'wildcard-on-null-returns-null' => ['extra.eu_member.*', '=', null],
    'wildcard-numeric-list' => ['dialling.national_number_lengths.*', '=', [9]],
    'segment-array-key' => [['geo', 'region'], '=', 'Oceania'],
    // PHP's array_shift loop stops at null, leaving the value at geo.region.
    'segment-array-stops-at-null' => [['geo', 'region', null, 'unused'], '=', 'Oceania'],
    'segment-array-with-wildcard' => [['currency', '*', 'iso_4217_code'], '=', ['EUR']],
    'segment-array-does-not-split' => [['currency', 'EUR.iso_4217_code'], '=', null],
    'null-key-compares-whole-record' => [null, '===', $eg],
    'empty-key' => ['', '=', null],
    'double-dot-key' => ['geo..region', '=', 'nope'],
    'eq-boolean-field-true' => ['geo.landlocked', '=', true],
    'strict-eq-boolean-field-false' => ['geo.landlocked', '===', false],
    'eq-float-area' => ['geo.area', '==', 0.44],
    'eq-string-area' => ['geo.area', '==', '0.44'],
    'eq-international-prefix-string' => ['dialling.international_prefix', '==', '00'],
    'lt-national-prefix-as-strings' => ['dialling.national_prefix', '<', '1'],
    'eq-emoji' => ['extra.emoji', '===', '🇪🇬'],
    // PHP's json_decode() makes a list of an object whose keys are 0, 1, ...
    'strict-eq-calling-code-list-from-json-object' => ['dialling.calling_code', '===', json_decode('{"0":"20"}', true)],
    'eq-borders-list-from-json-object' => ['geo.borders', '==', json_decode('{"0":"ISR","1":"LBY","2":"SDN"}', true)],
    // Twenty integer digits mark an overflow before PHP reads the exponent, so this is not 20.
    'eq-numeric-with-overflowing-exponent' => ['iso_3166_1_numeric', '==', '20000000000000000000e-18'],
    'eq-numeric-string-020' => ['iso_3166_1_numeric', '==', '020'],
    'eq-international-prefix-zero-point' => ['dialling.international_prefix', '==', '0.'],
];
$whereCases = [];
foreach ($whereSpecs as $id => $args) {
    $whereCases["where-{$id}"] = ['args' => $args, 'codes' => array_keys(CountryLoader::where(...$args))];
}
// `where` always filters the longlist, even for a country whose own file differs from it.
$whereCases['where-filters-the-longlist'] = [
    'args' => ['extra.vat_rates.reduced', '===', [6]],
    'codes' => array_keys(CountryLoader::where('extra.vat_rates.reduced', '===', [6])),
    'includes-nl-whose-own-file-says-9' => (CountryLoader::where('extra.vat_rates.reduced', '===', [6])['nl'] ?? null) === $longlist['nl'],
];
writeJson('where.json', ['cases' => rows($whereCases)]);

// ---------------------------------------------------------------------------
// 7. CountryLoader::get(), pluck() and collapse() through reflection: the dot and wildcard rules.
// ---------------------------------------------------------------------------
$get = new ReflectionMethod(CountryLoader::class, 'get');
$target = [
    'a' => [['b' => 1], ['b' => 2]],
    'c' => 'x',
    'd' => 5,
    'e' => null,
    '' => 'empty-key',
    '0' => 'zero-key',
    'list' => ['p', 'q'],
    'deep' => ['*' => 'star-key', 'u' => ['v' => ['w' => 9]]],
    'mixed' => ['s' => [1], 't' => [2], 'u' => 3, 'v' => null],
];
$getKeys = [
    null, '', 'a', 'a.0.b', 'a.00.b', 'a.*.b', 'a.*', '*', '*.b', 'c.*', 'e', 'e.x', 'list.0', 'list.1',
    'list.2', 'list.00', 'list.*', 'list.*.*', 'deep.*.u.v.w', 'deep.*.*.w', 'mixed.*.*', 'mixed.*.*.*',
    '*.x', 'nonexistent', 'd', 'd.x', '0', ['a', 0, 'b'], ['a', '*', 'b'], [], ['*'], ['*', '*'],
    ['mixed', '*', '*'],
];
$getCases = [];
foreach ($getKeys as $n => $key) {
    $getCases["loader-get-{$n}"] = [
        'key' => $key,
        'value' => $get->invoke(null, $target, $key),
        'with-default' => $get->invoke(null, $target, $key, 'DEFAULT'),
    ];
}
writeJson('loader_get.json', ['target' => $target, 'cases' => rows($getCases)]);

// ---------------------------------------------------------------------------
// 8. PHP's comparison operators, as CountryLoader::operatorForWhere() applies them.
// ---------------------------------------------------------------------------
$operatorForWhere = new ReflectionMethod(CountryLoader::class, 'operatorForWhere');
$matrixValues = [
    null, false, true, 0, 1, -1, 2, 7, 0.0, -0.0, 1.0, 2.02, -1.5, 0.1 + 0.2, 1.0E+20,
    PHP_INT_MAX, PHP_INT_MIN, 9007199254740993, '', '0', '1', '00', '0.0', '-0', '1.', '.5', ' 1', '1 ',
    '1e3', '1000', '+1', '0.30000000000000004', '9223372036854775808', '1e400', 'abc', '!abc', '1abc',
    '1,5', '0x1A', ' ', "\t9", '9.', '10', '9x',
    [], [1], [1, 2], [2, 1], [0], [null], [''], ['0'], [false], [true], [[]], [[1], [2]],
    ['a' => 1], ['a' => 1, 'b' => 2], ['b' => 2, 'a' => 1], ['a' => [1]], ['a' => null], ['0' => 5],
    // Arrays PHP walks in the first operand's key order, so `<` and `>` can both be true.
    ['a' => 'q', 'b' => 'z', 'c' => 'y'], ['c' => 'x', 'b' => 'w', 'a' => 'r'],
    ['a' => 'A', 'b' => 'B'], ['b' => 'A', 'a' => 'C'],
    ['a' => 1, 'b' => 2, 'c' => 3], ['c' => 3, 'b' => 2, 'a' => 1],
    // Int keys that don't start at 0 stay an object in JSON, with their order.
    ['1' => 'b', '0' => 'a'], ['2' => 1],
    // Floats an int loses precision against: PHP compares an int with a float as a float.
    9007199254740992.0, (float) PHP_INT_MAX, 4503599627370496.0, -(2.0 ** 63),
    // Integers beyond PHP's range that one double can't tell apart, an integer at the range's
    // edge as a string, and two infinities: PHP compares some of these as strings.
    '9223372036854775807', '9223372036854775809', '-9223372036854775809',
    '10000000000000000000', '9999999999999999999', '1e500',
    // PHP marks the overflow after twenty integer digits, before it reads a fraction or an
    // exponent, and its nineteen-digit check reads on into a trailing whitespace.
    '20000000000000000000e-18', '-9223372036854775808', '-9223372036854775808 ', '12345678901234567890.5',
    // A point after zeros only is a fraction: these are numeric and equal zero.
    '0.', '-0.', '00.e2',
    // Number-to-text comparison uses PHP's spelling of scientific exponents.
    1.0E-5, 1.0E+21, '1.0E-1x', '1.0E+21x', '1.0E+2x',
];
$operators = ['=', '==', '!=', '<>', '<', '>', '<=', '>=', '===', '!==', 'unknown'];
$matrix = [];
foreach ($matrixValues as $i => $a) {
    foreach ($matrixValues as $j => $b) {
        $results = [];
        foreach ($operators as $operator) {
            $closure = $operatorForWhere->invoke(null, null, $operator, $b);
            $results[$operator] = $closure($a);
        }
        $matrix[] = ['id' => "compare:{$i}:{$j}", 'a' => $a, 'b' => $b, 'results' => $results];
    }
}
writeJsonl('comparison.jsonl', $matrix);

// ---------------------------------------------------------------------------
// 9. Country: construction, attribute access, by-code lookups, translations, divisions, lists.
// ---------------------------------------------------------------------------
$egypt = CountryLoader::country('eg', false);
$country = ['construct' => [], 'attributes' => [], 'by_code' => [], 'translations' => [], 'divisions' => [], 'runtime_lists' => []];

$mandatory = [
    'name' => fn (&$a) => $a['name']['common'] = '',
    'official-name' => fn (&$a) => $a['name']['official'] = '',
    'native-name' => fn (&$a) => $a['name']['native'] = [],
    'native-official-name' => fn (&$a) => $a['name']['native'] = ['ara' => ['common' => 'مصر', 'official' => '']],
    'iso-alpha2' => fn (&$a) => $a['iso_3166_1_alpha2'] = '0',
    'iso-alpha3' => function (&$a): void { unset($a['iso_3166_1_alpha3']); },
];
$constructInputs = [];
foreach ($mandatory as $name => $break) {
    $attributes = $egypt;
    $break($attributes);
    $constructInputs["construct-missing-{$name}"] = $attributes;
}
$constructInputs += [
    'construct-valid' => $egypt,
    'construct-empty-attributes' => [],
    'construct-shortlist-shape' => $shortlist['eg'],
    'construct-shortlist-shape-without-native-name' => array_diff_key($shortlist['eg'], ['native_name' => 1]),
    'construct-name-without-common-key' => array_merge($egypt, ['name' => ['official' => 'Something']]),
    'construct-from-the-longlist-record' => $longlist['eg'],
];
foreach ($constructInputs as $id => $attributes) {
    $country['construct'][] = ['id' => $id, 'attributes' => $attributes, 'result' => outcome(fn () => new Country($attributes), mayFail: true)];
}

$subject = new Country($egypt);
$attributeCases = [
    'get-null-returns-all-attributes' => $subject->get(null) === $egypt,
    'get-attributes' => $subject->getAttributes() === $egypt,
];
foreach ([
    'capital', 'geo.continent', 'nope', 'geo.nope.deep', 'capital.foo', 'extra.eu_member',
    'geo.borders.0', 'geo.borders.1', 'geo.borders.2', 'geo.borders.3', 'geo.borders.00', 'tld.0',
    'currency.EGP.iso_4217_numeric', 'currency.egp.iso_4217_numeric', 'name.native.ara.common', '',
] as $key) {
    $attributeCases["get:{$key}"] = ['value' => $subject->get($key), 'with-default' => $subject->get($key, 'DEFAULT')];
}
$subject->set('a.b', 'literal_dotted');
$subject->set('null_key', null);
$subject->set('capital', 'New Capital');
$attributeCases['set-literal-dotted-key'] = [$subject->get('a.b'), array_key_exists('a.b', $subject->getAttributes())];
$attributeCases['set-null-then-get-uses-default'] = [$subject->get('null_key'), $subject->get('null_key', 'DEFAULT')];
$attributeCases['set-overwrites-and-getters-follow'] = [$subject->get('capital'), $subject->getCapital()];
$attributeCases['set-returns-the-same-instance'] = $subject->set('k', 1) === $subject;
$subject->setAttributes(['foo' => 'bar']);
$attributeCases['set-attributes-replaces-without-validation'] = [
    $subject->getAttributes(), $subject->get('foo'), $subject->get('capital'), $subject->getCapital(),
];
$country['attributes'] = array_map(
    fn ($id, $value) => ['id' => "country-{$id}", 'value' => $value],
    array_keys($attributeCases),
    $attributeCases
);

$egCountry = CountryLoader::country('eg');
$ch = CountryLoader::country('ch');
$us = CountryLoader::country('us');
$aq = CountryLoader::country('aq');
$short = new Country($shortlist['eg']);

/** A fresh instance of a country, with attributes changed the way an application would. */
$modified = function (string $code, array $attributes): Country {
    $instance = CountryLoader::country($code);
    foreach ($attributes as $key => $value) {
        $instance->set($key, $value);
    }

    return $instance;
};
$twoCurrencies = $modified('eg', ['currency' => [
    'EUR' => ['iso_4217_code' => 'EUR'],
    'USD' => ['iso_4217_code' => 'USD'],
]]);
$literalNative = $modified('be', ['name.native.eng.common' => 'literal-native']);
$literalOfficial = $modified('be', ['name.native.deu.official' => 'literal-official']);
$literalLanguage = $modified('be', ['languages.nld' => 'LITERAL-DUTCH']);
$literalLanguageOtherCase = $modified('be', ['languages.NLD' => 'UPPER-LITERAL']);
$literalCurrency = $modified('eg', ['currency.USD' => ['iso_4217_code' => 'USD', 'literal' => true]]);
$literalCurrencyOtherCase = $modified('eg', ['currency.usd' => ['lower-case-literal']]);
$finalSigma = $modified('be', ['languages' => ['fra' => 'fallback', 'ας' => 'final sigma', 'σ' => 'medial sigma', 'οδος' => 'street']]);
$tldMap = $modified('be', ['tld' => ['first' => '.test']]);
$dottedLanguage = $modified('be', ['languages' => ['first' => 'fallback', 'alt' => ['name' => 'path'], 'alt.name' => 'literal']]);
$dottedLanguageInt = $modified('be', ['languages' => ['eng' => ['x' => 1], 'eng.x' => 'flat']]);
$dottedLanguageScalar = $modified('be', ['languages' => ['eng' => 'plain', 'eng.x' => 'flat']]);
$dottedLanguageTopLiteral = $modified('be', [
    'languages' => ['first' => 'fallback', 'alt' => ['name' => 'path'], 'alt.name' => 'literal'],
    'languages.alt.name' => 'top-literal',
]);
$dottedNative = $modified('be', ['name.native' => [
    'deu' => ['common' => ['deep' => 'nested'], 'deu.common' => 'flat'],
    'deu.common' => 'literal',
]]);
$dottedCurrency = $modified('eg', ['currency' => ['EGP' => ['iso_4217_code' => 'EGP', 'EGP.x' => 'flat'], 'EGP.x' => 'other']]);
$dottedCurrencyArray = $modified('eg', ['currency' => ['EGP' => ['iso_4217_code' => ['deep' => 'd']]]]);
$callingCodeIntFirst = $modified('be', ['dialling.calling_code' => [123], 'calling_code' => ['flat']]);
$callingCodeFalsyFirst = $modified('be', ['dialling.calling_code' => ['0'], 'calling_code' => ['flat']]);
$callingCodeNullDialling = $modified('be', ['dialling.calling_code' => null]);
$callingCodeStringFlat = $modified('be', ['dialling.calling_code' => [], 'calling_code' => '20']);
$callingCodeBoolFirst = $modified('be', ['dialling.calling_code' => [true]]);
// A null on the way falls through `??` or `?:`, as a missing key does.
$nullNativeField = $modified('be', ['name.native.deu.common' => null]);
$nullLiteralLanguage = $modified('be', ['languages.fra' => null]);
$nullFirstLanguage = $modified('be', ['languages' => ['fra' => null] + CountryLoader::country('be', false)['languages']]);
$literalLanguageKey = new Country(['languages.ara' => 'literal'] + CountryLoader::country('eg', false));
$byCode = [
    'native-name-eg-ara' => fn () => $egCountry->getNativeName('ara'),
    'native-name-eg-upper' => fn () => $egCountry->getNativeName('ARA'),
    'native-name-ch-deu' => fn () => $ch->getNativeName('deu'),
    'native-name-ch-upper' => fn () => $ch->getNativeName('DEU'),
    'native-name-ch-unknown-falls-back-to-first' => fn () => $ch->getNativeName('zzz'),
    'native-name-ch-none' => fn () => $ch->getNativeName(),
    'native-name-shortlist-shape' => fn () => [$short->getNativeName(), $short->getNativeName('deu')],
    'native-official-name-ch-fra' => fn () => $ch->getNativeOfficialName('fra'),
    'native-official-name-ch-upper' => fn () => $ch->getNativeOfficialName('FRA'),
    'native-official-name-ch-unknown' => fn () => $ch->getNativeOfficialName('zzz'),
    'native-official-name-shortlist-shape' => fn () => $short->getNativeOfficialName(),
    'language-ch-fra' => fn () => $ch->getLanguage('fra'),
    'language-ch-upper' => fn () => $ch->getLanguage('FRA'),
    'language-ch-unknown-falls-back-to-first' => fn () => $ch->getLanguage('zzz'),
    'language-us-upper' => fn () => $us->getLanguage('ENG'),
    'language-aq-has-none' => fn () => [$aq->getLanguage(), $aq->getLanguage('eng')],
    'language-shortlist-shape' => fn () => $short->getLanguage(),
    'currency-eg-lower' => fn () => $egCountry->getCurrency('egp'),
    'currency-eg-upper' => fn () => $egCountry->getCurrency('EGP'),
    'currency-eg-unknown-falls-back-to-first' => fn () => $egCountry->getCurrency('zzz'),
    'currency-aq-has-none' => fn () => [$aq->getCurrency(), $aq->getCurrency('ZZZ')],
    'currency-shortlist-shape' => fn () => $short->getCurrency(),
    'calling-code-shortlist-shape' => fn () => [$short->getCallingCode(), (new Country($shortlist['aq']))->getCallingCode()],
    // A record with two currencies tells the named lookup from the fallback to the first currency.
    'currency-named-second-of-two' => fn () => [
        $twoCurrencies->getCurrency('usd'), $twoCurrencies->getCurrency('EUR'), $twoCurrencies->getCurrency('chf'),
        $twoCurrencies->getCurrency(), $twoCurrencies->getCurrency('zzz'),
    ],
    // Country::get() finds a literal top-level key before it walks the dotted path.
    'native-name-literal-dotted-key' => fn () => [
        $literalNative->getNativeName('ENG'), $literalNative->getNativeName('deu'), $literalNative->getNativeName(),
    ],
    'native-official-name-literal-dotted-key' => fn () => [
        $literalOfficial->getNativeOfficialName('DEU'), $literalOfficial->getNativeOfficialName('fra'),
    ],
    'language-literal-dotted-key' => fn () => [
        $literalLanguage->getLanguage('NLD'), $literalLanguage->getLanguage('fra'), $literalLanguage->getLanguage('ENG'),
    ],
    'language-literal-dotted-key-other-case' => fn () => $literalLanguageOtherCase->getLanguage('nld'),
    'currency-literal-dotted-key' => fn () => $literalCurrency->getCurrency('usd'),
    'currency-literal-dotted-key-other-case' => fn () => $literalCurrencyOtherCase->getCurrency('usd'),
    // PHP's mb_strtolower keeps a word's final sigma.
    'language-final-sigma' => fn () => [
        $finalSigma->getLanguage('ΑΣ'), $finalSigma->getLanguage('Σ'), $finalSigma->getLanguage('ΟΔΟΣ'), $finalSigma->getLanguage('σ'),
    ],
    // A list getter on a map the application set itself: PHP returns the map.
    'tld-on-a-map' => fn () => [$tldMap->getTld(), $tldMap->getTlds()],
    // PHP interpolates the code into a dotted path, so a code with dots in it walks on.
    'language-dotted-code' => fn () => [
        $dottedLanguage->getLanguage('ALT.NAME'), $dottedLanguageTopLiteral->getLanguage('ALT.NAME'),
        $dottedLanguageScalar->getLanguage('ENG.X'),
    ],
    'language-dotted-code-int' => fn () => $dottedLanguageInt->getLanguage('ENG.X'),
    'native-name-dotted-code' => fn () => $dottedNative->getNativeName('DEU.COMMON'),
    'currency-dotted-code' => fn () => [
        $dottedCurrency->getCurrency('EGP.X'), $dottedCurrencyArray->getCurrency('EGP.ISO_4217_CODE'),
    ],
    // `current(get('dialling.calling_code', [])) ?: ...`: a truthy value of another type throws.
    'calling-code-truthy-int-first' => fn () => $callingCodeIntFirst->getCallingCode(),
    'calling-code-falsy-first' => fn () => $callingCodeFalsyFirst->getCallingCode(),
    'calling-code-null-dialling' => fn () => $callingCodeNullDialling->getCallingCode(),
    'calling-code-string-flat' => fn () => $callingCodeStringFlat->getCallingCode(),
    'calling-code-bool-first' => fn () => $callingCodeBoolFirst->getCallingCode(),
    'native-name-null-field' => fn () => [$nullNativeField->getNativeName('DEU'), $nullNativeField->getNativeName('deu')],
    'language-null-literal' => fn () => $nullLiteralLanguage->getLanguage('FRA'),
    'language-null-first' => fn () => [$nullFirstLanguage->getLanguage('fra'), $nullFirstLanguage->getLanguage()],
    // A literal dotted key next to the map: `get()` finds it first, and so does getLanguage().
    'language-literal-key-beside-the-map' => fn () => [
        $literalLanguageKey->get('languages.ara'),
        $literalLanguageKey->getLanguage('ara'),
        $literalLanguageKey->getLanguage('ARA'),
        $literalLanguageKey->getLanguage('deu'),
    ],
];
foreach ($byCode as $id => $call) {
    $country['by_code'][] = ['id' => "country-{$id}", 'result' => outcome($call, mayFail: true)];
}

// Every language of the merged translations, asked for by name. An array can't keep an integer key
// as a string, so the languages name an object, as the application would pass them.
$askForAll = static function (Country $instance): object {
    $named = new stdClass();
    foreach (array_keys($instance->getTranslations()) as $language) {
        $named->{(string) $language} = $instance->getTranslation($language);
    }

    return $named;
};
foreach (['eg', 'ch', 'bq', 'sh', 'us', 'aq'] as $code) {
    $instance = CountryLoader::country($code);
    $all = $instance->getTranslations();
    $country['translations'][] = [
        'id' => "country-translations-{$code}",
        'all' => $all,
        // Every language, asked for by name.
        'named' => $askForAll($instance),
        'eng' => $instance->getTranslation('eng'),
        'ENG' => $instance->getTranslation('ENG'),
        'none' => $instance->getTranslation(),
        'unknown' => $instance->getTranslation('zzz'),
    ];
}

// A native name an application set overrides the package's own translation, whatever its shape.
$nativeScalar = $modified('aq', ['name.native' => ['fra' => 'oops']]);
$nativeList = $modified('aq', ['name.native' => ['fra' => ['test']]]);
$nativeNull = $modified('aq', ['name.native' => ['fra' => null]]);
$nativeNumericKey = $modified('aq', ['name.native' => ['10' => ['common' => 'ten', 'official' => 'ten']]]);
$nativeIntegerKeys = $modified('aq', ['name.native' => ['20' => ['common' => 'twenty'], '10' => ['common' => 'ten'], '-2' => ['common' => 'minus two']]]);
$nativeEdgeIntegerKeys = $modified('aq', ['name.native' => ['9223372036854775808' => ['common' => 'over'], '-9223372036854775808' => ['common' => 'under'], '05' => ['common' => 'padded'], '20' => ['common' => 'twenty']]]);
$nativeOverflowIntegerKeys = $modified('aq', ['name.native' => ['9223372036854775809' => ['common' => 'higher'], '9223372036854775808' => ['common' => 'lower']]]);
// Keys that make PHP's comparison circular: " 10" is a number next to "0" and a text next to "!".
$nativeCircularKeys = $modified('aq', ['name.native' => [' 10' => ['common' => 'spaced ten'], '!' => ['common' => 'bang'], '10' => ['common' => 'ten']]]);
// "0." is a numeric string that equals zero: it sorts first, before "0.1".
$nativeDecimalZeroKeys = $modified('aq', ['name.native' => ['+0.1' => ['common' => 'plus tenth'], '0.' => ['common' => 'zero point']]]);
$nativeTiedOverflowKeys = $modified('eg', ['name.native' => ['9223372036854775809' => ['common' => '9223372036854775809'], '9223372036854775808.0' => ['common' => '9223372036854775808.0'], '9223372036854775808' => ['common' => '9223372036854775808']]]);
$nativeTwoLists = $modified('aq', ['name.native' => [['common' => 'first'], ['common' => 'second']]]);
$nativeNamesScalar = $modified('aq', ['name.native' => 'oops']);
$nativeNamesFalsy = $modified('aq', ['name.native' => '0']);
// ksort() with its default flags ranks numbers by value, integer keys and numeric strings alike,
// then the other keys as text. The eleven integer keys number the first eleven, `10` included.
$nativeSortOrder = $modified('aq', ['name.native' => array_reduce(
    ['20', '11', '9', '8', '7', '6', '5', '4', '3', '2', '10', '-0', '1.5', '1e3', '05'],
    fn (array $natives, string $key) => $natives + [$key => ['common' => "key {$key}"]],
    []
)]);
$country['translations_after_set'] = [
    ['id' => 'country-translation-native-scalar', 'result' => outcome(
        fn () => [$nativeScalar->getTranslation('fra'), $nativeScalar->getTranslation('deu')],
        mayFail: true
    )],
    ['id' => 'country-translation-native-list', 'result' => outcome(
        fn () => [$nativeList->getTranslation('fra'), $nativeList->getTranslations()['fra']],
        mayFail: true
    )],
    ['id' => 'country-translation-native-null', 'result' => outcome(fn () => $nativeNull->getTranslation('fra'), mayFail: true)],
    ['id' => 'country-translations-numeric-native-key', 'result' => outcome(fn () => $nativeNumericKey->getTranslations(), mayFail: true)],
    // A native name with an integer key: array_merge() numbers the integer keys from 0, in order of
    // appearance, whatever came before them; a key beyond PHP's integer range stays a string.
    ['id' => 'country-translations-integer-native-keys', 'result' => outcome(fn () => [
        'all' => $nativeIntegerKeys->getTranslations(),
        'named' => $askForAll($nativeIntegerKeys),
        'none' => $nativeIntegerKeys->getTranslation(),
        'minus_two' => $nativeIntegerKeys->getTranslation('-2'),
    ], mayFail: true)],
    ['id' => 'country-translations-integer-key-limits', 'result' => outcome(fn () => [
        'all' => $nativeEdgeIntegerKeys->getTranslations(),
        'named' => $askForAll($nativeEdgeIntegerKeys),
        'none' => $nativeEdgeIntegerKeys->getTranslation(),
    ], mayFail: true)],
    ['id' => 'country-translations-native-list-of-lists', 'result' => outcome(fn () => [
        'all' => $nativeTwoLists->getTranslations(),
        'named' => $askForAll($nativeTwoLists),
        'none' => $nativeTwoLists->getTranslation(),
    ], mayFail: true)],
    ['id' => 'country-translation-native-names-scalar', 'result' => outcome(
        fn () => [$nativeNamesScalar->getTranslation('deu'), $nativeNamesFalsy->getTranslation('deu')],
        mayFail: true
    )],
    ['id' => 'country-translations-sort-order', 'result' => outcome(fn () => [
        'all' => $nativeSortOrder->getTranslations(),
        'none' => $nativeSortOrder->getTranslation(),
    ], mayFail: true)],
    ['id' => 'country-translations-overflow-integer-keys', 'result' => outcome(fn () => [
        'all' => $nativeOverflowIntegerKeys->getTranslations(),
        'named' => $askForAll($nativeOverflowIntegerKeys),
        'none' => $nativeOverflowIntegerKeys->getTranslation(),
    ], mayFail: true)],
    // PHP's order here comes from its sort of a circular comparison. The port has the same
    // entries, and answers every name the same; only which one comes first may differ.
    ['id' => 'country-translations-circular-keys', 'result' => outcome(fn () => [
        'all' => $nativeCircularKeys->getTranslations(),
        'named' => $askForAll($nativeCircularKeys),
    ], mayFail: true)],
    ['id' => 'country-translations-decimal-zero-key', 'result' => outcome(fn () => [
        'all' => $nativeDecimalZeroKeys->getTranslations(),
        'named' => $askForAll($nativeDecimalZeroKeys),
        'none' => $nativeDecimalZeroKeys->getTranslation(),
    ], mayFail: true)],
    // Two integers beyond PHP's range tie with their decimal form but not with each other: PHP's
    // order here comes from its sort of a comparison without a consistent order. As above.
    ['id' => 'country-translations-tied-overflow-keys', 'result' => outcome(fn () => [
        'all' => $nativeTiedOverflowKeys->getTranslations(),
        'named' => $askForAll($nativeTiedOverflowKeys),
    ], mayFail: true)],
];

foreach (['eg', 'is', 'pa', 'ph', 'tm', 'uy', 'aq'] as $code) {
    $instance = CountryLoader::country($code);
    $divisions = $instance->getDivisions();
    $keys = is_array($divisions) ? array_keys($divisions) : [];
    $firstKey = $keys[0] ?? null;
    $country['divisions'][] = [
        'id' => "country-divisions-{$code}",
        'keys' => $keys,
        'null-name-keys' => is_array($divisions)
            ? array_keys(array_filter($divisions, fn ($d) => is_array($d) && array_key_exists('name', $d) && $d['name'] === null))
            : null,
        'first' => $firstKey === null ? null : $divisions[$firstKey],
        'index-0' => is_array($divisions) ? ($divisions[0] ?? null) : null,
        'missing' => $instance->getDivision('NOPE'),
        'lowercase-first-key' => $firstKey === null ? null : $instance->getDivision(mb_strtolower((string) $firstKey)),
    ];
}

foreach ([
    'valid' => 'EG', 'unknown' => 'ZZ', 'empty' => '', 'zero-string' => '0', 'one-letter' => 'e',
    'three-letters' => 'egy', 'lowercase' => 'eg', 'mixed-case' => 'Eg', 'multibyte' => "\u{C9}G",
    'digits' => '12', 'letter-and-digit' => 'E1', 'with-space' => 'E ',
    // ICU also has locales for UN M49 regions, and getLocales() compares the attribute with those.
    'm49-world' => '001', 'm49-europe' => '150', 'm49-latin-america' => '419', 'm49-unknown' => '999',
] as $name => $code) {
    $instance = new Country($egypt);
    $instance->set('iso_3166_1_alpha2', $code);
    $country['runtime_lists'][] = [
        'id' => "country-runtime-{$name}",
        'code' => $code,
        'timezones' => outcome(fn () => $instance->getTimezones(), mayFail: true),
        'locales' => outcome(fn () => $instance->getLocales(), mayFail: true),
        'flag' => $instance->getFlag() === null ? null : hash('sha256', $instance->getFlag()),
        'geojson' => $instance->getGeoJson() === null ? null : hash('sha256', $instance->getGeoJson()),
        'divisions' => $instance->getDivisions() === null ? null : count($instance->getDivisions()),
    ];
}
writeJson('country.json', $country);

// ---------------------------------------------------------------------------
// 10. Design vector: the environment's full timezone and locale lists.
// ---------------------------------------------------------------------------
$allZones = [];
foreach (DateTimeZone::listIdentifiers() as $zone) {
    $location = (new DateTimeZone($zone))->getLocation();
    $allZones[] = [$zone, $location['country_code'] ?? ''];
}
$localesByRegion = [];
foreach (ResourceBundle::getLocales('') as $locale) {
    $localesByRegion[Locale::getRegion($locale)][] = $locale;
}
ksort($localesByRegion);
writeJson('timezones_locales.json', [
    'id' => 'timezone-locale-environment',
    'kind' => 'design',
    'all_zones' => $allZones,
    'all_locales' => ResourceBundle::getLocales(''),
    // What Country::getLocales() returns for every region ICU knows, by the region code.
    'locales_by_region' => $localesByRegion,
]);

// ---------------------------------------------------------------------------
// 11. The validation rules, through Laravel's real validator with the package provider booted.
// ---------------------------------------------------------------------------
/** Boot a bare Laravel application with the package provider, optionally with translated lines. */
function bootValidator(?array $lines): Illuminate\Validation\Factory
{
    $app = new Application(sys_get_temp_dir());
    $loader = new ArrayLoader();
    if ($lines !== null) {
        $loader->addMessages('en', 'validation', $lines);
    }
    $app->instance('translator', new Translator($loader, 'en'));
    $app->register(ValidationServiceProvider::class);
    $app->register(CountryServiceProvider::class);
    // What an application's bootstrapper does: forget the previous application's resolved facades.
    Facade::clearResolvedInstances();
    Facade::setFacadeApplication($app);
    $app->boot();

    return $app->make('validator');
}

$defaultFactory = bootValidator(null);
$translatedFactory = bootValidator([
    'invalid_country' => 'The :attribute is not a valid country.',
    'invalid_currency' => 'The :attribute is not a valid currency.',
]);
$validationInputs = [
    'lower' => 'us', 'upper' => 'US', 'mixed' => 'Eg', 'unknown' => 'xx', 'alpha3' => 'USA', 'one-letter' => 'u',
    'empty' => '', 'blank' => ' ', 'null' => null, 'integer' => 12, 'float' => 1.5, 'empty-list' => [],
    'list' => ['us'], 'list-of-letters' => ['u', 's'], 'true' => true, 'false' => false,
    'kelvin-sign' => "\u{212A}R", 'long-s' => "u\u{017F}d", 'capital-i-with-dot' => "\u{0130}T",
    'dotless-i' => "ıdr", 'trailing-space' => 'us ', 'leading-space' => ' us', 'flag-emoji' => "\u{1F1FA}\u{1F1F8}",
    'digit' => 'U1', 'hyphen' => 'US-', 'newline' => "US\n", 'combining-mark' => "US\u{0301}",
    // What Laravel treats as blank, the characters of PHP's trim(), and what only looks blank.
    'nul' => "\0", 'tab' => "\t", 'vertical-tab' => "\u{b}", 'form-feed' => "\u{c}", 'carriage-return' => "\r",
    'nbsp' => "\u{a0}", 'em-space' => "\u{2003}", 'ideographic-space' => "\u{3000}", 'zero-width-space' => "\u{200b}",
];
$validation = ['rules' => []];
foreach (['country', 'currency'] as $rule) {
    $cases = [];
    foreach ($validationInputs as $name => $value) {
        $default = $defaultFactory->make(['x' => $value], ['x' => $rule]);
        $translated = $translatedFactory->make(['x' => $value], ['x' => $rule]);
        $cases[] = [
            'id' => "validation-{$rule}-{$name}",
            'value' => $value,
            'passes' => $default->passes(),
            'messages' => $default->errors()->get('x'),
            'translated-messages' => $translated->passes() ? [] : $translated->errors()->get('x'),
        ];
    }
    $default = $defaultFactory->make([], ['x' => $rule]);
    $cases[] = [
        'id' => "validation-{$rule}-missing",
        'value' => null,
        'passes' => $default->passes(),
        'messages' => $default->errors()->get('x'),
        'translated-messages' => [],
    ];
    $validation['rules'][$rule] = $cases;
}
$validation['provider'] = [['id' => 'validation-registered-by-the-provider', 'value' => [
    'country' => $defaultFactory->make(['x' => 'be'], ['x' => 'country'])->passes(),
    'currency' => $defaultFactory->make(['x' => 'eur'], ['x' => 'currency'])->passes(),
]]];
$validation['implicit'] = [['id' => 'validation-rules-are-not-implicit', 'value' => [
    'blank-passes-without-required' => $defaultFactory->make(['x' => ' '], ['x' => 'country'])->passes(),
    'blank-fails-with-required' => ! $defaultFactory->make(['x' => ' '], ['x' => 'required|country'])->passes(),
    'missing-fails-with-required' => ! $defaultFactory->make([], ['x' => 'required|currency'])->passes(),
]]];
writeJson('validation.json', $validation);

// ---------------------------------------------------------------------------
// 12. The manifest, last: it records what was written.
// ---------------------------------------------------------------------------
$design = [];
$caseCount = 0;
// A file from an earlier run that this run didn't write is stale: it isn't a result of this oracle.
foreach (glob($outDir . '/*') as $path) {
    $name = basename($path);
    if (! in_array($name, [...$written, ...WITHOUT_CASES, 'manifest.json'], true)) {
        unlink($path);
    }
}

foreach ($written as $name) {
    if (in_array($name, WITHOUT_CASES, true)) {
        continue;
    }
    $text = file_get_contents("{$outDir}/{$name}");
    if (str_contains($text, '"kind": "design"')) {
        $design[] = $name;
        continue;
    }
    $caseCount += preg_match_all('/"id":/', $text);
}

$osTzdata = trim((string) @shell_exec("dpkg-query -W -f='\${Version}' tzdata 2>/dev/null"));
$packages = [];
foreach (['rinvex/countries', 'laravel/framework'] as $package) {
    $packages[$package] = InstalledVersions::getPrettyVersion($package);
}
writeJson('manifest.json', [
    'generator' => GENERATOR,
    'php' => PHP_VERSION,
    'packages' => $packages,
    'upstream_commit' => InstalledVersions::getReference('rinvex/countries'),
    'icu' => INTL_ICU_VERSION,
    'tzdata' => timezone_version_get(),
    'os_tzdata' => $osTzdata !== '' ? $osTzdata : null,
    'mbstring' => phpversion('mbstring'),
    'format_version' => FORMAT_VERSION,
    'cases' => $caseCount,
    'design' => $design,
]);

echo "Generated conformance fixtures in {$outDir} ({$caseCount} cases)\n";
