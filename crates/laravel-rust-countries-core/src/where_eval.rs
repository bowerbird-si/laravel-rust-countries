//! PHP's dot-notation lookup and comparison semantics, as `CountryLoader::where()` uses them.
//!
//! Mirrors `CountryLoader::get()`, `pluck()`, `collapse()` and `operatorForWhere()`. PHP 8's loose
//! comparison has rules of its own: a numeric string compares as a number, anything else as text.
//! They are implemented here and checked against `conformance/fixtures/comparison.jsonl`.

use std::borrow::Cow;
use std::cell::Cell;
use std::cmp::Ordering;

use serde_json::Value;

/// A comparison operator for [`crate::where_countries`].
///
/// Mirrors the operators `CountryLoader::operatorForWhere()` accepts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum WhereOp {
    /// `=` or `==`: equal after PHP's loose conversion.
    Eq,
    /// `!=` or `<>`.
    NotEq,
    /// `<`.
    Lt,
    /// `>`.
    Gt,
    /// `<=`.
    Lte,
    /// `>=`.
    Gte,
    /// `===`: equal and of the same type.
    StrictEq,
    /// `!==`.
    StrictNotEq,
}

impl From<&str> for WhereOp {
    fn from(operator: &str) -> Self {
        match operator {
            "!=" | "<>" => Self::NotEq,
            "<" => Self::Lt,
            ">" => Self::Gt,
            "<=" => Self::Lte,
            ">=" => Self::Gte,
            "===" => Self::StrictEq,
            "!==" => Self::StrictNotEq,
            // PHP's switch has no case for anything else, so it falls through to `=`.
            _ => Self::Eq,
        }
    }
}

/// What [`crate::where_countries`] reads from each country before comparing it.
///
/// Mirrors the `$key` argument of `CountryLoader::where()`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum WhereKey<'a> {
    /// A dotted path such as `geo.region`. A segment may be a list index (`tld.0`) or `*`, which
    /// maps the rest of the path over every element and compares the resulting list.
    Dot(&'a str),
    /// A path given as segments, each used as it is: `["currency", "EUR.iso_4217_code"]` looks
    /// up the literal key `EUR.iso_4217_code`.
    Segments(&'a [&'a str]),
    /// No path: the whole country is compared.
    All,
}

impl<'a> From<&'a str> for WhereKey<'a> {
    fn from(key: &'a str) -> Self {
        Self::Dot(key)
    }
}

impl<'a> From<&'a [&'a str]> for WhereKey<'a> {
    fn from(key: &'a [&'a str]) -> Self {
        Self::Segments(key)
    }
}

impl<'a> From<Option<&'a str>> for WhereKey<'a> {
    fn from(key: Option<&'a str>) -> Self {
        match key {
            Some(key) => Self::Dot(key),
            None => Self::All,
        }
    }
}

impl WhereKey<'_> {
    pub(crate) fn segments(&self) -> Option<Cow<'_, [&str]>> {
        match self {
            Self::Dot(key) => Some(Cow::Owned(key.split('.').collect::<Vec<_>>())),
            Self::Segments(segments) => Some(Cow::Borrowed(segments)),
            Self::All => None,
        }
    }
}

/// The key of an entry in a PHP array: an int or a string.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Key<'a> {
    Index(usize),
    Name(&'a str),
}

/// A canonical decimal string such as `0` or `12`: PHP stores it as an int key.
pub(crate) fn array_key(segment: &str) -> Key<'_> {
    let canonical = match segment.as_bytes() {
        [b'0'] => true,
        [first, rest @ ..] => *first != b'0' && first.is_ascii_digit() && rest.iter().all(u8::is_ascii_digit),
        _ => false,
    };
    match (canonical, segment.parse::<usize>()) {
        (true, Ok(index)) => Key::Index(index),
        _ => Key::Name(segment),
    }
}

/// `array_key_exists($key, $array)`.
pub(crate) fn lookup<'t>(target: &'t Value, key: Key<'_>) -> Option<&'t Value> {
    match (target, key) {
        (Value::Array(items), Key::Index(index)) => items.get(index),
        (Value::Object(map), Key::Name(name)) => map.get(name),
        // After json_decode, a JSON object can hold an int key and a list only int keys.
        (Value::Object(map), Key::Index(index)) => map.get(&index.to_string()),
        (Value::Array(_), Key::Name(_)) => None,
        _ => None,
    }
}

