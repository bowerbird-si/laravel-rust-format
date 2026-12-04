//! Representative calls to PHP, Laravel and Carbon formatting helpers.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use common::{V, run_group, unknown};
use laravel_rust_format_core::{
    carbon::{self, Relative},
    number::{self, IcuData, Precision},
    php, str,
};

#[test]
fn realworld_matches_php() {
    run_group("realworld", |case, runtime| {
        let output = match case.func.as_str() {
            "slug" => str::slug(case.arg(0).str()),
            "limit" => str::limit(
                case.arg(0).str(),
                usize::try_from(case.arg(1).int()).expect("non-negative limit"),
            ),
            "headline" => str::headline(case.arg(0).str()),
            "title" => str::title(case.arg(0).str()),
            "plural" => str::plural(case.arg(0).str(), case.arg(1).number()),
            "number_format" => php::number_format(
                case.arg(0).number(),
                i32::try_from(case.arg(1).int()).expect("i32 decimals"),
            )
            .unwrap(),
            "file_size" => number::file_size_with(case.arg(0).number(), Precision::Exact(case.arg(1).int())),
            "currency" => {
                // `Number::currency()` output depends on the runtime's ICU data.
                let icu = IcuData::from_major(runtime.icu_major)
                    .ok_or_else(|| format!("no currency table for ICU {}", runtime.icu_major))?;
                return Ok(
                    number::currency_with(case.arg(0).number(), case.arg(1).str(), icu, None)
                        .map_or(V::Bool(false), V::Str),
                );
            }
            "percentage" => number::percentage(case.arg(0).number(), case.arg(1).int()),
            "abbreviate" => number::abbreviate(case.arg(0).number(), case.arg(1).int()),
            "date_format" => carbon::format(case.arg(0).zoned(), case.arg(1).str()).unwrap(),
            "diff_for_humans" => carbon::diff_for_humans(case.arg(0).zoned(), Relative::Now(case.now_zoned())).unwrap(),
            _ => return unknown(case),
        };
        Ok(V::Str(output))
    });
}
