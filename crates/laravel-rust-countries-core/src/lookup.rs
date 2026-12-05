//! Looking a code up in a table keyed by ASCII, as PHP's `mb_strtolower` and `mb_strtoupper`
//! prepare it: `CountryLoader::country()` lowercases a code before it names a file, and so do
//! the asset getters.

use indexmap::IndexMap;

use std::collections::BTreeSet;

/// The case PHP folds a code to before the lookup.
#[derive(Clone, Copy)]
pub(crate) enum Fold {
    /// `mb_strtolower`.
    Lower,
    /// `mb_strtoupper`.
    Upper,
}

/// Find `code` in `map`, ignoring the case PHP ignores.
pub(crate) fn folded_get<'m, V>(map: &'m IndexMap<String, V>, code: &str, fold: Fold) -> Option<&'m V> {
    if let Some(value) = map.get(code) {
        return Some(value);
    }
    if code.is_ascii() {
        // An ASCII code folds on the stack: no allocation, and no scan of the table.
        let mut buffer = [0u8; 16];
        let folded = buffer.get_mut(..code.len())?;
        for (byte, char) in folded.iter_mut().zip(code.bytes()) {
            *byte = match fold {
                Fold::Lower => char.to_ascii_lowercase(),
                Fold::Upper => char.to_ascii_uppercase(),
            };
        }
        return std::str::from_utf8(folded).ok().and_then(|code| map.get(code));
    }
    let folded_equal = |key: &str| match fold {
        Fold::Lower => key.chars().eq(code.chars().flat_map(char::to_lowercase)),
        Fold::Upper => key.chars().eq(code.chars().flat_map(char::to_uppercase)),
    };
    map.iter()
        .find(|(key, _)| folded_equal(key))
        .map(|(_, value)| value)
}

/// Whether `set` has `code`, ignoring the case PHP ignores.
pub(crate) fn folded_contains(set: &BTreeSet<String>, code: &str, fold: Fold) -> bool {
    if set.contains(code) {
        return true;
    }
    if code.is_ascii() {
        let mut buffer = [0u8; 16];
        let Some(folded) = buffer.get_mut(..code.len()) else {
            return false;
        };
        for (byte, char) in folded.iter_mut().zip(code.bytes()) {
            *byte = match fold {
                Fold::Lower => char.to_ascii_lowercase(),
                Fold::Upper => char.to_ascii_uppercase(),
            };
        }
        return std::str::from_utf8(folded).is_ok_and(|code| set.contains(code));
    }
    let folded_equal = |key: &str| match fold {
        Fold::Lower => key.chars().eq(code.chars().flat_map(char::to_lowercase)),
        Fold::Upper => key.chars().eq(code.chars().flat_map(char::to_uppercase)),
    };
    set.iter().any(|key| folded_equal(key))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(entries: &[(&str, i32)]) -> IndexMap<String, i32> {
        entries
            .iter()
            .map(|(key, value)| ((*key).to_owned(), *value))
            .collect()
    }

    #[test]
    fn folds_ascii_on_the_stack_and_other_letters_as_php_does() {
        let lower = table(&[("kr", 1), ("eg", 2)]);
        assert_eq!(folded_get(&lower, "kr", Fold::Lower), Some(&1));
        assert_eq!(folded_get(&lower, "KR", Fold::Lower), Some(&1));
        assert_eq!(folded_get(&lower, "Kr", Fold::Lower), Some(&1));
        // U+212A LATIN CAPITAL LETTER K lowercases to k, as in PHP's mb_strtolower.
        assert_eq!(folded_get(&lower, "\u{212A}R", Fold::Lower), Some(&1));
        assert_eq!(folded_get(&lower, "zz", Fold::Lower), None);
        assert_eq!(folded_get(&lower, "", Fold::Lower), None);
        assert_eq!(folded_get(&lower, "a-code-longer-than-any", Fold::Lower), None);

        let upper = table(&[("USD", 3)]);
        assert_eq!(folded_get(&upper, "USD", Fold::Upper), Some(&3));
        assert_eq!(folded_get(&upper, "usd", Fold::Upper), Some(&3));
        // U+017F LATIN SMALL LETTER LONG S uppercases to S, as in PHP's mb_strtoupper.
        assert_eq!(folded_get(&upper, "u\u{17F}d", Fold::Upper), Some(&3));
        assert_eq!(folded_get(&upper, "u\u{17F}d", Fold::Lower), None);

        let currencies: std::collections::BTreeSet<String> =
            ["EUR", "USD"].into_iter().map(str::to_owned).collect();
        assert!(folded_contains(&currencies, "usd", Fold::Upper));
        assert!(folded_contains(&currencies, "u\u{17F}d", Fold::Upper));
        assert!(!folded_contains(&currencies, "u\u{17F}d", Fold::Lower));
        assert!(!folded_contains(&currencies, "zzz", Fold::Upper));
    }
}
