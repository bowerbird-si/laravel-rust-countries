//! PHP-compatible dot-notation lookup and `where` comparison semantics.
//!
//! Mirrors `CountryLoader::where()`, `CountryLoader::operatorForWhere()`,
//! `CountryLoader::get()`, `CountryLoader::pluck()`, and `CountryLoader::collapse()`.

use serde_json::Value;

/// Comparison operator for [`crate::where_countries`].
///
/// Mirrors PHP's `CountryLoader::operatorForWhere()` operators.
/// Unknown operator strings fall back to [`WhereOp::Eq`] (loose equality), matching PHP.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum WhereOp {
    /// Loose equality (`=` or `==`).
    Eq,
    /// Loose inequality (`!=` or `<>`).
    NotEq,
    /// Less than (`<`).
    Lt,
    /// Greater than (`>`).
    Gt,
    /// Less than or equal (`<=`).
    Lte,
    /// Greater than or equal (`>=`).
    Gte,
    /// Strict equality (`===`).
    StrictEq,
    /// Strict inequality (`!==`).
    StrictNotEq,
}

impl From<&str> for WhereOp {
    fn from(s: &str) -> Self {
        match s {
            "!=" | "<>" => Self::NotEq,
            "<" => Self::Lt,
            ">" => Self::Gt,
            "<=" => Self::Lte,
            ">=" => Self::Gte,
            "===" => Self::StrictEq,
            "!==" => Self::StrictNotEq,
            _ => Self::Eq,
        }
    }
}

/// Key path for [`crate::where_countries`].
///
/// Supports dot-notation strings (`"geo.region"`, `"currency.*.iso_4217_code"`),
/// explicit segment arrays (`&["geo", "region"]`), or `Null` (returns the whole item).
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum WhereKey {
    /// A dot-separated key path.
    Dot(String),
    /// Pre-split path segments.
    Segments(Vec<String>),
    /// `null` key: returns the target itself.
    Null,
}

impl From<&str> for WhereKey {
    fn from(s: &str) -> Self {
        Self::Dot(s.to_owned())
    }
}

impl From<String> for WhereKey {
    fn from(s: String) -> Self {
        Self::Dot(s)
    }
}

impl From<Vec<String>> for WhereKey {
    fn from(v: Vec<String>) -> Self {
        Self::Segments(v)
    }
}

impl From<&[&str]> for WhereKey {
    fn from(s: &[&str]) -> Self {
        Self::Segments(s.iter().map(|part| (*part).to_owned()).collect())
    }
}

impl<const N: usize> From<[&str; N]> for WhereKey {
    fn from(arr: [&str; N]) -> Self {
        Self::Segments(arr.into_iter().map(str::to_owned).collect())
    }
}

impl From<Option<&str>> for WhereKey {
    fn from(opt: Option<&str>) -> Self {
        match opt {
            Some(s) => Self::Dot(s.to_owned()),
            None => Self::Null,
        }
    }
}

/// Retrieve a value from `target` using PHP `CountryLoader::get()` dot + wildcard semantics.
pub(crate) fn get_by_key(target: &Value, key: &WhereKey) -> Value {
    match key {
        WhereKey::Null => target.clone(),
        WhereKey::Dot(s) => {
            let segs: Vec<&str> = s.split('.').collect();
            get_segments(target, &segs)
        }
        WhereKey::Segments(v) => {
            let segs: Vec<&str> = v.iter().map(String::as_str).collect();
            get_segments(target, &segs)
        }
    }
}

fn get_segments(target: &Value, segments: &[&str]) -> Value {
    let mut current = target;
    for (idx, &seg) in segments.iter().enumerate() {
        if seg == "*" {
            let rest = &segments[idx + 1..];
            let items: Vec<&Value> = match current {
                Value::Array(arr) => arr.iter().collect(),
                Value::Object(map) => map.values().collect(),
                _ => return Value::Null,
            };
            let plucked: Vec<Value> = items
                .into_iter()
                .map(|item| {
                    if rest.is_empty() {
                        item.clone()
                    } else {
                        get_segments(item, rest)
                    }
                })
                .collect();
            if rest.contains(&"*") {
                return Value::Array(collapse(plucked));
            }
            return Value::Array(plucked);
        }

        match current {
            Value::Object(map) => {
                if let Some(next) = map.get(seg) {
                    current = next;
                } else {
                    return Value::Null;
                }
            }
            Value::Array(arr) => {
                if let Ok(i) = seg.parse::<usize>()
                    && let Some(next) = arr.get(i)
                {
                    current = next;
                } else {
                    return Value::Null;
                }
            }
            _ => return Value::Null,
        }
    }
    current.clone()
}

fn collapse(values: Vec<Value>) -> Vec<Value> {
    let mut out = Vec::new();
    for v in values {
        if let Value::Array(inner) = v {
            out.extend(inner);
        }
    }
    out
}

/// Evaluate PHP comparison `lhs <op> rhs`.
pub(crate) fn php_compare(lhs: &Value, op: WhereOp, rhs: &Value) -> bool {
    match op {
        WhereOp::StrictEq => php_strict_eq(lhs, rhs),
        WhereOp::StrictNotEq => !php_strict_eq(lhs, rhs),
        WhereOp::Eq => php_loose_eq(lhs, rhs),
        WhereOp::NotEq => !php_loose_eq(lhs, rhs),
        WhereOp::Lt => php_ord(lhs, rhs) == Some(std::cmp::Ordering::Less),
        WhereOp::Gt => php_ord(lhs, rhs) == Some(std::cmp::Ordering::Greater),
        WhereOp::Lte => matches!(
            php_ord(lhs, rhs),
            Some(std::cmp::Ordering::Less | std::cmp::Ordering::Equal)
        ),
        WhereOp::Gte => matches!(
            php_ord(lhs, rhs),
            Some(std::cmp::Ordering::Greater | std::cmp::Ordering::Equal)
        ),
    }
}

