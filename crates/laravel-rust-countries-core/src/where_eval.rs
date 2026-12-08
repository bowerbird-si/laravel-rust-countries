//! PHP's dot-notation lookup and comparison semantics, as `CountryLoader::where()` uses them.
//!
//! Mirrors `CountryLoader::get()`, `pluck()`, `collapse()` and `operatorForWhere()`. PHP 8's loose
//! comparison has rules of its own: a numeric string compares as a number, anything else as text.
//! They are implemented here and checked against `conformance/fixtures/comparison.jsonl`.

use std::borrow::Cow;
use std::cmp::Ordering;
use std::collections::HashMap;
use std::sync::{LazyLock, OnceLock};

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
    /// up the literal key `EUR.iso_4217_code`. PHP stops walking at a null segment. If no
    /// wildcard comes before the null, pass only the preceding segments in Rust. An earlier
    /// wildcard can still inspect the suffix for another wildcard and flatten its results.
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
/// a JSON object are the same thing, and an object's canonical decimal keys are int keys. The keys
/// of the compared value's objects were classified once, in its [`Prepared`].
struct Entries<'v> {
    kind: EntriesKind<'v>,
    prepared: &'v Prepared,
}

enum EntriesKind<'v> {
    List(std::iter::Enumerate<std::slice::Iter<'v, Value>>),
    Object(<&'v serde_json::Map<String, Value> as IntoIterator>::IntoIter),
    None,
}

impl<'v> Entries<'v> {
    fn new(value: &'v Value, prepared: &'v Prepared) -> Self {
        let kind = match value {
            Value::Array(items) => EntriesKind::List(items.iter().enumerate()),
            Value::Object(map) => EntriesKind::Object(map.iter()),
            _ => EntriesKind::None,
        };
        Self { kind, prepared }
    }
}

impl<'v> Iterator for Entries<'v> {
    type Item = (Key<'v>, &'v Value);

    fn next(&mut self) -> Option<Self::Item> {
        match &mut self.kind {
            EntriesKind::List(list) => list.next().map(|(index, value)| (Key::Index(index), value)),
            EntriesKind::Object(map) => map.next().map(|(key, value)| (self.prepared.key(key), value)),
            EntriesKind::None => None,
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

/// A `where()` key's path, read once for a query over every country: each segment is the key
/// PHP looks for, and whether a `*` follows is known at every step.
pub(crate) struct Path<'a> {
    steps: Vec<Step<'a>>,
    /// For each position, whether a `*` is at it or after it.
    wildcard_from: Vec<bool>,
}

#[derive(Clone, Copy)]
enum Step<'a> {
    Wildcard,
    Key(Key<'a>),
}

impl<'a> Path<'a> {
    pub(crate) fn new(segments: &[&'a str]) -> Self {
        let steps: Vec<Step<'a>> = segments
            .iter()
            .map(|segment| {
                if *segment == "*" {
                    Step::Wildcard
                } else {
                    Step::Key(array_key(segment))
                }
            })
            .collect();
        // One pass from the end: a `*` is at or after a step when the next step says so, or when
        // the step is one.
        let mut wildcard_from = vec![false; steps.len() + 1];
        for position in (0..steps.len()).rev() {
            wildcard_from[position] = wildcard_from[position + 1] || steps[position].is_wildcard();
        }
        Self { steps, wildcard_from }
    }

    pub(crate) fn has_wildcard(&self) -> bool {
        self.wildcard_from[0]
    }

    /// The value at the path, for a path without `*`: a borrowed view, nothing is copied.
    pub(crate) fn get_borrowed<'t>(&self, target: &'t Value) -> Option<&'t Value> {
        debug_assert!(!self.has_wildcard(), "a path with `*` builds a list: use `get`");
        let mut current = target;
        for step in &self.steps {
            if let Step::Key(key) = step {
                current = lookup(current, *key)?;
            }
        }
        Some(current)
    }

    /// The value at the path as `CountryLoader::get()` reads it, with `null` as the default. A
    /// path without `*` returns a copy of what it found; a path with `*` builds a new list.
    pub(crate) fn get(&self, target: &Value) -> Value {
        self.read(target, 0)
    }

    fn read(&self, target: &Value, position: usize) -> Value {
        let Some(step) = self.steps.get(position) else {
            return target.clone();
        };
        match step {
            Step::Wildcard => {
                if !is_array(target) {
                    return Value::Null;
                }
                let plucked: Vec<Value> = Values::new(target)
                    .map(|item| self.read(item, position + 1))
                    .collect();
                // With another `*` further on, PHP merges the lists it just built.
                if self.wildcard_from[position + 1] {
                    Value::Array(collapse(plucked))
                } else {
                    Value::Array(plucked)
                }
            }
            Step::Key(key) => match lookup(target, *key) {
                Some(next) => self.read(next, position + 1),
                None => Value::Null,
            },
        }
    }
}

impl Step<'_> {
    fn is_wildcard(&self) -> bool {
        matches!(self, Self::Wildcard)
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

/// The values of a PHP array, in order, borrowed.
enum Values<'v> {
    List(std::slice::Iter<'v, Value>),
    Object(<&'v serde_json::Map<String, Value> as IntoIterator>::IntoIter),
    None,
}

impl<'v> Values<'v> {
    fn new(value: &'v Value) -> Self {
        match value {
            Value::Array(items) => Self::List(items.iter()),
            Value::Object(map) => Self::Object(map.iter()),
            _ => Self::None,
        }
    }
}

impl<'v> Iterator for Values<'v> {
    type Item = &'v Value;

    fn next(&mut self) -> Option<Self::Item> {
        match self {
            Self::List(list) => list.next(),
            Self::Object(map) => map.next().map(|(_, value)| value),
            Self::None => None,
        }
    }
}

/// Evaluate `$retrieved <operator> $value` as `CountryLoader::operatorForWhere()` does.
///
/// PHP compiles `$a > $b` as `$b < $a`. For arrays that matters, because PHP walks the first
/// array's keys: two arrays can each be greater than the other. PHP compares two numeric strings
/// as numbers, and finding the number of a string walks it: the numbers of the compared value
/// and of every string inside it are found once, before the query, in [`Prepared`].
pub(crate) fn evaluate_against(retrieved: &Value, operator: WhereOp, value: &Side<'_>) -> bool {
    let retrieved = Side::new(retrieved, &UNPREPARED);
    match operator {
        WhereOp::Eq => compare(&retrieved, value) == Some(Ordering::Equal),
        WhereOp::NotEq => compare(&retrieved, value) != Some(Ordering::Equal),
        WhereOp::Lt => compare(&retrieved, value) == Some(Ordering::Less),
        WhereOp::Gt => compare(value, &retrieved) == Some(Ordering::Less),
        WhereOp::Lte => matches!(compare(&retrieved, value), Some(Ordering::Less | Ordering::Equal)),
        WhereOp::Gte => matches!(compare(value, &retrieved), Some(Ordering::Less | Ordering::Equal)),
        WhereOp::StrictEq => strict_eq(&retrieved, value),
        WhereOp::StrictNotEq => !strict_eq(&retrieved, value),
    }
}

/// One comparison of two values, for the tests.
#[cfg(test)]
pub(crate) fn evaluate(retrieved: &Value, operator: WhereOp, value: &Value) -> bool {
    let prepared = Prepared::of(value);
    evaluate_against(retrieved, operator, &Side::new(value, &prepared))
}

/// The query operand's scalars and object keys, keyed by their addresses in the borrowed value.
/// Each string is checked for a number once, and each number's PHP spelling is cached on demand.
#[derive(Default)]
pub(crate) struct Prepared {
    scalars: HashMap<usize, Scalar>,
    keys: HashMap<usize, Option<usize>>,
}

enum Scalar {
    Text(Option<Num>),
    Number { value: Num, text: OnceLock<String> },
}

impl Prepared {
    pub(crate) fn of(value: &Value) -> Self {
        let mut found = Self::default();
        found.collect(value);
        found
    }

    fn collect(&mut self, value: &Value) {
        match value {
            Value::String(text) => {
                self.scalars
                    .insert(address(value), Scalar::Text(numeric_string(text)));
            }
            Value::Number(raw) => {
                self.scalars.insert(
                    address(value),
                    Scalar::Number {
                        value: number(raw),
                        text: OnceLock::new(),
                    },
                );
            }
            Value::Array(items) => items.iter().for_each(|item| self.collect(item)),
            Value::Object(map) => map.iter().for_each(|(key, item)| {
                let index = match array_key(key) {
                    Key::Index(index) => Some(index),
                    Key::Name(_) => None,
                };
                self.keys.insert(key as *const String as usize, index);
                self.collect(item);
            }),
            _ => {}
        }
    }

    /// The key PHP finds for this entry of an object of the compared value.
    fn key<'k>(&self, key: &'k String) -> Key<'k> {
        if !self.keys.is_empty()
            && let Some(index) = self.keys.get(&(key as *const String as usize))
        {
            return match *index {
                Some(index) => Key::Index(index),
                None => Key::Name(key),
            };
        }
        array_key(key)
    }
}

fn address(value: &Value) -> usize {
    value as *const Value as usize
}

/// One side of a comparison: a value and what the query found once in its compared value.
pub(crate) struct Side<'a> {
    value: &'a Value,
    prepared: &'a Prepared,
}

/// For a value outside the compared one: its strings are numbered as they are met.
static UNPREPARED: LazyLock<Prepared> = LazyLock::new(Prepared::default);

impl<'a> Side<'a> {
    /// The compared value of a query, with what was found in its strings and keys.
    pub(crate) fn new(value: &'a Value, prepared: &'a Prepared) -> Self {
        Self { value, prepared }
    }

    /// A value inside this one: it keeps the prepared operand's cache.
    fn child(&self, value: &'a Value) -> Self {
        Self {
            value,
            prepared: self.prepared,
        }
    }

    fn scalar(&self) -> Option<&Scalar> {
        self.prepared.scalars.get(&address(self.value))
    }

    /// The number of a numeric string, `None` for any other string.
    fn numeric(&self, text: &str) -> Option<Num> {
        match self.scalar() {
            Some(Scalar::Text(value)) => *value,
            _ => numeric_string(text),
        }
    }

    fn number(&self, raw: &serde_json::Number) -> Num {
        match self.scalar() {
            Some(Scalar::Number { value, .. }) => {
                #[cfg(test)]
                cost::NUMBER_CACHE_HITS.set(cost::NUMBER_CACHE_HITS.get() + 1);
                *value
            }
            _ => number(raw),
        }
    }

    fn number_text(&self, raw: &serde_json::Number) -> Cow<'_, str> {
        match self.scalar() {
            Some(Scalar::Number { value, text }) => Cow::Borrowed(text.get_or_init(|| value.string())),
            _ => Cow::Owned(number(raw).string()),
        }
    }
}

