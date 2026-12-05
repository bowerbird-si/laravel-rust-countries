//! The errors of the loaders.

use thiserror::Error;

/// What can go wrong while loading a country.
///
/// Mirrors `Rinvex\Country\CountryLoaderException` and the `Exception` the constructor throws.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum CountryError {
    /// No country has this ISO 3166-1 alpha-2 code.
    ///
    /// Mirrors `CountryLoaderException::invalidCountry()`, message included.
    #[error("Country code may be misspelled, invalid, or data not found on server!")]
    InvalidCountry {
        /// The code that was asked for.
        code: String,
    },

    /// A record is missing one of the six mandatory attributes.
    ///
    /// Mirrors the `Exception` `Country::__construct()` throws, message included.
    #[error("Missing mandatory country attributes!")]
    MissingMandatoryAttributes,
}

impl CountryError {
    /// The error for an unknown code. Mirrors `CountryLoaderException::invalidCountry()`.
    #[must_use]
    pub fn invalid_country(code: impl Into<String>) -> Self {
        Self::InvalidCountry { code: code.into() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_match_php() {
        assert_eq!(
            CountryError::invalid_country("xx").to_string(),
            "Country code may be misspelled, invalid, or data not found on server!"
        );
        assert_eq!(
            CountryError::MissingMandatoryAttributes.to_string(),
            "Missing mandatory country attributes!"
        );
    }
}
