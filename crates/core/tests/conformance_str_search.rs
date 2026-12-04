//! Laravel string searches and predicates against PHP.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use common::{Case, V, run_group, unknown};
use laravel_rust_format_core::{
    Result,
    php::{PhpArray, PhpValue},
    str::*,
};

fn text(value: impl Into<String>) -> V {
    V::Str(value.into())
}

fn list(value: &V) -> Vec<&str> {
    value.list().iter().map(V::str).collect()
}

fn alternatives(value: &V, single: impl FnOnce(&str) -> V, many: impl FnOnce(&[&str]) -> V) -> V {
    match value {
        V::List(_) => many(&list(value)),
        _ => single(value.str()),
    }
}

fn numeric(result: Result<usize>) -> V {
    match result {
        Ok(value) => V::Int(value as i64),
        Err(error) => V::Error {
            class: "ValueError".into(),
            message: error.to_string(),
        },
    }
}

fn php(value: &V) -> PhpValue {
    match value {
        V::Null => PhpValue::Null,
        V::Int(i) => PhpValue::Int(*i),
        V::Str(value) => PhpValue::String(value.clone()),
        V::List(items) => {
            let mut array = PhpArray::default();
            for entry in items {
                array.append(php(entry)).unwrap();
            }
            PhpValue::Array(array)
        }
        V::Map(items) => {
            let mut array = PhpArray::default();
            for (key, entry) in items {
                array.insert(key.clone(), php(entry));
            }
            PhpValue::Array(array)
        }
        _ => panic!("unexpected fixture value {value:?}"),
    }
}

fn from_php(value: &PhpValue) -> V {
    use laravel_rust_format_core::php::{AsPhpValue, PhpKey, PhpKeyRef};
    match value {
        PhpValue::String(value) => text(value),
        PhpValue::Array(array) => {
            let pairs: Vec<_> = array
                .entries()
                .map(|(key, value)| {
                    let key = match key {
                        PhpKeyRef::Int(key) => PhpKey::Int(key),
                        PhpKeyRef::String(key) => PhpKey::String(key.into()),
                    };
                    (key, from_php(value))
                })
                .collect();
            if pairs
                .iter()
                .enumerate()
                .all(|(index, (key, _))| *key == PhpKey::Int(index as i64))
            {
                V::List(pairs.into_iter().map(|(_, value)| value).collect())
            } else {
                V::Map(pairs)
            }
        }
        _ => panic!("unexpected result {value:?}"),
    }
}

fn replacement(case: &Case) -> V {
    let a = |index| case.arg(index);
    let offset = case.opt(2).unwrap_or(&V::Int(0));
    let count = case.opt(3).unwrap_or(&V::Null);
    if let (V::Str(value), V::Str(replacement), V::Int(offset)) = (a(0), a(1), offset)
        && matches!(count, V::Int(_) | V::Null)
    {
        return text(if case.args.len() == 2 {
            substr_replace(value, replacement)
        } else {
            substr_replace_with(value, replacement, *offset, case.opt(3).map(V::int))
        });
    }
    match substr_replace_values(&php(a(0)), &php(a(1)), &php(offset), &php(count)) {
        Ok(value) => from_php(&value),
        Err(error) => V::Error {
            class: "TypeError".into(),
            message: error.to_string(),
        },
    }
}

