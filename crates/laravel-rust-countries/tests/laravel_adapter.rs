//! The rules through Laravel for Rust's validator, against the cases PHP's validator decided.

use laravel::validation::{Rule, Rules, Validate, ValidationError};
use laravel_rust_countries::{CountryRule, CurrencyRule, INVALID_COUNTRY_MESSAGE, INVALID_CURRENCY_MESSAGE};
use serde_json::{Value, json};

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../conformance/fixtures");

fn fixture(name: &str) -> Value {
    let path = std::path::Path::new(FIXTURES).join(name);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|error| panic!("{name}: {error}"))
}

/// Run `rule` over the field `x` of this input, as PHP's `Validator::make(['x' => $value], ['x' => $rule])` did.
async fn validate(rule: Rule, value: Option<Value>) -> Result<(), ValidationError> {
    let rules = Rules::new().field("x", [rule]);
    let mut input = serde_json::Map::new();
    if let Some(value) = value {
        input.insert("x".to_owned(), value);
    }
    rules.validate(&input).await
}

/// The messages of a failed validation, for the field `x`.
fn messages(error: ValidationError) -> Vec<String> {
    let ValidationError::Invalid(errors) = error else {
        panic!("the rule couldn't run: {error:?}")
    };
    errors.errors()["x"].clone()
}

#[tokio::test]
async fn country_rule_agrees_with_laravel_on_every_case() {
    for case in fixture("validation.json")["rules"]["country"].as_array().unwrap() {
        let id = case["id"].as_str().unwrap();
        // The one case without a field in the input is the one named `-missing`.
        let value = (!id.ends_with("-missing")).then(|| case["value"].clone());
        let result = validate(Rule::from(CountryRule::new()), value).await;
        assert_eq!(result.is_ok(), case["passes"].as_bool().unwrap(), "{id}");
        if let Err(error) = result {
            assert_eq!(
                messages(error),
                [INVALID_COUNTRY_MESSAGE.replace(":attribute", "x")],
                "{id}"
            );
        }
    }
}

#[tokio::test]
async fn currency_rule_agrees_with_laravel_on_every_case() {
    for case in fixture("validation.json")["rules"]["currency"]
        .as_array()
        .unwrap()
    {
        let id = case["id"].as_str().unwrap();
        let value = (!id.ends_with("-missing")).then(|| case["value"].clone());
        let result = validate(Rule::from(CurrencyRule::new()), value).await;
        assert_eq!(result.is_ok(), case["passes"].as_bool().unwrap(), "{id}");
        if let Err(error) = result {
            assert_eq!(
                messages(error),
                [INVALID_CURRENCY_MESSAGE.replace(":attribute", "x")],
                "{id}"
            );
        }
    }
}

#[tokio::test]
async fn a_custom_message_gives_what_an_application_with_the_translations_gets() {
    // PHP evaluates `__('validation.invalid_country')` when the provider boots. An application
    // that ships the line gets this message; the port takes it from `message()`.
    let cases = fixture("validation.json")["rules"]["country"]
        .as_array()
        .unwrap()
        .clone();
    let unknown = cases
        .iter()
        .find(|case| case["id"] == "validation-country-unknown")
        .unwrap();
    let expected: Vec<String> = unknown["translated-messages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|message| message.as_str().unwrap().to_owned())
        .collect();
    assert_eq!(expected, ["The x is not a valid country."]);

    let rule = CountryRule::new().message("The :attribute is not a valid country.");
    let error = validate(rule, Some(json!("xx"))).await.unwrap_err();
    assert_eq!(messages(error), expected);
    assert!(
        validate(
            CountryRule::new().message("The :attribute is not a valid country."),
            Some(json!("us"))
        )
        .await
        .is_ok()
    );
}

#[tokio::test]
async fn the_rules_are_not_implicit() {
    let validation = fixture("validation.json");
    assert_eq!(
        validation["implicit"][0]["value"]["blank-passes-without-required"],
        json!(true)
    );

    let blank = json!({ "x": " " });
    let blank = blank.as_object().unwrap();
    let rule = Rules::new().field("x", [Rule::from(CountryRule::new())]);
    assert!(rule.validate(blank).await.is_ok());

    // With `required` first, a blank or missing field fails on `required`, as in PHP.
    let required = Rules::new().field("x", [Rule::required(), Rule::from(CountryRule::new())]);
    assert!(required.validate(blank).await.is_err());
    assert!(required.validate(&serde_json::Map::new()).await.is_err());
}

#[derive(Debug, Validate)]
#[validate(anyone)]
struct Checkout {
    #[validate(required, CountryRule)]
    country: String,
    #[validate(required, CurrencyRule)]
    currency: String,
}

#[tokio::test]
async fn the_rules_work_on_a_validated_input_type() {
    let valid = Checkout {
        country: "BE".into(),
        currency: "eur".into(),
    };
    assert!(valid.validate().await.is_ok());

    let invalid = Checkout {
        country: "Belgium".into(),
        currency: "XX".into(),
    };
    let Err(ValidationError::Invalid(errors)) = invalid.validate().await else {
        panic!("the input should not validate")
    };
    let errors = errors.errors();
    assert_eq!(
        errors["country"],
        [INVALID_COUNTRY_MESSAGE.replace(":attribute", "country")]
    );
    assert_eq!(
        errors["currency"],
        [INVALID_CURRENCY_MESSAGE.replace(":attribute", "currency")]
    );
}
