//! Laravel Number locale, spellout, parsing and ranges against PHP.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use common::{V, run_group, unknown};
use laravel_rust_format_core::number::{IcuData, Locale, ParseType, Precision, parse_with};
use laravel_rust_format_core::{ErrorKind, PhpNumber};

fn value(result: Option<PhpNumber>) -> V {
    match result {
        Some(PhpNumber::Int(n)) => V::Int(n),
        Some(PhpNumber::Float(n)) => V::Float(n),
        None => V::Bool(false),
    }
}

#[test]
fn number_ext_matches_php() {
    run_group("number_ext", |case, runtime| {
        let icu = IcuData::from_major(runtime.icu_major).expect("registered ICU");
        let text = |index| case.opt(index).map(V::str);
        let int = |index| case.opt(index).map(V::int);
        let locale = |index| Locale::new(text(index).unwrap_or("en"), icu).map_err(|e| e.to_string());
        let precision = |exact, max| {
            int(max)
                .map(Precision::Max)
                .or_else(|| int(exact).map(Precision::Exact))
        };
        let number = || case.arg(0).number();
        let parse = |kind| {
            parse_with(case.arg(0).str(), kind, icu)
                .map(value)
                .map_err(|e| e.to_string())
        };
        match case.func.as_str() {
            "parse" => parse(match int(1) {
                Some(1) => ParseType::Int32,
                Some(2) => ParseType::Int64,
                _ => ParseType::Float,
            }),
            "parse_int" => parse(ParseType::Int64),
            "parse_float" => parse(ParseType::Float),
            "spell" => locale(3)?
                .spell(number(), int(1), int(2))
                .map(V::Str)
                .map_err(|e| e.to_string()),
            "spell_ordinal" => locale(1)?
                .spell_ordinal(number())
                .map(V::Str)
                .map_err(|e| e.to_string()),
            "ordinal" => locale(1)?.ordinal(number()).map(V::Str).map_err(|e| e.to_string()),
            "format" => Ok(V::Str(locale(3)?.format(number(), precision(1, 2)))),
            "percentage" => Ok(V::Str(
                locale(3)?.percentage(number(), precision(1, 2).unwrap_or(Precision::Exact(0))),
            )),
            "file_size" => Ok(V::Str(
                locale(3)?.file_size(number(), precision(1, 2).unwrap_or(Precision::Exact(0))),
            )),
            "abbreviate" => Ok(V::Str(locale(3)?.abbreviate(number(), int(1).unwrap_or(0), int(2)))),
            "for_humans" => Ok(V::Str(locale(3)?.for_humans(number(), int(1).unwrap_or(0), int(2)))),
            "currency" => {
                let locale = locale(2)?.with_currency(text(4).unwrap_or("USD"));
                Ok(V::List(vec![
                    V::Str(locale.id().to_owned()),
                    V::Str(locale.default_currency().to_owned()),
                    locale
                        .currency(number(), text(1), int(3))
                        .map_or(V::Bool(false), V::Str),
                ]))
            }
            _ => unknown(case),
        }
    });
}

#[test]
fn locale_contexts_are_independent() {
    let german = Locale::new("de", IcuData::Icu76).unwrap();
    let euro = german.with_currency("EUR");
    assert_eq!(german.default_currency(), "USD");
    assert_eq!(euro.default_currency(), "EUR");
    assert_eq!(german.spell(12, None, None).unwrap_err().kind(), ErrorKind::Unsupported);
    assert_eq!(german.spell_ordinal(12).unwrap_err().kind(), ErrorKind::Unsupported);
    assert_eq!(german.ordinal(12).unwrap_err().kind(), ErrorKind::Unsupported);
    assert!(matches!(Locale::new("unknown", IcuData::Icu76), Err(e) if e.kind() == ErrorKind::Unsupported));
}
