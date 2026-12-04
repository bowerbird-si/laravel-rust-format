//! Localized Laravel number spellout and ordinals against PHP.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use common::{V, run_group_where, unknown};
use laravel_rust_format_core::number::{IcuData, Locale};

#[test]
fn localized_spell_matches_php() {
    run_group_where(
        "number_spell",
        |case| cfg!(feature = "number-locale-all") || !case.id.starts_with("extra-"),
        |case, runtime| {
            let icu = IcuData::from_major(runtime.icu_major).expect("registered ICU");
            let number = case.arg(0).number();
            let locale = |index| Locale::new(case.arg(index).str(), icu).map_err(|error| error.to_string());
            let value = match case.func.as_str() {
                "spell" => locale(3)?.spell(number, case.opt(1).map(V::int), case.opt(2).map(V::int)),
                "spell_ordinal" => locale(1)?.spell_ordinal(number),
                "ordinal" => locale(1)?.ordinal(number),
                _ => return unknown(case),
            };
            value.map(V::Str).map_err(|error| error.to_string())
        },
    );
}