/// The entries of a PHP array, in order, borrowed. After `json_decode($json, true)` a JSON list and
/// a JSON object are the same thing, and an object's canonical decimal keys are int keys.
enum Entries<'v> {
    List(std::iter::Enumerate<std::slice::Iter<'v, Value>>),
    Object(<&'v serde_json::Map<String, Value> as IntoIterator>::IntoIter),
    None,
}

impl<'v> Entries<'v> {
    fn new(value: &'v Value) -> Self {
        match value {
            Value::Array(items) => Self::List(items.iter().enumerate()),
            Value::Object(map) => Self::Object(map.iter()),
            _ => Self::None,
        }
    }
}

impl<'v> Iterator for Entries<'v> {
    type Item = (Key<'v>, &'v Value);

    fn next(&mut self) -> Option<Self::Item> {
        match self {
            Self::List(list) => list.next().map(|(index, value)| (Key::Index(index), value)),
            Self::Object(map) => map.next().map(|(key, value)| (array_key(key), value)),
            Self::None => None,
        }
    }
}

/// The number of entries of a PHP array.
fn count(value: &Value) -> usize {
    match value {
        Value::Array(items) => items.len(),
        Value::Object(map) => map.len(),
        _ => 0,
    }
}

/// Read `segments` from `target` for a path without `*`: a borrowed view, nothing is copied.
pub(crate) fn get_borrowed<'t>(target: &'t Value, segments: &[&str]) -> Option<&'t Value> {
    let mut current = target;
    for segment in segments {
        current = lookup(current, array_key(segment))?;
    }
    Some(current)
}

/// Whether a path contains `*`.
pub(crate) fn has_wildcard(segments: &[&str]) -> bool {
    segments.contains(&"*")
}

/// Read `segments` from `target` as `CountryLoader::get()` does, with `null` as the default. A
/// path without `*` returns a copy of what it found; a path with `*` builds a new list.
pub(crate) fn get_path(target: &Value, segments: &[&str]) -> Value {
    get_segments(target, segments)
}

fn get_segments(target: &Value, segments: &[&str]) -> Value {
    let Some((segment, rest)) = segments.split_first() else {
        return target.clone();
    };
    if *segment == "*" {
        if !is_array(target) {
            return Value::Null;
        }
        let plucked: Vec<Value> = values(target).map(|item| get_segments(item, rest)).collect();
        // With another `*` further on, PHP merges the lists it just built.
        return if rest.contains(&"*") {
            Value::Array(collapse(plucked))
        } else {
            Value::Array(plucked)
        };
    }
    match lookup(target, array_key(segment)) {
        Some(next) => get_segments(next, rest),
        None => Value::Null,
    }
}

fn collapse(values: Vec<Value>) -> Vec<Value> {
    let mut result = Vec::new();
    for value in values {
        if let Value::Array(inner) = value {
            result.extend(inner);
        }
    }
    result
}

/// After `json_decode($json, true)` a JSON array and a JSON object are both a PHP array.
fn is_array(value: &Value) -> bool {
    matches!(value, Value::Array(_) | Value::Object(_))
}

fn values(value: &Value) -> Box<dyn Iterator<Item = &Value> + '_> {
    match value {
        Value::Array(items) => Box::new(items.iter()),
        Value::Object(map) => Box::new(map.values()),
        _ => Box::new(std::iter::empty()),
    }
}

/// Evaluate `$retrieved <operator> $value` as `CountryLoader::operatorForWhere()` does.
///
/// PHP compiles `$a > $b` as `$b < $a`. For arrays that matters, because PHP walks the first
/// array's keys: two arrays can each be greater than the other. PHP compares two numeric strings
/// as numbers, and finding the number of a string walks it: a value kept between calls, as in a
/// query over every country, is walked once.
pub(crate) fn evaluate_against(retrieved: &Value, operator: WhereOp, value: &Side<'_>) -> bool {
    let retrieved = Side::new(retrieved);
    match operator {
        WhereOp::Eq => compare(&retrieved, value) == Some(Ordering::Equal),
        WhereOp::NotEq => compare(&retrieved, value) != Some(Ordering::Equal),
        WhereOp::Lt => compare(&retrieved, value) == Some(Ordering::Less),
        WhereOp::Gt => compare(value, &retrieved) == Some(Ordering::Less),
        WhereOp::Lte => matches!(compare(&retrieved, value), Some(Ordering::Less | Ordering::Equal)),
        WhereOp::Gte => matches!(compare(value, &retrieved), Some(Ordering::Less | Ordering::Equal)),
        WhereOp::StrictEq => strict_eq(retrieved.value, value.value),
        WhereOp::StrictNotEq => !strict_eq(retrieved.value, value.value),
    }
}