/// A key of a PHP array as `zend_compare()` sees it: an integer key as an integer, a string key
/// as a numeric string or as text.
#[cfg(feature = "translations")]
#[derive(Clone, Copy)]
pub(crate) struct PhpKey<'a>(PhpKeyKind<'a>);

#[cfg(feature = "translations")]
#[derive(Clone, Copy)]
enum PhpKeyKind<'a> {
    Int(i64),
    Numeric(Num, &'a str),
    Text(&'a str),
}

#[cfg(feature = "translations")]
impl<'a> PhpKey<'a> {
    pub(crate) fn of(key: &'a str) -> Self {
        Self(match crate::country::php_integer_key(key) {
            Some(integer) => PhpKeyKind::Int(integer),
            None => match numeric_string(key) {
                Some(number) => PhpKeyKind::Numeric(number, key),
                None => PhpKeyKind::Text(key),
            },
        })
    }

    /// `zend_compare()` on two keys.
    pub(crate) fn compare(self, other: Self) -> Ordering {
        use PhpKeyKind::{Int, Numeric, Text};
        match (self.0, other.0) {
            (Int(x), Int(y)) => x.cmp(&y),
            // An integer and a string: PHP compares them as numbers when the string is numeric,
            // and as text otherwise.
            (Int(x), Numeric(y, _)) => int_to_string(x, y),
            (Numeric(x, _), Int(y)) => int_to_string(y, x).reverse(),
            (Int(x), Text(y)) => text_cmp(&x.to_string(), y),
            (Text(x), Int(y)) => text_cmp(x, &y.to_string()),
            (Numeric(x, xt), Numeric(y, yt)) => smart_strcmp(x, y, xt, yt),
            (Numeric(_, xt), Text(yt)) | (Text(xt), Numeric(_, yt)) => text_cmp(xt, yt),
            (Text(x), Text(y)) => text_cmp(x, y),
        }
    }
}

/// PHP's `compare_long_to_string()`.
#[cfg(feature = "translations")]
fn int_to_string(int: i64, string: Num) -> Ordering {
    match string {
        Num::Int(y) => int.cmp(&y),
        Num::Float(y) | Num::Overflowed(_, y) => (int as f64).partial_cmp(&y).unwrap_or(Ordering::Equal),
    }
}

#[cfg(feature = "translations")]
fn text_cmp(a: &str, b: &str) -> Ordering {
    a.as_bytes().cmp(b.as_bytes())
}

/// PHP's loose comparison, `$a <=> $b`. `None` only for a NaN, which JSON can't carry.
pub(crate) fn compare(a: &Side<'_>, b: &Side<'_>) -> Option<Ordering> {
    match (a.value, b.value) {
        // PHP compares null with a string as if it were the empty string.
        (Value::Null, Value::String(string)) => Some("".cmp(string.as_str())),
        (Value::String(string), Value::Null) => Some(string.as_str().cmp("")),
        // A bool on either side, and null against anything but a string, compares as booleans.
        (Value::Bool(_), _) | (_, Value::Bool(_)) | (Value::Null, _) | (_, Value::Null) => {
            Some(to_bool(a).cmp(&to_bool(b)))
        }
        (Value::Number(x), Value::Number(y)) => Some(num_cmp(a.number(x), b.number(y))),
        (Value::Number(x), Value::String(s)) => Some(match b.numeric(s) {
            Some(s_num) => num_cmp(a.number(x), s_num),
            None => a.number_text(x).as_ref().cmp(s.as_str()),
        }),
        (Value::String(s), Value::Number(y)) => Some(match a.numeric(s) {
            Some(s_num) => num_cmp(s_num, b.number(y)),
            None => s.as_str().cmp(b.number_text(y).as_ref()),
        }),
        (Value::String(x), Value::String(y)) => Some(match a.numeric(x) {
            Some(x_num) => match b.numeric(y) {
                Some(y_num) => smart_strcmp(x_num, y_num, x, y),
                // Unless both are numeric, two strings compare as text.
                None => x.as_str().cmp(y.as_str()),
            },
            None => x.as_str().cmp(y.as_str()),
        }),
        (Value::Array(_) | Value::Object(_), Value::Array(_) | Value::Object(_)) => array_cmp(a, b),
        // An array is greater than anything else.
        (Value::Array(_) | Value::Object(_), _) => Some(Ordering::Greater),
        (_, Value::Array(_) | Value::Object(_)) => Some(Ordering::Less),
    }
}

/// PHP's `===`: the same type and the same value, in the same order.
fn strict_eq(a: &Side<'_>, b: &Side<'_>) -> bool {
    match (a.value, b.value) {
        (Value::Null, Value::Null) => true,
        (Value::Bool(x), Value::Bool(y)) => x == y,
        (Value::Number(x), Value::Number(y)) => {
            // PHP's `===` tells an int from a float: `0 === 0.0` is false.
            match (a.number(x), b.number(y)) {
                (Num::Int(x), Num::Int(y)) => x == y,
                // With arbitrary precision, NaN is the sentinel for a number that cannot
                // convert to f64. Preserve the comparison of two unavailable values.
                (Num::Float(x), Num::Float(y)) => x == y || (x.is_nan() && y.is_nan()),
                _ => false,
            }
        }
        (Value::String(x), Value::String(y)) => x == y,
        (Value::Array(_) | Value::Object(_), Value::Array(_) | Value::Object(_)) => {
            count(a.value) == count(b.value)
                && Entries::new(a.value, a.prepared)
                    .zip(Entries::new(b.value, b.prepared))
                    .all(|((a_key, a_value), (b_key, b_value))| {
                        a_key == b_key && strict_eq(&a.child(a_value), &b.child(b_value))
                    })
        }
        _ => false,
    }
}

/// PHP compares two arrays (`zend_hash_compare`): by count, then each entry of the first with
/// the entry of the second that has the same key, walking the first one's order. A key the
/// second lacks makes the first greater. So the result depends on which array comes first: two
/// arrays can each be less and greater than the other.
fn array_cmp(a: &Side<'_>, b: &Side<'_>) -> Option<Ordering> {
    // By count first: a difference is decided without walking either array.
    let (a_count, b_count) = (count(a.value), count(b.value));
    if a_count != b_count {
        return Some(a_count.cmp(&b_count));
    }
    for (key, a_value) in Entries::new(a.value, a.prepared) {
        let b_value = Entries::new(b.value, b.prepared)
            .find(|(b_key, _)| *b_key == key)
            .map(|(_, value)| value);
        match b_value {
            None => return Some(Ordering::Greater),
            // The values inside keep the prepared operand's cache: a numeric string of the compared
            // value is walked once, wherever inside it it sits.
            Some(b_value) => {
                let ordering = compare(&a.child(a_value), &b.child(b_value))?;
                if ordering != Ordering::Equal {
                    return Some(ordering);
                }
            }
        }
    }
    Some(Ordering::Equal)
}

/// `(bool) $value`.
fn to_bool(side: &Side<'_>) -> bool {
    match side.value {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => {
            let value = side.number(n).value();
            !value.is_nan() && value != 0.0
        }
        Value::String(s) => !s.is_empty() && s != "0",
        Value::Array(items) => !items.is_empty(),
        Value::Object(map) => !map.is_empty(),
    }
}

/// A number as PHP holds it: an int, a float, or an integer beyond its range, which it holds as
/// a float while remembering the side of the range it left.
#[derive(Clone, Copy)]
enum Num {
    Int(i64),
    Float(f64),
    Overflowed(i8, f64),
}

impl Num {
    /// The number as `(string)` prints it: PHP gives a float 14 significant digits and drops the
    /// trailing zeros.
    fn string(self) -> String {
        #[cfg(test)]
        cost::NUMBER_RENDERINGS.set(cost::NUMBER_RENDERINGS.get() + 1);
        match self {
            Self::Int(i) => i.to_string(),
            Self::Float(f) | Self::Overflowed(_, f) => float_to_string(f),
        }
    }

    /// The side of PHP's integer range an overflowing integer is on: 0 when it is not one.
    fn overflow(self) -> i8 {
        match self {
            Self::Overflowed(side, _) => side,
            _ => 0,
        }
    }

    /// The number as the double PHP compares it as.
    fn value(self) -> f64 {
        match self {
            Self::Int(i) => i as f64,
            Self::Float(f) | Self::Overflowed(_, f) => f,
        }
    }
}

/// PHP's `zendi_smart_strcmp()`: the comparison of two numeric strings.
fn smart_strcmp(x: Num, y: Num, x_text: &str, y_text: &str) -> Ordering {
    match (x, y) {
        // An integer next to one that left the range: PHP orders them by the side, before a
        // double could round them together.
        (Num::Int(_), Num::Overflowed(side, _)) => {
            return if side > 0 {
                Ordering::Less
            } else {
                Ordering::Greater
            };
        }
        (Num::Overflowed(side, _), Num::Int(_)) => {
            return if side > 0 {
                Ordering::Greater
            } else {
                Ordering::Less
            };
        }
        _ => {}
    }
    // Two integers that left the range on the same side, or two equal infinities: their doubles
    // can't tell them apart, so PHP compares the strings.
    let same_side = x.overflow() != 0 && x.overflow() == y.overflow();
    let both_floats = !matches!(x, Num::Int(_)) && !matches!(y, Num::Int(_));
    if (same_side && x.value() - y.value() == 0.0)
        || (both_floats && x.value() == y.value() && x.value().is_infinite())
    {
        return x_text.as_bytes().cmp(y_text.as_bytes());
    }
    num_cmp(x, y)
}

fn number(n: &serde_json::Number) -> Num {
    #[cfg(test)]
    cost::NUMBER_READS.set(cost::NUMBER_READS.get() + 1);
    match n.as_i64() {
        Some(i) => Num::Int(i),
        // Anything above i64::MAX overflowed PHP's int too, where json_decode made it a float.
        None => Num::Float(n.as_f64().unwrap_or(f64::NAN)),
    }
}

/// PHP's `_is_numeric_string_ex()`: whether a string is numeric, the number it stands for, and
/// whether its integer digits left the range of a PHP int. Optional whitespace, a sign, digits
/// with an optional fraction and an optional exponent. Twenty significant integer digits, or
/// nineteen above `9223372036854775808`, make a float that remembers the side it left on, even
/// when a fraction or an exponent follows and the value would fit.
fn numeric_string(s: &str) -> Option<Num> {
    #[cfg(test)]
    if s.len() >= 4096 {
        cost::LONG_TEXT_PARSES.set(cost::LONG_TEXT_PARSES.get() + 1);
    }
    const WS: &[char] = &[' ', '\t', '\n', '\r', '\u{b}', '\u{c}'];
    let lead = s.len() - s.trim_start_matches(|c| WS.contains(&c)).len();
    let text = s[lead..].trim_end_matches(|c| WS.contains(&c));
    // PHP compares nineteen digits as a C string that runs on into what follows: a trailing
    // whitespace after `-9223372036854775808` pushes it over the edge, where it would fit.
    let runs_on = lead + text.len() != s.len();
    let bytes = text.as_bytes();
    let negative = bytes.first() == Some(&b'-');
    let sign = usize::from(matches!(bytes.first(), Some(b'+' | b'-')));
    if !bytes
        .get(sign)
        .is_some_and(|byte| byte.is_ascii_digit() || *byte == b'.')
    {
        return None;
    }
    let mut i = sign;
    while bytes.get(i) == Some(&b'0') {
        i += 1;
    }
    let digits_start = i;
    while bytes.get(i).is_some_and(u8::is_ascii_digit) {
        i += 1;
    }
    let digits = i - digits_start;
    let side = if negative { -1 } else { 1 };
    match bytes.get(i) {
        // A fraction or an exponent follows: a double, unless the integer digits already left the
        // range before PHP saw it. A point after zeros only is a fraction too: "0." is numeric.
        Some(b'.') if i > sign || bytes.get(i + 1).is_some_and(u8::is_ascii_digit) => {
            let value = text.parse::<f64>().ok()?;
            Some(if digits >= 20 {
                Num::Overflowed(side, value)
            } else {
                Num::Float(value)
            })
        }
        Some(b'e' | b'E') => {
            let exponent = i + 1 + usize::from(matches!(bytes.get(i + 1), Some(b'+' | b'-')));
            if !bytes.get(exponent).is_some_and(u8::is_ascii_digit) {
                return None;
            }
            let value = text.parse::<f64>().ok()?;
            Some(if digits >= 20 {
                Num::Overflowed(side, value)
            } else {
                Num::Float(value)
            })
        }
        None => {
            let overflows = if digits >= 20 {
                true
            } else if digits == 19 {
                let mut order = bytes[digits_start..].cmp(b"9223372036854775808");
                if order == Ordering::Equal && runs_on {
                    order = Ordering::Greater;
                }
                !(order == Ordering::Less || (order == Ordering::Equal && negative))
            } else {
                false
            };
            if overflows {
                return text.parse::<f64>().ok().map(|value| Num::Overflowed(side, value));
            }
            text.parse::<i64>().ok().map(Num::Int)
        }
        _ => None,
    }
}

fn num_cmp(a: Num, b: Num) -> Ordering {
    // An integer beyond PHP's range takes part as the float PHP made of it.
    let plain = |n| match n {
        Num::Overflowed(_, f) => Num::Float(f),
        other => other,
    };
    match (plain(a), plain(b)) {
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
        // Unreachable: both were made plain above.
        _ => Ordering::Equal,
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
        return format!("{sign}{lead}.{rest}E{sign_of_exponent}{}", exponent.abs());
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
pub(crate) mod cost {
    use std::cell::Cell;

    thread_local! {
        pub(crate) static NUMBER_CACHE_HITS: Cell<usize> = const { Cell::new(0) };
        pub(crate) static NUMBER_READS: Cell<usize> = const { Cell::new(0) };
        pub(crate) static NUMBER_RENDERINGS: Cell<usize> = const { Cell::new(0) };
        pub(crate) static LONG_TEXT_PARSES: Cell<usize> = const { Cell::new(0) };
    }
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
            let path = Path::new(&segments);
            let found = if spec["key"].is_null() {
                target.clone()
            } else {
                path.get(target)
            };
            assert_eq!(normalized(&found), normalized(&spec["value"]), "{id}");

            // PHP's default shows where the lookup failed: a path without `*` finds nothing there.
            let default_used = spec["with-default"] != spec["value"];
            if !spec["key"].is_null() && !path.has_wildcard() {
                assert_eq!(path.get_borrowed(target).is_none(), default_used, "{id}");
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
    fn float_text_uses_php_default_precision_and_exponent_notation() {
        for (number, expected) in [
            (1e-4, "0.0001"),
            (1e-5, "1.0E-5"),
            (-1e-9, "-1.0E-9"),
            (1e-10, "1.0E-10"),
            (1e5, "100000"),
            (1e13, "10000000000000"),
            (1e14, "1.0E+14"),
            (1e21, "1.0E+21"),
            (1.234567890123456e21, "1.2345678901235E+21"),
        ] {
            assert_eq!(float_to_string(number), expected);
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
