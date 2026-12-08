# 0002: Implement PHP's comparison exactly, and prove it with a matrix

Date: 2026-12-05. Status: accepted.

## Context

`CountryLoader::where()` compares each retrieved attribute with the user's value using PHP's
operators, after reading the attribute through a dot-and-wildcard lookup. The loose operators
have rules of their own that a Rust `PartialOrd` can't stand in for:

- `null` compared with a string compares as the empty string, so `null == "0"` is false;
- a bool on either side, or `null` against anything else, compares the two as booleans;
- a number and a non-numeric string compare as text, with the number printed PHP's way (14
  significant digits): `geo.area < "10x"` matches 16 countries;
- two numeric strings compare as numbers; an int and a float compare as floats, so an int beyond
  2^53 equals the float it rounds to;
- `'00'` is not an array index: only a canonical decimal string becomes an int key;
- `*` maps the rest of the path over every element, and a second `*` merges the lists;
- an array compares (`zend_hash_compare`) by count, then by walking the first array's keys and
  looking each up in the second: a missing key makes the first greater, and `$a > $b` is `$b < $a`,
  so two arrays can each be greater than the other. After `json_decode`, `{}` is `[]` and
  `{"0": "x"}` is `["x"]`.

## Decision

`where_eval.rs` implements the lookup and the operators as PHP 8 does. The comparison of arrays
walks both as PHP arrays, keyed by an int or a string, in order, borrowing every entry: it compares
the counts first and allocates nothing. A numeric string is read as PHP's `_is_numeric_string_ex()`
reads it, overflow included: twenty integer digits mark one before a fraction or an exponent is
read. Two numeric strings then compare as PHP's `zendi_smart_strcmp()`: as numbers, except two
integers beyond PHP's range on the same side and two equal infinities, which PHP compares as text.
The conformance fixtures hold a matrix that PHP produced through reflection on
`operatorForWhere()`: all 7,569 pairs of 87 values under 11 operators. A test runs the port over all
of it, and again with every list written as a JSON object with int keys, which must not change a
result. Another fixture holds `get()` over 33 keys on a crafted target.

## Consequences

- `where()` returns what PHP returns, including the surprising cases.
- An operator PHP doesn't know falls back to `=`, as in PHP; the port's `WhereOp` is an enum, so
  this only happens through its `From<&str>`.
- The matrix pins the behaviour of PHP 8.5. A future PHP version that changes the rules shows up as
  a fixture diff when the oracle is re-pinned.
- A path with `*` allocates the list it compares; a path without it borrows from the long list.
- The number of a numeric string in the compared value is found once per query, not once per
  country, and a string is only walked for a number when the other one is numeric: a long request
  value costs one walk over the long list.