/// One comparison of two values, for the tests.
#[cfg(test)]
pub(crate) fn evaluate(retrieved: &Value, operator: WhereOp, value: &Value) -> bool {
    evaluate_against(retrieved, operator, &Side::new(value))
}

/// One side of a comparison: a value and, once found, the number of a numeric string.
pub(crate) struct Side<'v> {
    value: &'v Value,
    number: Cell<Option<Option<Num>>>,
}

impl<'v> Side<'v> {
    pub(crate) fn new(value: &'v Value) -> Self {
        Self {
            value,
            number: Cell::new(None),
        }
    }

    /// The number of a numeric string, `None` for any other value.
    fn numeric(&self) -> Option<Num> {
        if let Some(number) = self.number.get() {
            return number;
        }
        let number = self.value.as_str().and_then(numeric_string);
        self.number.set(Some(number));
        number
    }
}

/// PHP's loose comparison of two values.
pub(crate) fn compare_values(a: &Value, b: &Value) -> Option<Ordering> {
    compare(&Side::new(a), &Side::new(b))
}

/// PHP's loose comparison, `$a <=> $b`. `None` only for a NaN, which JSON can't carry.
pub(crate) fn compare(a: &Side<'_>, b: &Side<'_>) -> Option<Ordering> {
    match (a.value, b.value) {
        // PHP compares null with a string as if it were the empty string.
        (Value::Null, Value::String(string)) => Some("".cmp(string.as_str())),
        (Value::String(string), Value::Null) => Some(string.as_str().cmp("")),
        // A bool on either side, and null against anything but a string, compares as booleans.
        (Value::Bool(_), _) | (_, Value::Bool(_)) | (Value::Null, _) | (_, Value::Null) => {
            Some(to_bool(a.value).cmp(&to_bool(b.value)))
        }
        (Value::Number(x), Value::Number(y)) => Some(num_cmp(number(x), number(y))),
        (Value::Number(x), Value::String(s)) => Some(match b.numeric() {
            Some(s_num) => num_cmp(number(x), s_num),
            None => number(x).string().as_str().cmp(s.as_str()),
        }),
        (Value::String(s), Value::Number(y)) => Some(match a.numeric() {
            Some(s_num) => num_cmp(s_num, number(y)),
            None => s.as_str().cmp(number(y).string().as_str()),
        }),
        (Value::String(x), Value::String(y)) => Some(match a.numeric() {
            Some(x_num) => match b.numeric() {
                Some(y_num) => num_cmp(x_num, y_num),
                // Unless both are numeric, two strings compare as text.
                None => x.as_str().cmp(y.as_str()),
            },
            // Unless both are numeric, two strings compare as text, and the second is not
            // walked: a long request string is not scanned for every country with a text there.
            None => x.as_str().cmp(y.as_str()),
        }),
        (Value::Array(_) | Value::Object(_), Value::Array(_) | Value::Object(_)) => {
            array_cmp(a.value, b.value)
        }
        // An array is greater than anything else.
        (Value::Array(_) | Value::Object(_), _) => Some(Ordering::Greater),
        (_, Value::Array(_) | Value::Object(_)) => Some(Ordering::Less),
    }
}

/// PHP's `===`: the same type and the same value, in the same order.
fn strict_eq(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Null, Value::Null) => true,
        (Value::Bool(x), Value::Bool(y)) => x == y,
        (Value::Number(x), Value::Number(y)) => {
            // PHP's `===` tells an int from a float: `0 === 0.0` is false.
            match (x.as_i64(), y.as_i64()) {
                (Some(x_int), Some(y_int)) => x_int == y_int,
                (None, None) => x.as_f64() == y.as_f64(),
                _ => false,
            }
        }
        (Value::String(x), Value::String(y)) => x == y,
        (Value::Array(_) | Value::Object(_), Value::Array(_) | Value::Object(_)) => {
            count(a) == count(b)
                && Entries::new(a)
                    .zip(Entries::new(b))
                    .all(|((a_key, a), (b_key, b))| a_key == b_key && strict_eq(a, b))
        }
        _ => false,
    }
}

/// PHP compares two arrays (`zend_hash_compare`): by count, then each entry of the first with
/// the entry of the second that has the same key, walking the first one's order. A key the
/// second lacks makes the first greater. So the result depends on which array comes first: two
/// arrays can each be less and greater than the other.
fn array_cmp(a: &Value, b: &Value) -> Option<Ordering> {
    // By count first: a difference is decided without walking either array.
    let (a_count, b_count) = (count(a), count(b));
    if a_count != b_count {
        return Some(a_count.cmp(&b_count));
    }
    for (key, a_value) in Entries::new(a) {
        let b_value = Entries::new(b)
            .find(|(b_key, _)| *b_key == key)
            .map(|(_, value)| value);
        match b_value {
            None => return Some(Ordering::Greater),
            Some(b_value) => {
                let ordering = compare_values(a_value, b_value)?;
                if ordering != Ordering::Equal {
                    return Some(ordering);
                }
            }
        }
    }
    Some(Ordering::Equal)
}

