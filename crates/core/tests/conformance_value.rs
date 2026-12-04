//! `PhpNumber::from_numeric_str` against PHP's numeric-string rules.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use common::{V, run_group, unknown};
use laravel_rust_format_core::PhpNumber;

#[test]
fn value_matches_php() {
    run_group("value", |case, _runtime| match case.func.as_str() {
        "numeric" => Ok(match PhpNumber::from_numeric_str(case.arg(0).str()) {
            Some(PhpNumber::Int(i)) => V::Int(i),
            Some(PhpNumber::Float(f)) => V::Float(f),
            None => V::Null,
        }),
        _ => unknown(case),
    });
}
