# 0004: Validation rules are types; there is no service provider

Date: 2026-12-05. Status: accepted.

## Context

`CountryServiceProvider::boot()` registers two string-named rules, `country` and `currency`, with
`Validator::extend`, with the messages `validation.invalid_country` and
`validation.invalid_currency`. Laravel for Rust has no registry of named rules: a rule is a type
that implements `ValidationRule`.

## Decision

The adapter crate exports `CountryRule` and `CurrencyRule`. They are used on a field of a
`#[derive(Validate)]` struct, or passed to `Rules::field`. Each ships an English message; `.message()`
replaces it. No provider: there is nothing to register, and an empty provider would be a no-op.

The predicates count characters and fold case as PHP's `mb_strlen` and `mb_strtolower` /
`mb_strtoupper` do, without trimming, and the rules are not implicit: a missing or blank field
passes unless `required` comes first, a submitted `null` fails. The fixtures hold what Laravel's
real validator decided for 27 inputs per rule, with the provider booted; the adapter's tests run
the same inputs through Laravel for Rust's validator.

## Consequences

- PHP ships no translations for its two message keys, so an application that doesn't define them
  shows the key itself. The port ships a message instead: a deliberate difference.
- The conformance oracle boots a bare Laravel application with the real provider, which required
  clearing Laravel's resolved facades between two applications.
