//! Integration tests for the Laravel for Rust adapter (`CountryRule`, `CurrencyRule`, `CountryServiceProvider`).

use laravel::foundation::Application;
use laravel::validation::{Rule, Rules, ValidationError};
use laravel_rust_countries::{CountryRule, CountryServiceProvider, CurrencyRule};
use serde_json::json;

#[tokio::test]
async fn country_rule_validates_iso_alpha2_codes() {
    let rules = Rules::new().field("country", [Rule::from(CountryRule::new())]);

    let ok_input = serde_json::from_value(json!({ "country": "US" })).unwrap();
    assert!(rules.validate(&ok_input).await.is_ok());

    let bad_input = serde_json::from_value(json!({ "country": "XX" })).unwrap();
    let Err(ValidationError::Invalid(errors)) = rules.validate(&bad_input).await else {
        panic!("expected validation error");
    };
    assert_eq!(
        errors.errors()["country"],
        ["The country must be a valid ISO 3166-1 alpha-2 country code."]
    );
}

#[tokio::test]
async fn currency_rule_validates_iso_4217_codes() {
    let rules = Rules::new().field("currency", [Rule::from(CurrencyRule::new())]);

    let ok_input = serde_json::from_value(json!({ "currency": "egp" })).unwrap();
    assert!(rules.validate(&ok_input).await.is_ok());

    let bad_input = serde_json::from_value(json!({ "currency": "XXX" })).unwrap();
    let Err(ValidationError::Invalid(errors)) = rules.validate(&bad_input).await else {
        panic!("expected validation error");
    };
    assert_eq!(
        errors.errors()["currency"],
        ["The currency must be a valid ISO 4217 currency code."]
    );
}

#[test]
fn service_provider_registers_with_application() {
    let _app = Application::configure()
        .with_providers(|providers| {
            providers.add(CountryServiceProvider::new());
        })
        .create();
}
