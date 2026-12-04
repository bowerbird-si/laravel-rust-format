//! Localized Laravel number parsing against PHP.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use common::{V, run_group, unknown};
use laravel_rust_format_core::PhpNumber;
use laravel_rust_format_core::number::{IcuData, Locale, ParseType};

#[test]
fn localized_parse_matches_php() {
    run_group("number_parse", |case, runtime| {
        let icu = IcuData::from_major(runtime.icu_major).expect("registered ICU");
        let text = case.arg(0).str();
        let locale = |index| Locale::new(case.arg(index).str(), icu).map_err(|error| error.to_string());
        let value = match case.func.as_str() {
            "parse_int" => locale(1)?.parse_int(text).map(V::Int),
            "parse_float" => locale(1)?.parse_float(text).map(V::Float),
            "parse" => {
                let output = match case.arg(1).int() {
                    1 => ParseType::Int32,
                    2 => ParseType::Int64,
                    _ => ParseType::Float,
                };
                locale(2)?.parse(text, output).map(|value| match value {
                    PhpNumber::Int(value) => V::Int(value),
                    PhpNumber::Float(value) => V::Float(value),
                })
            }
            _ => return unknown(case),
        };
        Ok(value.unwrap_or(V::Bool(false)))
    });
}
