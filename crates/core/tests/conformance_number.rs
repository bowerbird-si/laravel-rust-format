//! Laravel Number formatting against PHP.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use common::{Case, V, run_group, unknown};
use laravel_rust_format_core::number::{self, IcuData, Precision};
use laravel_rust_format_core::{ErrorKind, PhpNumber};

fn value(number: PhpNumber) -> V {
    match number {
        PhpNumber::Int(n) => V::Int(n),
        PhpNumber::Float(n) => V::Float(n),
    }
}

fn precision(case: &Case) -> Option<Precision> {
    case.opt(2)
        .map(|max| Precision::Max(max.int()))
        .or_else(|| case.opt(1).map(|fixed| Precision::Exact(fixed.int())))
}

#[test]
fn number_matches_php() {
    run_group("number", |case, runtime| {
        let icu = IcuData::from_major(runtime.icu_major)
            .ok_or_else(|| format!("no currency table for ICU {}", runtime.icu_major))?;
        let n = case.arg(0).number();
        let fallback = Precision::Exact(0);
        let text = match case.func.as_str() {
            "format" => match precision(case) {
                Some(precision) => number::format_with(n, precision),
                None => number::format(n),
            },
            "file_size" => match precision(case) {
                Some(precision) => number::file_size_with(n, precision),
                None => number::file_size(n),
            },
            "percentage" => number::percentage_with(n, precision(case).unwrap_or(fallback)),
            "currency" => {
                return Ok(
                    number::currency_with(n, case.opt(1).map_or("", V::str), icu, case.opt(2).map(V::int))
                        .map_or(V::Bool(false), V::Str),
                );
            }
            "abbreviate" => number::abbreviate_with(n, precision(case).unwrap_or(fallback)),
            "for_humans" => {
                number::for_humans_with(n, precision(case).unwrap_or(fallback), case.opt(3).is_some_and(V::bool))
            }
            "ordinal" => number::ordinal(n),
            "trim" => return Ok(value(number::trim(n))),
            "clamp" => return Ok(value(number::clamp(n, case.arg(1).number(), case.arg(2).number()))),
            "pairs" => {
                let by = case.arg(1).number();
                let start = case.opt(2).map_or(0.into(), V::number);
                let offset = case.opt(3).map_or(1.into(), V::number);
                return match number::pairs_with(n, by, start, offset) {
                    Ok(pairs) => Ok(V::List(
                        pairs
                            .into_iter()
                            .map(|pair| V::List(pair.map(value).to_vec()))
                            .collect(),
                    )),
                    Err(error) if error.kind() == ErrorKind::InvalidArgument => Ok(V::Error {
                        class: "InvalidArgumentException".to_owned(),
                        message: error.to_string(),
                    }),
                    Err(error) => Err(error.to_string()),
                };
            }
            _ => return unknown(case),
        };
        Ok(V::Str(text))
    });
}