/// `(bool) $value`.
fn to_bool(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0),
        Value::String(s) => !s.is_empty() && s != "0",
        Value::Array(items) => !items.is_empty(),
        Value::Object(map) => !map.is_empty(),
    }
}

/// A number as PHP holds it: an int, or a float.
#[derive(Clone, Copy)]
enum Num {
    Int(i64),
    Float(f64),
}

impl Num {
    /// The number as `(string)` prints it: PHP gives a float 14 significant digits and drops the
    /// trailing zeros.
    fn string(self) -> String {
        match self {
            Self::Int(i) => i.to_string(),
            Self::Float(f) => float_to_string(f),
        }
    }
}

fn number(n: &serde_json::Number) -> Num {
    match n.as_i64() {
        Some(i) => Num::Int(i),
        // Anything above i64::MAX overflowed PHP's int too, where json_decode made it a float.
        None => Num::Float(n.as_f64().unwrap_or(f64::NAN)),
    }
}

/// `is_numeric($string)` and the number it stands for, in PHP 8: optional whitespace, a sign,
/// digits with an optional fraction and an optional exponent. An integer that overflows is a float.
fn numeric_string(s: &str) -> Option<Num> {
    const WS: &[char] = &[' ', '\t', '\n', '\r', '\u{b}', '\u{c}'];
    let t = s.trim_matches(|c: char| WS.contains(&c));
    let bytes = t.as_bytes();
    let mut i = usize::from(matches!(bytes.first(), Some(b'+' | b'-')));
    let int_start = i;
    while bytes.get(i).is_some_and(u8::is_ascii_digit) {
        i += 1;
    }
    let int_digits = i - int_start;
    let mut fraction_digits = 0;
    let mut is_float = false;
    if bytes.get(i) == Some(&b'.') {
        i += 1;
        while bytes.get(i).is_some_and(u8::is_ascii_digit) {
            i += 1;
            fraction_digits += 1;
        }
        is_float = fraction_digits > 0;
    }
    if int_digits == 0 && fraction_digits == 0 {
        return None;
    }
    if matches!(bytes.get(i), Some(b'e' | b'E')) {
        i += 1;
        if matches!(bytes.get(i), Some(b'+' | b'-')) {
            i += 1;
        }
        let exponent_start = i;
        while bytes.get(i).is_some_and(u8::is_ascii_digit) {
            i += 1;
        }
        if i == exponent_start {
            return None;
        }
        is_float = true;
    }
    if i != bytes.len() {
        return None;
    }
    if is_float {
        t.parse::<f64>().ok().map(Num::Float)
    } else {
        t.parse::<i64>()
            .ok()
            .map(Num::Int)
            .or_else(|| t.parse::<f64>().ok().map(Num::Float))
    }
}

fn num_cmp(a: Num, b: Num) -> Ordering {
    match (a, b) {
        (Num::Int(x), Num::Int(y)) => x.cmp(&y),
        (Num::Float(x), Num::Float(y)) => {
            // PHP: NaN is greater than anything.
            if x.is_nan() {
                Ordering::Greater
            } else if y.is_nan() {
                Ordering::Less
            } else {
                x.partial_cmp(&y).unwrap_or(Ordering::Equal)
            }
        }
        (Num::Int(x), Num::Float(y)) => int_float_cmp(x, y),
        (Num::Float(x), Num::Int(y)) => int_float_cmp(y, x).reverse(),
    }
}

/// PHP compares an int with a float as floats, so an int beyond 2^53 equals the float it rounds to.
fn int_float_cmp(int: i64, float: f64) -> Ordering {
    // A NaN orders as equal, as PHP's subtraction-based comparison leaves it.
    (int as f64).partial_cmp(&float).unwrap_or(Ordering::Equal)
}

