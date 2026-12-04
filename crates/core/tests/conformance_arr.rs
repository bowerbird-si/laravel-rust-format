//! Laravel `Arr::join` and `Collection::join` against the PHP fixtures.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use common::{
    V,
    php_values::{input, output, php_outcome},
    run_group, unknown,
};
use laravel_rust_format_core::{ErrorKind, arr};

#[test]
fn joins_match_laravel() {
    run_group("arr", |case, _| {
        let items = input(case.arg(0));
        let glue = case.arg(1).str();
        let result = match (case.func.as_str(), case.opt(2)) {
            ("arr_join", None) => arr::join(&items, glue).map(V::Str),
            ("arr_join", Some(final_glue)) => arr::join_with(&items, glue, final_glue.str()).map(|item| output(&item)),
            ("collection_join", None) => arr::collection_join(&items, glue).map(V::Str),
            ("collection_join", Some(final_glue)) => {
                arr::collection_join_with(&items, glue, final_glue.str()).map(|item| output(&item))
            }
            _ => return unknown(case),
        };
        match result {
            Err(error) if error.kind() == ErrorKind::InvalidArgument => Ok(V::Error {
                class: "InvalidArgumentException".into(),
                message: error.to_string(),
            }),
            result => php_outcome(result),
        }
    });
}
