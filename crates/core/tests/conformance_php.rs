//! PHP core formatting and ASCII case conversion against the PHP fixtures.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use common::{V, php_values::php_outcome, run_group, unknown};
use laravel_rust_format_core::php;
use laravel_rust_format_core::php::RoundingMode;

#[test]
fn formatting_matches_php() {
    run_group("php", |case, _runtime| {
        let input = case.arg(0);
        let precision = || i32::try_from(case.opt(1).map_or(0, V::int)).expect("i32 precision");
        let text = match case.func.as_str() {
            "number_format" if case.args.len() > 2 => php::number_format_with(
                input.number(),
                precision(),
                case.opt(2).map_or(".", V::str),
                case.opt(3).map_or(",", V::str),
            )
            .unwrap(),
            "number_format" => php::number_format(input.number(), precision()).unwrap(),
            "round" => return Ok(V::Float(php::round(input.number(), precision()))),
            "round_with" => {
                let mode = match case.arg(2) {
                    V::Str(name) => Ok(match name.as_str() {
                        "HalfAwayFromZero" => RoundingMode::HalfAwayFromZero,
                        "HalfTowardsZero" => RoundingMode::HalfTowardsZero,
                        "HalfEven" => RoundingMode::HalfEven,
                        "HalfOdd" => RoundingMode::HalfOdd,
                        "TowardsZero" => RoundingMode::TowardsZero,
                        "AwayFromZero" => RoundingMode::AwayFromZero,
                        "NegativeInfinity" => RoundingMode::NegativeInfinity,
                        "PositiveInfinity" => RoundingMode::PositiveInfinity,
                        _ => return unknown(case),
                    }),
                    mode => RoundingMode::try_from(mode.int()),
                };
                return php_outcome(mode.map(|mode| V::Float(php::round_with(input.number(), precision(), mode))));
            }
            "echo" => php::echo(input.number()),
            "ucfirst" => php::ucfirst(input.str()),
            "lcfirst" => php::lcfirst(input.str()),
            "ucwords" => match case.opt(1) {
                Some(separators) => php::ucwords_with(input.str(), separators.str()),
                None => php::ucwords(input.str()),
            },
            "strtolower" => php::strtolower(input.str()),
            "strtoupper" => php::strtoupper(input.str()),
            _ => return unknown(case),
        };
        Ok(V::Str(text))
    });
}