fn php_strict_eq(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Null, Value::Null) => true,
        (Value::Bool(x), Value::Bool(y)) => x == y,
        (Value::String(x), Value::String(y)) => x == y,
        (Value::Number(x), Value::Number(y)) => {
            if let (Some(xi), Some(yi)) = (x.as_i64(), y.as_i64()) {
                xi == yi
            } else if x.is_f64() && y.is_f64() {
                x.as_f64() == y.as_f64()
            } else {
                false
            }
        }
        (Value::Array(x), Value::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y.iter()).all(|(l, r)| php_strict_eq(l, r))
        }
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len()
                && x.iter()
                    .zip(y.iter())
                    .all(|((lk, lv), (rk, rv))| lk == rk && php_strict_eq(lv, rv))
        }
        _ => false,
    }
}

fn php_to_bool(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0),
        Value::String(s) => !s.is_empty() && s != "0",
        Value::Array(a) => !a.is_empty(),
        Value::Object(m) => !m.is_empty(),
    }
}

fn parse_php_numeric(s: &str) -> Option<f64> {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return None;
    }
    trimmed.parse::<f64>().ok().filter(|f| f.is_finite())
}

fn php_loose_eq(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Null, Value::Null) => true,
        (Value::Bool(x), other) | (other, Value::Bool(x)) => *x == php_to_bool(other),
        (Value::Null, Value::String(s)) | (Value::String(s), Value::Null) => s.is_empty(),
        (Value::Null, Value::Array(arr)) | (Value::Array(arr), Value::Null) => arr.is_empty(),
        (Value::Null, Value::Object(map)) | (Value::Object(map), Value::Null) => map.is_empty(),
        (Value::Null, Value::Number(n)) | (Value::Number(n), Value::Null) => {
            n.as_f64().is_some_and(|f| f == 0.0)
        }
        (Value::Number(x), Value::Number(y)) => x.as_f64() == y.as_f64(),
        (Value::Number(n), Value::String(s)) | (Value::String(s), Value::Number(n)) => {
            parse_php_numeric(s).is_some_and(|sf| n.as_f64() == Some(sf))
        }
        (Value::String(x), Value::String(y)) => {
            if let (Some(xf), Some(yf)) = (parse_php_numeric(x), parse_php_numeric(y)) {
                xf == yf
            } else {
                x == y
            }
        }
        (Value::Array(x), Value::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y.iter()).all(|(l, r)| php_loose_eq(l, r))
        }
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len()
                && x.iter()
                    .all(|(k, lv)| y.get(k).is_some_and(|rv| php_loose_eq(lv, rv)))
        }
        (Value::Array(a), Value::Object(o)) | (Value::Object(o), Value::Array(a)) => {
            a.is_empty() && o.is_empty()
        }
        _ => false,
    }
}

fn php_ord(a: &Value, b: &Value) -> Option<std::cmp::Ordering> {
    match (a, b) {
        (Value::Null, Value::Null) => Some(std::cmp::Ordering::Equal),
        (Value::Bool(x), other) => Some(x.cmp(&php_to_bool(other))),
        (other, Value::Bool(y)) => Some(php_to_bool(other).cmp(y)),
        (Value::Number(x), Value::Number(y)) => x.as_f64()?.partial_cmp(&y.as_f64()?),
        (Value::Number(n), Value::String(s)) => {
            let nf = n.as_f64()?;
            if let Some(sf) = parse_php_numeric(s) {
                nf.partial_cmp(&sf)
            } else {
                Some(std::cmp::Ordering::Less)
            }
        }
        (Value::String(s), Value::Number(n)) => {
            let nf = n.as_f64()?;
            if let Some(sf) = parse_php_numeric(s) {
                sf.partial_cmp(&nf)
            } else {
                Some(std::cmp::Ordering::Greater)
            }
        }
        (Value::String(x), Value::String(y)) => {
            if let (Some(xf), Some(yf)) = (parse_php_numeric(x), parse_php_numeric(y)) {
                xf.partial_cmp(&yf)
            } else {
                Some(x.cmp(y))
            }
        }
        (Value::Null, Value::Number(n)) => 0.0_f64.partial_cmp(&n.as_f64()?),
        (Value::Number(n), Value::Null) => n.as_f64()?.partial_cmp(&0.0_f64),
        (Value::Null, Value::String(s)) => Some("".cmp(s.as_str())),
        (Value::String(s), Value::Null) => Some(s.as_str().cmp("")),
        (Value::Array(x), Value::Array(y)) => {
            if x.len() != y.len() {
                return Some(x.len().cmp(&y.len()));
            }
            for (l, r) in x.iter().zip(y.iter()) {
                let ord = php_ord(l, r)?;
                if ord != std::cmp::Ordering::Equal {
                    return Some(ord);
                }
            }
            Some(std::cmp::Ordering::Equal)
        }
        _ => None,
    }
}
