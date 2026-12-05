# 0003: Keep attributes untyped, add typed accessors that never throw

Date: 2026-12-05. Status: accepted.

## Context

`Country` in PHP is an array of attributes with 73 getters. The upstream data isn't as typed as the
getters declare: 86 country-and-getter pairs throw a `TypeError` on the shipped data (an integer
`0` where a `?string` code is declared, three fractional areas, two `null` dialling lengths), and on
the short list's shape `getCurrency()`, `getCurrencies()` and `getCallingCode()` throw for every
country. Records can also be modified (`set()`, `setAttributes()`), so a struct deserialized once
would go stale.

## Decision

`Country` keeps every attribute untyped and in order, as PHP does. One accessor per PHP getter
reads from it without copying: `Option<&str>` for strings, `Option<bool>`, `Option<i64>`,
`Option<f64>` for the area, slices for lists and maps for maps. An accessor returns `None` where PHP
would throw a `TypeError`; `area()` returns the fraction. `calling_code()` reads the short list's flat
attribute. A `set()` is visible to every accessor.

The conformance fixtures record what every getter returned for every country, from each of the
three lists, with the failures marked; a test compares all 54,750 results.

## Consequences

- The intended differences are the `diverged` rows of `parity.toml`, and the README lists them.
- An empty list and an empty map read as each other, because PHP's `json_decode` makes no
  difference between them.
- A list is a `&[serde_json::Value]`, not `&[&str]`: PHP returns the raw array, and dropping
  non-string entries silently would hide data.
- `new()` returns the same error for a missing attribute and for a mistyped one, where PHP throws
  two different exceptions.
