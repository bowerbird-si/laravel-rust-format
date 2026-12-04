//! Carbon localized formatting and calendar wording against PHP.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use common::{V, run_group, unknown};
use laravel_rust_format_core::carbon::{
    Locale, Relative, calendar, calendar_in, diff_for_humans_in, iso_format, iso_format_in, translated_format,
    translated_format_in,
};

#[test]
fn carbon_locale_matches_php() {
    run_group("carbon_locale", |case, _runtime| {
        let locale = Locale::new(case.arg(0).str());
        let date = case.arg(1).zoned();
        let result = match case.func.as_str() {
            "iso_format" if case.arg(0).str() == "en" => iso_format(date, case.arg(2).str()),
            "iso_format" => iso_format_in(locale, date, case.arg(2).str()),
            "translated_format" if case.arg(0).str() == "en" => translated_format(date, case.arg(2).str()),
            "translated_format" => translated_format_in(locale, date, case.arg(2).str()),
            "calendar" if case.arg(0).str() == "en" => calendar(date, case.arg(2).zoned()),
            "calendar" => calendar_in(locale, date, case.arg(2).zoned()),
            "diff_for_humans_in" => match case.opt(2) {
                Some(other) => diff_for_humans_in(locale, date, Relative::To(&other.zoned())),
                None => diff_for_humans_in(locale, date, Relative::Now(case.now_zoned())),
            },
            _ => return unknown(case),
        };
        result.map(V::Str).map_err(|error| error.to_string())
    });
}
