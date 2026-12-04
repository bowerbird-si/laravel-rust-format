//! Carbon relative-time wording against PHP.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use common::{Case, V, run_group, unknown};
use laravel_rust_format_core::carbon::{DiffForHumans, DiffSyntax, Locale, Relative, diff_for_humans};

fn syntax(value: &V) -> DiffSyntax {
    match value.int() {
        0 => DiffSyntax::Auto,
        1 => DiffSyntax::Absolute,
        2 => DiffSyntax::RelativeToNow,
        _ => DiffSyntax::RelativeToOther,
    }
}

fn options<'a>(input: &'a V, skip: &'a [&'a str]) -> DiffForHumans<'a> {
    let mut builder = DiffForHumans::new().skip(skip);
    if let Some(value) = input.get("syntax") {
        builder = builder.syntax(syntax(value));
    }
    if input.get("short").is_some_and(V::bool) {
        builder = builder.short();
    }
    if input.get("aUnit").is_some_and(V::bool) {
        builder = builder.a_unit();
    }
    if let Some(value) = input.get("parts") {
        builder = builder.parts(value.int() as i32);
    }
    if let Some(value) = input.get("options") {
        builder = builder.options(value.int() as u32);
    }
    if let Some(value) = input.get("minimumUnit") {
        builder = builder.minimum_unit(value.str());
    }
    match input.get("join") {
        Some(V::Bool(true)) => builder.join(),
        Some(V::Str(glue)) => builder.join_with(glue),
        Some(V::List(glue)) => builder.join_with_last(glue[0].str(), glue[1].str()),
        _ => builder,
    }
}

fn diff(case: &Case) -> laravel_rust_format_core::Result<String> {
    let date = case.arg(0).zoned();
    let (other, params) = match case.opt(1) {
        Some(map @ V::Map(_)) => (map.get("other"), Some(map)),
        value => (value, case.opt(2)),
    };
    let other = other.map(V::zoned);
    let reference = match &other {
        Some(other) => Relative::To(other),
        None => Relative::Now(case.now_zoned()),
    };
    match params {
        Some(map @ V::Map(_)) => {
            let skip: Vec<&str> = match map.get("skip") {
                Some(V::Str(name)) => vec![name],
                Some(V::List(names)) => names.iter().map(V::str).collect(),
                _ => vec![],
            };
            let builder = options(map, &skip);
            let builder = if case.func == "diff_for_humans_localized" {
                builder.locale(Locale::new(case.arg(3).str()))
            } else {
                builder
            };
            if case.func == "diff_for_humans_join_callback" {
                builder
                    .join_using(&|parts| format!("[{}]", parts.join(" | ")))
                    .apply(date, reference)
            } else {
                builder.apply(date, reference)
            }
        }
        Some(value) => {
            let mut builder = DiffForHumans::new().syntax(syntax(value));
            if case.opt(3).is_some_and(V::bool) {
                builder = builder.short();
            }
            if let Some(value) = case.opt(4) {
                builder = builder.parts(value.int().clamp(1, 7) as i32);
            }
            if let Some(value) = case.opt(5) {
                builder = builder.options(value.int() as u32);
            }
            builder.apply(date, reference)
        }
        None => diff_for_humans(date, reference),
    }
}

#[test]
fn carbon_diff_matches_php() {
    run_group("carbon_diff", |case, _runtime| match case.func.as_str() {
        "diff_for_humans" | "diff_for_humans_join_callback" | "diff_for_humans_localized" => match diff(case) {
            Ok(value) => Ok(V::Str(value)),
            Err(error) if case.func == "diff_for_humans_localized" && error.message().starts_with("Carbon locale ") => {
                Ok(V::Error {
                    class: "Symfony\\Component\\Translation\\Exception\\InvalidArgumentException".into(),
                    message: error.to_string(),
                })
            }
            Err(error) => Err(error.to_string()),
        },
        _ => unknown(case),
    });
}
