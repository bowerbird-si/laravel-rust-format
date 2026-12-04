//! Laravel English inflection against PHP-generated fixtures.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use common::{V, run_group, unknown};
use laravel_rust_format_core::PhpNumber;
use laravel_rust_format_core::str::{plural, plural_pascal, plural_studly, plural_with_count, pluralize, singular};

// Laravel calls count() on arrays and Countable objects. The Rust API takes the resulting length.
fn count(value: &V) -> PhpNumber {
    match value {
        V::List(items) => items.len().into(),
        V::Map(entries) => entries.len().into(),
        _ => value.number(),
    }
}

#[test]
fn str_plural_matches_php() {
    run_group("str_plural", |case, runtime| {
        let value = case.arg(0).str();
        let actual = match case.func.as_str() {
            "plural" => plural(value, count(case.arg(1))),
            "pluralize" => pluralize(value),
            "singular" => singular(value),
            "plural_studly" => plural_studly(value, count(case.arg(1))),
            "plural_pascal" => plural_pascal(value, count(case.arg(1))),
            "plural_prepend" => plural_with_count(value, count(case.arg(1))),
            _ => return unknown(case),
        };
        // mbstring's case data are part of the PHP runtime, independent of ICU.
        // PHP 8.5 knows the case of Unicode 17 Western Cham and newer Latin letters.
        // The Rust port follows PHP 8.4, where those characters have no case mapping.
        let actual = if runtime.php_minor == 5 && case.func == "pluralize" {
            match value {
                "꟏X" => {
                    assert_eq!(actual, "꟏XES");
                    "꟏Xes".to_owned()
                }
                "XX꟏" => {
                    assert_eq!(actual, "XX꟏S");
                    "XX꟏s".to_owned()
                }
                "𖺻Y" => {
                    assert_eq!(actual, "𖺻IES");
                    "𖺻ies".to_owned()
                }
                _ => actual,
            }
        } else {
            actual
        };
        Ok(V::Str(actual))
    });
}
