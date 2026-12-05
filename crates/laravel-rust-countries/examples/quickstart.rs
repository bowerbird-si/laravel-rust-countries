//! Look up a country, count the lists, filter them, and list the currencies.

use laravel_rust_countries::{CountryError, WhereOp, countries, country, currencies, where_countries};

fn main() -> Result<(), CountryError> {
    let egypt = country("eg")?;
    println!(
        "{} ({}) — capital: {}, emoji: {}",
        egypt.name().unwrap_or_default(),
        egypt.iso_alpha3().unwrap_or_default(),
        egypt.capital().unwrap_or_default(),
        egypt.emoji().unwrap_or_default(),
    );

    let all = countries();
    println!("Total countries: {}", all.len());

    let eu = where_countries("extra.eu_member", WhereOp::StrictEq, true);
    println!("EU members: {}", eu.len());

    let all_currencies = currencies();
    println!("Total currencies: {}", all_currencies.len());

    Ok(())
}