#[test]
fn str_search_matches_php() {
    run_group("str_search", |case, runtime| {
        let a = |i| case.arg(i);
        let s = |i| a(i).str();
        let b = V::Bool;
        let ignore = matches!(case.opt(2), Some(V::Bool(true)));
        let text_or_false = |value: Option<&str>| value.map_or(b(false), text);
        let actual = match case.func.as_str() {
            "after" => text(after(s(0), s(1))),
            "after_last" => text(after_last(s(0), s(1))),
            "before" => text(before(s(0), s(1))),
            "before_last" => text(before_last(s(0), s(1))),
            "between" => text(between(s(0), s(1), s(2))),
            "between_first" => text(between_first(s(0), s(1), s(2))),
            "char_at" => text_or_false(char_at(s(0), a(1).int())),
            "chop_start" => alternatives(
                a(1),
                |needle| text(chop_start(s(0), needle)),
                |needles| text(chop_start_any(s(0), needles)),
            ),
            "chop_end" => alternatives(
                a(1),
                |needle| text(chop_end(s(0), needle)),
                |needles| text(chop_end_any(s(0), needles)),
            ),
            "contains" => alternatives(
                a(1),
                |needle| {
                    b(if case.args.len() == 2 {
                        contains(s(0), needle)
                    } else {
                        contains_with(s(0), needle, ignore)
                    })
                },
                |needles| {
                    b(if case.args.len() == 2 {
                        contains_any(s(0), needles)
                    } else {
                        contains_any_with(s(0), needles, ignore)
                    })
                },
            ),
            "contains_all" => b(if case.args.len() == 2 {
                contains_all(s(0), &list(a(1)))
            } else {
                contains_all_with(s(0), &list(a(1)), ignore)
            }),
            "doesnt_contain" => alternatives(
                a(1),
                |needle| {
                    b(if case.args.len() == 2 {
                        doesnt_contain(s(0), needle)
                    } else {
                        doesnt_contain_with(s(0), needle, ignore)
                    })
                },
                |needles| {
                    b(if case.args.len() == 2 {
                        doesnt_contain_any(s(0), needles)
                    } else {
                        doesnt_contain_any_with(s(0), needles, ignore)
                    })
                },
            ),
            "starts_with" => alternatives(
                a(1),
                |needle| b(starts_with(s(0), needle)),
                |needles| b(starts_with_any(s(0), needles)),
            ),
            "doesnt_start_with" => alternatives(
                a(1),
                |needle| b(doesnt_start_with(s(0), needle)),
                |needles| b(doesnt_start_with_any(s(0), needles)),
            ),
            "ends_with" => alternatives(
                a(1),
                |needle| b(ends_with(s(0), needle)),
                |needles| b(ends_with_any(s(0), needles)),
            ),
            "doesnt_end_with" => alternatives(
                a(1),
                |needle| b(doesnt_end_with(s(0), needle)),
                |needles| b(doesnt_end_with_any(s(0), needles)),
            ),
            "position" => {
                let result = if case.args.len() == 2 {
                    Ok(position(s(0), s(1)))
                } else {
                    position_with(s(0), s(1), case.opt(2).map_or(0, V::int), case.opt(3).map(V::str))
                };
                match result {
                    Ok(None) => b(false),
                    Ok(Some(value)) => V::Int(value as i64),
                    Err(error) => numeric(Err(error)),
                }
            }
            "substr" => text(if case.args.len() == 2 {
                substr(s(0), a(1).int())
            } else {
                substr_with(s(0), a(1).int(), case.opt(2).map(V::int))
            }),
            "substr_encoded" => {
                let bytes = match substr_encoded(s(0), a(1).int(), case.opt(2).map(V::int), s(3)) {
                    Ok(bytes) => bytes,
                    Err(error) => return Ok(numeric(Err(error))),
                };
                let mut hex = String::new();
                use std::fmt::Write as _;
                for byte in bytes.iter() {
                    write!(&mut hex, "{byte:02x}").unwrap();
                }
                text(hex)
            }
            "substr_count" => numeric(if case.args.len() == 2 {
                substr_count(s(0), s(1))
            } else {
                substr_count_with(s(0), s(1), a(2).int(), case.opt(3).map(V::int))
            }),
            "substr_replace" => replacement(case),
            "take" => text(take(s(0), a(1).int())),
            "length" => numeric(
                case.opt(1)
                    .map_or_else(|| Ok(length(s(0))), |encoding| length_with(s(0), encoding.str())),
            ),
            "excerpt" => {
                let result = case.opt(2).map_or_else(
                    || excerpt(s(0), s(1)),
                    |options| {
                        excerpt_with(
                            s(0),
                            s(1),
                            options.get("radius").unwrap().number(),
                            options.get("omission").unwrap().str(),
                        )
                    },
                );
                result.map_or(V::Null, text)
            }
            "finish" => text(finish(s(0), s(1))),
            "start" => text(start(s(0), s(1))),
            "wrap" => text(
                case.opt(2)
                    .map_or_else(|| wrap(s(0), s(1)), |after| wrap_with(s(0), s(1), after.str())),
            ),
            "unwrap" => text(
                case.opt(2)
                    .map_or_else(|| unwrap(s(0), s(1)), |after| unwrap_with(s(0), s(1), after.str())),
            ),
            "is" => alternatives(
                a(0),
                |pattern| {
                    b(if case.args.len() == 2 {
                        is(pattern, s(1))
                    } else {
                        is_with(pattern, s(1), ignore)
                    })
                },
                |patterns| {
                    b(if case.args.len() == 2 {
                        is_any(patterns, s(1))
                    } else {
                        is_any_with(patterns, s(1), ignore)
                    })
                },
            ),
            "is_ascii" => b(is_ascii(s(0))),
            "is_json" => b(is_json(s(0))),
            "is_url" => b(case
                .opt(1)
                .map_or_else(|| is_url(s(0)), |protocols| is_url_with(s(0), &list(protocols)))),
            "is_uuid" => b(match case.opt(1) {
                None => is_uuid(s(0)),
                Some(V::Str(version)) if version == "nil" => is_uuid_with(s(0), UuidVersion::Nil),
                Some(V::Str(version)) if version == "max" => is_uuid_with(s(0), UuidVersion::Max),
                Some(V::Int(version)) => is_uuid_with(s(0), UuidVersion::Number(*version)),
                Some(V::Str(_)) => false, // Laravel compares a numbered version with strict equality.
                Some(other) => panic!("unhandled version fixture {other:?}"),
            }),
            "is_ulid" => b(is_ulid(s(0))),
            "counted" => text(counted(
                s(0),
                match a(1) {
                    V::List(values) => values.len() as i64,
                    count => count.int(),
                },
            )),
            "parse_callback" => {
                let (class, method) = if let Some(default) = case.opt(1) {
                    parse_callback_with(s(0), Some(default.str()))
                } else {
                    parse_callback(s(0))
                };
                V::List(vec![text(class), method.map_or(V::Null, text)])
            }
            _ => return unknown(case),
        };

        // PCRE2 10.44 in production uses Unicode 15. U+1C89 and U+1C8A are
        // unassigned there. PCRE2 10.45/10.46 see letters and a caseless pair.
        let difference = match (runtime.php_minor, runtime.icu_major, case.id.as_str()) {
            (4, 72, "is-2603" | "is_url-utf-new-letter") => Some((b(true), b(false))),
            (4, 72, "excerpt-utf-new-caseless-pair") => Some((text("before ᲊ after"), V::Null)),
            _ => None,
        };
        if let Some((rust, php)) = difference {
            assert_eq!(actual, rust);
            Ok(php)
        } else {
            Ok(actual)
        }
    });
}
