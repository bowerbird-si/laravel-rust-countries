//! The validation rules. PHP: the `country` and `currency` rules of `CountryServiceProvider::boot()`.

use laravel::validation::{Field, InputValue, Rule, RuleError, ValidationRule};
use laravel_rust_countries_core::{is_valid_country, is_valid_currency};

/// The message of a failed [`CountryRule`]. The validator fills in `:attribute`.
///
/// PHP asks the translator for `validation.invalid_country`, a line the package doesn't ship, so
/// without it an application shows the key itself. The port ships this message instead.
pub const INVALID_COUNTRY_MESSAGE: &str = "The :attribute must be a valid ISO 3166-1 alpha-2 country code.";

/// The message of a failed [`CurrencyRule`]. The validator fills in `:attribute`.
///
/// PHP asks the translator for `validation.invalid_currency`, a line the package doesn't ship.
pub const INVALID_CURRENCY_MESSAGE: &str = "The :attribute must be a valid ISO 4217 currency code.";

/// Accepts a two-letter ISO 3166-1 alpha-2 country code, in any case.
///
/// PHP: the `country` rule. As in PHP, it counts characters and never trims, so `"us "` is not a
/// country; and it isn't implicit, so a missing or blank field passes unless `required` comes first.
/// A submitted `null`, a number or a list fails.
///
/// ```
/// use laravel::validation::{Rule, Rules};
/// use laravel_rust_countries::CountryRule;
///
/// # async fn example() {
/// let rules = Rules::new().field("country", [Rule::from(CountryRule::new())]);
/// let mut input = serde_json::Map::new();
/// input.insert("country".to_owned(), serde_json::json!("BE"));
/// assert!(rules.validate(&input).await.is_ok());
/// # }
/// ```
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CountryRule;

impl CountryRule {
    /// The rule with its default message.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }

    /// The rule with another message. `:attribute` stands for the field's name.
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
        if field
            .value
            .and_then(InputValue::as_str)
            .is_some_and(is_valid_country)
        {
            Ok(())
        } else {
            Err(field.reject(INVALID_COUNTRY_MESSAGE))
        }
    }
}

/// Accepts a three-letter ISO 4217 currency code, in any case.
///
/// PHP: the `currency` rule, with the same behaviour as [`CountryRule`].
///
/// ```
/// use laravel::validation::{Rule, Rules};
/// use laravel_rust_countries::CurrencyRule;
///
/// # async fn example() {
/// let rules = Rules::new().field("currency", [Rule::from(CurrencyRule::new())]);
/// let mut input = serde_json::Map::new();
/// input.insert("currency".to_owned(), serde_json::json!("EUR"));
/// assert!(rules.validate(&input).await.is_ok());
/// # }
/// ```
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CurrencyRule;

impl CurrencyRule {
    /// The rule with its default message.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }

    /// The rule with another message. `:attribute` stands for the field's name.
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
        if field
            .value
            .and_then(InputValue::as_str)
            .is_some_and(is_valid_currency)
        {
            Ok(())
        } else {
            Err(field.reject(INVALID_CURRENCY_MESSAGE))
        }
    }
}
