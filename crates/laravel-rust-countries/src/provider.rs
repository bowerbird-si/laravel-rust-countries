//! Service provider for Laravel for Rust.
//!
//! Mirrors `Rinvex\Country\Providers\CountryServiceProvider`.

use laravel::foundation::ServiceProvider;

/// Service provider for `laravel-rust-countries`.
///
/// Mirrors `Rinvex\Country\Providers\CountryServiceProvider`.
/// In Laravel for Rust, validation rules ([`crate::CountryRule`] and [`crate::CurrencyRule`]) are
/// typed `ValidationRule` implementations rather than string-registered globals; this provider is
/// supplied for parity with PHP's provider lifecycle and application registration.
#[derive(Debug, Clone, Copy, Default)]
pub struct CountryServiceProvider;

impl CountryServiceProvider {
    /// Create a new [`CountryServiceProvider`].
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

impl ServiceProvider for CountryServiceProvider {}
