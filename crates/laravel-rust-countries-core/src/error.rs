//! Error types for `laravel-rust-countries-core`.

use thiserror::Error;

/// Errors returned by country and currency lookup or construction operations.
///
/// Mirrors PHP's `Rinvex\Country\CountryLoaderException` and constructor `Exception`.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum CountryError {
    /// The requested ISO 3166-1 alpha-2 country code is invalid or unknown.
    ///
    /// Mirrors `CountryLoaderException::invalidCountry()`.
    #[error("Country code may be misspelled, invalid, or data not found on server!")]
    InvalidCountry {
        /// The input code that failed lookup.
        code: String,
    },

    /// A `Country` was constructed without all six mandatory attributes
    /// (`name`, `official_name`, `native_name`, `native_official_name`,
    /// `iso_3166_1_alpha2`, `iso_3166_1_alpha3`).
    ///
    /// Mirrors the `Exception` thrown by `Country::__construct()`.
    #[error("Missing mandatory country attributes!")]
    MissingMandatoryAttributes,

    /// Internal embedded data could not be decoded.
    #[error("Failed to decode embedded country data: {message}")]
    DataDecode {
        /// Description of the decode failure.
        message: String,
    },
}

impl CountryError {
    /// Create an [`CountryError::InvalidCountry`] error for `code`.
    ///
    /// Mirrors `CountryLoaderException::invalidCountry()`.
    #[must_use]
    pub fn invalid_country(code: impl Into<String>) -> Self {
        Self::InvalidCountry { code: code.into() }
    }
}