/// PHP's `(string) $float` with the default precision of 14.
fn float_to_string(float: f64) -> String {
    if !float.is_finite() {
        return if float.is_nan() {
            "NAN".to_owned()
        } else if float > 0.0 {
            "INF".to_owned()
        } else {
            "-INF".to_owned()
        };
    }
    let sign = if float.is_sign_negative() { "-" } else { "" };
    if float == 0.0 {
        return format!("{sign}0");
    }
    // 14 significant digits in scientific form, then the decimal point goes back where it belongs.
    let scientific = format!("{:.13e}", float.abs());
    let Some((mantissa, exponent)) = scientific.split_once('e') else {
        return format!("{sign}{float}");
    };
    let Ok(exponent) = exponent.parse::<i32>() else {
        return format!("{sign}{float}");
    };
    let digits: String = mantissa
        .bytes()
        .filter(u8::is_ascii_digit)
        .map(char::from)
        .collect();
    let digits = digits.trim_end_matches('0');
    if !(-4..14).contains(&exponent) {
        let (lead, rest) = digits.split_at(1);
        let rest = if rest.is_empty() { "0" } else { rest };
        let sign_of_exponent = if exponent < 0 { "-" } else { "+" };
        return format!("{sign}{lead}.{rest}E{sign_of_exponent}{:02}", exponent.abs());
    }
    if exponent >= 0 {
        let int_len = exponent as usize + 1;
        return if digits.len() <= int_len {
            format!("{sign}{digits}{}", "0".repeat(int_len - digits.len()))
        } else {
            format!("{sign}{}.{}", &digits[..int_len], &digits[int_len..])
        };
    }
    format!("{sign}0.{}{digits}", "0".repeat((-exponent - 1) as usize))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> Value {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../conformance/fixtures")
            .join(name);
        let text =
            std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        serde_json::from_str(&text).unwrap_or_else(|error| panic!("{name}: {error}"))
    }

    /// After PHP's json_decode an empty list and an empty map are one value.
    fn normalized(value: &Value) -> Value {
        match value {
            Value::Object(map) if map.is_empty() => Value::Array(Vec::new()),
            Value::Object(map) => Value::Object(
                map.iter()
                    .map(|(key, value)| (key.clone(), normalized(value)))
                    .collect(),
            ),
            Value::Array(items) => Value::Array(items.iter().map(normalized).collect()),
            other => other.clone(),
        }
    }

    #[test]
    fn get_follows_php_dot_and_wildcard_rules() {
        let fixture = fixture("loader_get.json");
        let target = &fixture["target"];
        for case in fixture["cases"].as_array().into_iter().flatten() {
            let id = case["id"].as_str().unwrap();
            let spec = &case["value"];
            let owned: Vec<String> = match &spec["key"] {
                Value::Null => Vec::new(),
                Value::String(key) => key.split('.').map(str::to_owned).collect(),
                Value::Array(segments) => segments
                    .iter()
                    .map(|segment| match segment {
                        Value::String(segment) => segment.clone(),
                        // PHP accepts an int as a segment too, as in ['a', 0, 'b'].
                        Value::Number(number) => number.to_string(),
                        other => panic!("{id}: unexpected segment {other}"),
                    })
                    .collect(),
                other => panic!("{id}: unexpected key {other}"),
            };
            let segments: Vec<&str> = owned.iter().map(String::as_str).collect();
            let found = if spec["key"].is_null() {
                target.clone()
            } else {
                get_path(target, &segments)
            };
            assert_eq!(normalized(&found), normalized(&spec["value"]), "{id}");

            // PHP's default shows where the lookup failed: a path without `*` finds nothing there.
            let default_used = spec["with-default"] != spec["value"];
            if !spec["key"].is_null() && !has_wildcard(&segments) {
                assert_eq!(get_borrowed(target, &segments).is_none(), default_used, "{id}");
            }
        }
    }

    /// The same PHP array, written as a JSON object with int keys: `json_decode` tells a list
    /// with int keys from a list of values only by notation, and makes both the same array.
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

    #[test]
    fn comparisons_match_php_operator_matrix() {
        let lines = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../conformance/fixtures/comparison.jsonl"),
        )
        .unwrap_or_else(|error| panic!("comparison.jsonl: {error}"));
        let mut checked = 0;
        for line in lines.lines() {
            let row: Value = serde_json::from_str(line).unwrap_or_else(|error| panic!("{error}"));
            let (a, b) = (&row["a"], &row["b"]);
            let (a_object, b_object) = (object_form(a), object_form(b));
            for (operator, expected) in row["results"].as_object().into_iter().flatten() {
                let operator = WhereOp::from(operator.as_str());
                let expected = expected.as_bool().unwrap();
                for (a, b) in [(a, b), (&a_object, b), (a, &b_object), (&a_object, &b_object)] {
                    assert_eq!(
                        evaluate(a, operator, b),
                        expected,
                        "{}: {a} {operator:?} {b}",
                        row["id"]
                    );
                    checked += 1;
                }
            }
        }
        assert!(checked > 100_000, "only {checked} comparisons checked");
    }
}
