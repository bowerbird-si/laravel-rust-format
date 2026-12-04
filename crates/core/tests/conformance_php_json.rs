//! PHP JSON encoding and Laravel Js output against PHP.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use common::{
    V,
    php_values::{input, php_outcome},
    run_group, unknown,
};
use laravel_rust_format_core::{
    js,
    php::{self, AsPhpValue, JsonFlags, PhpArray, PhpKeyRef, PhpKind, PhpValue},
};

#[test]
fn php_json_matches_php() {
    run_group("php_json", |case, _| {
        let (value, flags) = match case.func.as_str() {
            "json_encode" => (input(case.arg(0)), JsonFlags::from_bits(case.arg(1).int() as u32)),
            "json_encode_bytes" => {
                let hex = case.arg(0).str();
                let bytes: Vec<_> = (0..hex.len())
                    .step_by(2)
                    .map(|index| u8::from_str_radix(&hex[index..index + 2], 16).unwrap())
                    .collect();
                let flags = JsonFlags::from_bits(case.arg(1).int() as u32);
                return php_outcome(php::json_encode_bytes(&bytes, flags).map(V::Str));
            }
            "json_encode_with" | "js_from" | "js_from_object" => {
                let flags = JsonFlags::from_bits(case.arg(1).int() as u32);
                let depth = case.arg(2).int();
                let result = match case.func.as_str() {
                    "js_from_object" => {
                        let object = Object(
                            case.arg(0)
                                .list()
                                .iter()
                                .map(|pair| {
                                    let pair = pair.list();
                                    (pair[0].str().to_owned(), input(&pair[1]))
                                })
                                .collect(),
                        );
                        js::from(&object, flags, depth)
                    }
                    "js_from" => js::from(&input(case.arg(0)), flags, depth),
                    _ if case.id == "json_encode_with-recursive-partial" => {
                        php::json_encode_with(&Recursive, flags, depth)
                    }
                    _ => php::json_encode_with(&input(case.arg(0)), flags, depth),
                };
                return php_outcome(result.map(V::Str));
            }
            "json_depth" => {
                let mut value = PhpValue::Null;
                for _ in 0..case.arg(0).int() {
                    let mut array = PhpArray::default();
                    array.append(value).unwrap();
                    value = PhpValue::Array(array);
                }
                (value, JsonFlags::NONE)
            }
            _ => return unknown(case),
        };
        php_outcome(php::json_encode(&value, flags).map(V::Str))
    });
}

struct Object(Vec<(String, PhpValue)>);

impl AsPhpValue for Object {
    type Element = PhpValue;

    fn kind(&self) -> PhpKind<'_> {
        PhpKind::Array(self.0.len())
    }

    fn entries(&self) -> impl Iterator<Item = (PhpKeyRef<'_>, &PhpValue)> {
        self.0.iter().map(|(key, value)| (PhpKeyRef::String(key), value))
    }

    fn is_json_object(&self) -> bool {
        true
    }
}

struct Recursive;

impl AsPhpValue for Recursive {
    type Element = Self;

    fn kind(&self) -> PhpKind<'_> {
        PhpKind::Array(1)
    }

    fn entries(&self) -> impl Iterator<Item = (PhpKeyRef<'_>, &Self)> {
        std::iter::once((PhpKeyRef::Int(0), self))
    }
}
