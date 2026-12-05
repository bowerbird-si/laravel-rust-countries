//! Looking a code up in a table keyed by ASCII, as PHP's `mb_strtolower` and `mb_strtoupper`
//! prepare it: `CountryLoader::country()` lowercases a code before it names a file, and so do
//! the asset getters.

use std::collections::BTreeSet;

use indexmap::IndexMap;

/// The case PHP folds a code to before the lookup.
#[derive(Clone, Copy)]
pub(crate) enum Fold {
    /// `mb_strtolower`.
    Lower,
    /// `mb_strtoupper`.
    Upper,
}

/// Find `code` among named entries, ignoring the case PHP ignores: it folds the code, then
/// compares it with the name as it is.
pub(crate) fn folded_in<'m, V>(
    entries: impl Iterator<Item = (&'m str, &'m V)>,
    code: &str,
    fold: Fold,
) -> Option<&'m V> {
    if code.is_ascii() {
        // An ASCII code folds a byte at a time, and nothing is allocated.
        let found = entries.into_iter().find(|(name, _)| {
            name.len() == code.len()
                && name
                    .bytes()
                    .zip(code.bytes())
                    .all(|(name, code)| name == fold_byte(code, fold))
        });
        return found.map(|(_, value)| value);
    }
    // Any other code takes PHP's full case mapping, which also keeps a word's final sigma.
    let folded = folded(code, fold);
    entries
        .into_iter()
        .find(|(name, _)| *name == folded)
        .map(|(_, value)| value)
}

fn fold_byte(byte: u8, fold: Fold) -> u8 {
    match fold {
        Fold::Lower => byte.to_ascii_lowercase(),
        Fold::Upper => byte.to_ascii_uppercase(),
    }
}

fn folded(code: &str, fold: Fold) -> String {
    match fold {
        Fold::Lower => code.to_lowercase(),
        Fold::Upper => code.to_uppercase(),
    }
}

/// Find `code` in `map`, ignoring the case PHP ignores.
pub(crate) fn folded_get<'m, V>(map: &'m IndexMap<String, V>, code: &str, fold: Fold) -> Option<&'m V> {
    if let Some(value) = map.get(code) {
        return Some(value);
    }
    folded_in(map.iter().map(|(key, value)| (key.as_str(), value)), code, fold)
}

/// Whether `set` has `code`, ignoring the case PHP ignores.
pub(crate) fn folded_contains(set: &BTreeSet<String>, code: &str, fold: Fold) -> bool {
    if set.contains(code) {
        return true;
    }
    folded_in(set.iter().map(|key| (key.as_str(), &())), code, fold).is_some()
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
    fn folds_ascii_without_allocating_and_other_letters_as_php_does() {
        let lower = table(&[("kr", 1), ("eg", 2), ("ας", 3)]);
        assert_eq!(folded_get(&lower, "kr", Fold::Lower), Some(&1));
        assert_eq!(folded_get(&lower, "KR", Fold::Lower), Some(&1));
        assert_eq!(folded_get(&lower, "Kr", Fold::Lower), Some(&1));
        // U+212A LATIN CAPITAL LETTER K lowercases to k, as in PHP's mb_strtolower.
        assert_eq!(folded_get(&lower, "\u{212A}R", Fold::Lower), Some(&1));
        // U+03A3 GREEK CAPITAL SIGMA lowercases to the final sigma at the end of a word.
        assert_eq!(folded_get(&lower, "ΑΣ", Fold::Lower), Some(&3));
        assert_eq!(folded_get(&lower, "Σ", Fold::Lower), None);
        assert_eq!(folded_get(&lower, "zz", Fold::Lower), None);
        assert_eq!(folded_get(&lower, "", Fold::Lower), None);
        assert_eq!(folded_get(&lower, "a-code-longer-than-any", Fold::Lower), None);

        let upper = table(&[("USD", 3)]);
        assert_eq!(folded_get(&upper, "USD", Fold::Upper), Some(&3));
        assert_eq!(folded_get(&upper, "usd", Fold::Upper), Some(&3));
        // U+017F LATIN SMALL LETTER LONG S uppercases to S, as in PHP's mb_strtoupper.
        assert_eq!(folded_get(&upper, "u\u{17F}d", Fold::Upper), Some(&3));
        assert_eq!(folded_get(&upper, "u\u{17F}d", Fold::Lower), None);

        let currencies: BTreeSet<String> = ["EUR", "USD"].into_iter().map(str::to_owned).collect();
        assert!(folded_contains(&currencies, "usd", Fold::Upper));
        assert!(folded_contains(&currencies, "u\u{17F}d", Fold::Upper));
        assert!(!folded_contains(&currencies, "u\u{17F}d", Fold::Lower));
        assert!(!folded_contains(&currencies, "zzz", Fold::Upper));
    }
}
