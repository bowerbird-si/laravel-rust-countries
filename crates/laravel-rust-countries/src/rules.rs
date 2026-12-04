//! Validation rules for Laravel for Rust.
//!
//! Mirrors PHP's `country` and `currency` rules registered in `CountryServiceProvider::boot()`.

use laravel::validation::{Field, InputValue, Rule, RuleError, ValidationRule};

use crate::{is_valid_country, is_valid_currency};

/// Default validation message key for an invalid country code (`validation.invalid_country`).
pub const INVALID_COUNTRY_MESSAGE: &str = "The :attribute must be a valid ISO 3166-1 alpha-2 country code.";

/// Default validation message key for an invalid currency code (`validation.invalid_currency`).
pub const INVALID_CURRENCY_MESSAGE: &str = "The :attribute must be a valid ISO 4217 currency code.";

/// Validation rule for ISO 3166-1 alpha-2 country codes.
///
/// Mirrors PHP's `country` validation rule registered by `CountryServiceProvider::boot()`.
#[derive(Debug, Clone, Copy, Default)]
pub struct CountryRule;

impl CountryRule {
    /// Create a new [`CountryRule`].
    #[must_use]
    pub const fn new() -> Self {
        Self
    }

    /// Override the validation failure message.
    #[must_use]
    pub fn message(self, message: impl Into<String>) -> Rule {
        Rule::custom(self).message(message)
    }
}

impl From<CountryRule> for Rule {
    fn from(rule: CountryRule) -> Self {
        Self::custom(rule)
    }
}

impl ValidationRule for CountryRule {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        match field.value {
            Some(InputValue::String(s)) if is_valid_country(s) => Ok(()),
            _ => Err(field.reject(INVALID_COUNTRY_MESSAGE)),
        }
    }
}

/// Validation rule for ISO 4217 currency codes.
///
/// Mirrors PHP's `currency` validation rule registered by `CountryServiceProvider::boot()`.
#[derive(Debug, Clone, Copy, Default)]
pub struct CurrencyRule;

impl CurrencyRule {
    /// Create a new [`CurrencyRule`].
    #[must_use]
    pub const fn new() -> Self {
        Self
    }

    /// Override the validation failure message.
    #[must_use]
    pub fn message(self, message: impl Into<String>) -> Rule {
        Rule::custom(self).message(message)
    }
}

impl From<CurrencyRule> for Rule {
    fn from(rule: CurrencyRule) -> Self {
        Self::custom(rule)
    }
}

impl ValidationRule for CurrencyRule {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        match field.value {
            Some(InputValue::String(s)) if is_valid_currency(s) => Ok(()),
            _ => Err(field.reject(INVALID_CURRENCY_MESSAGE)),
        }
    }
}
