//! Laravel string transformations against PHP.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use common::{Case, V, run_group, unknown};
use laravel_rust_format_core::{Result, php::PhpKey, str::*};
use std::fmt::Write as _;

fn strings(value: &V) -> Vec<&str> {
    match value {
        V::Str(string) => vec![string],
        V::List(values) => values.iter().map(V::str).collect(),
        _ => panic!("expected strings"),
    }
}

fn result(value: Result<String>) -> V {
    match value {
        Ok(value) => V::Str(value),
        Err(error) => V::Error {
            class: "ValueError".into(),
            message: error.to_string(),
        },
    }
}

fn hex(bytes: &[u8]) -> V {
    let mut encoded = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        write!(encoded, "{byte:02x}").expect("write to string");
    }
    V::Str(encoded)
}

fn replacement(case: &Case) -> String {
    let subject = case.arg(2).str();
    let case_sensitive = case.opt(3).is_none_or(V::bool);
    match (case.arg(0), case.arg(1)) {
        (V::Str(search), V::Str(value)) => replace_with(search, value, subject, case_sensitive),
        (search, V::Str(value)) => replace_many(&strings(search), Replacements::All(value), subject, case_sensitive),
        (search, values) => replace_many(
            &strings(search),
            Replacements::Each(&strings(values)),
            subject,
            case_sensitive,
        ),
    }
}

fn mode(id: i64) -> CaseMode {
    match id {
        0 => CaseMode::Upper,
        1 => CaseMode::Lower,
        2 => CaseMode::Title,
        3 => CaseMode::Fold,
        4 => CaseMode::UpperSimple,
        5 => CaseMode::LowerSimple,
        6 => CaseMode::TitleSimple,
        7 => CaseMode::FoldSimple,
        _ => panic!("unknown case mode {id}"),
    }
}

#[test]
fn str_transform_matches_php() {
    run_group("str_transform", |case, runtime| {
        let s = |i| case.arg(i).str();
        let int = |i| case.arg(i).int();
        let optional_text = |i| case.opt(i).map(V::str);
        let optional_int = |i| case.opt(i).map(V::int);
        let boolean = |i| case.opt(i).is_some_and(V::bool);

        let value = match case.func.as_str() {
            "append" | "prepend" => {
                let parts: Vec<_> = case.args[1..].iter().map(common::php_values::input).collect();
                if case.func == "append" {
                    append(s(0), &parts)
                } else {
                    prepend(s(0), &parts)
                }
            }
            "camel" => camel(s(0)),
            "kebab" => kebab(s(0)),
            "snake" => optional_text(1).map_or_else(|| snake(s(0)), |delimiter| snake_with(s(0), delimiter)),
            "studly" => studly_with(s(0), boolean(1)),
            "pascal" => pascal_with(s(0), boolean(1)),
            "convert_case" => {
                optional_int(1).map_or_else(|| convert_case(s(0)), |id| convert_case_with(s(0), mode(id)))
            }
            "deduplicate" => match case.opt(1) {
                Some(characters) => return Ok(deduplicate_with(s(0), &strings(characters)).map_or(V::Null, V::Str)),
                None => deduplicate(s(0)),
            },
            "mask" => return Ok(result(mask_with(s(0), s(1), int(2), optional_int(3)))),
            "numbers" => numbers(s(0)),
            "pad_both" => return Ok(result(pad_both_with(s(0), int(1), optional_text(2).unwrap_or(" ")))),
            "pad_left" => return Ok(result(pad_left_with(s(0), int(1), optional_text(2).unwrap_or(" ")))),
            "pad_right" => return Ok(result(pad_right_with(s(0), int(1), optional_text(2).unwrap_or(" ")))),
            "repeat" => return Ok(result(repeat(s(0), int(1)))),
            "replace" => replacement(case),
            "replace_array" => {
                let replacements: Vec<_> = case
                    .arg(1)
                    .list()
                    .iter()
                    .map(|value| (!value.is_null()).then(|| value.str()))
                    .collect();
                return Ok(result(replace_array(s(0), &replacements, s(2))));
            }
            "replace_first" => replace_first(s(0), s(1), s(2)),
            "replace_last" => replace_last(s(0), s(1), s(2)),
            "replace_start" => replace_start(s(0), s(1), s(2)),
            "replace_end" => replace_end(s(0), s(1), s(2)),
            "remove" => remove_with(&strings(case.arg(0)), s(1), case.opt(2).is_none_or(V::bool)),
            "reverse" => reverse(s(0)),
            "swap" => {
                let pairs: Vec<_> = case
                    .arg(0)
                    .map()
                    .iter()
                    .map(|(key, value)| {
                        let key = match key {
                            PhpKey::Int(key) => key.to_string(),
                            PhpKey::String(key) => key.clone(),
                        };
                        (key, value.str())
                    })
                    .collect();
                let borrowed: Vec<_> = pairs.iter().map(|(key, value)| (key.as_str(), *value)).collect();
                swap(&borrowed, s(1))
            }
            "squish" => squish(s(0)),
            "trim" => {
                return Ok(hex(optional_text(1).map_or_else(
                    || trim(s(0)).as_bytes(),
                    |list| trim_with(s(0).as_bytes(), list.as_bytes()),
                )));
            }
            "ltrim" => {
                return Ok(hex(optional_text(1).map_or_else(
                    || ltrim(s(0)).as_bytes(),
                    |list| ltrim_with(s(0).as_bytes(), list.as_bytes()),
                )));
            }
            "rtrim" => {
                return Ok(hex(optional_text(1).map_or_else(
                    || rtrim(s(0)).as_bytes(),
                    |list| rtrim_with(s(0).as_bytes(), list.as_bytes()),
                )));
            }
            "ucwords" => match optional_text(1) {
                Some(separators) => return Ok(ucwords_with(s(0), separators).map_or(V::Null, V::Str)),
                None => ucwords(s(0)),
            },
            "word_count" => {
                return Ok(V::Int(
                    optional_text(1).map_or_else(|| word_count(s(0)), |list| word_count_with(s(0), list.as_bytes()))
                        as i64,
                ));
            }
            "word_wrap" => {
                return Ok(result(word_wrap_with(
                    s(0),
                    optional_int(1).unwrap_or(75),
                    optional_text(2).unwrap_or("\n"),
                    boolean(3),
                )));
            }
            "initials" => initials_with(s(0), boolean(1)),
            "apa" => apa(s(0)),
            "transliterate" => match case.args.get(1) {
                Some(_) => transliterate_with(s(0), optional_text(1)),
                None => transliterate(s(0)),
            },
            "transliterate_strict" => {
                let mut invoked = false;
                let output = transliterate_strict(s(0), optional_text(1), |cleaned| {
                    invoked = true;
                    assert_eq!(Some(cleaned), optional_text(2));
                    Ok(s(3).into())
                });
                assert_eq!(invoked, optional_text(2).is_some());
                return Ok(result(output));
            }
            "to_base64" => to_base64(s(0)),
            "from_base64" => return Ok(from_base64_with(s(0), boolean(1)).map_or(V::Bool(false), |bytes| hex(&bytes))),
            "flush_cache" => {
                flush_cache();
                return Ok(V::Null);
            }
            _ => return unknown(case),
        };
        // Both Debian fixtures use PCRE2 10.45 (Unicode 16). Production
        // PCRE2 10.44 lacks these Garay categories and case equivalences.
        let value = if runtime.icu_major == 76 && case.id.ends_with("-pcre-garay") {
            match case.func.as_str() {
                "ucwords" => upper(&value),
                "replace" => replace_with(s(0), s(1), &upper(s(2)), false),
                "remove" => remove_with(&strings(case.arg(0)), &upper(s(1)), false),
                _ => value,
            }
        } else {
            value
        };

        // PHP 8.5 upgraded mbstring to Unicode 17. Keep production's
        // Unicode 16 mappings in the implementation.
        let value = if runtime.php_minor == 5 {
            match case.id.as_str() {
                "convert_case-beria-0" | "convert_case-beria-4" => value.replace('\u{16ebb}', "\u{16ea0}"),
                "convert_case-beria-1" | "convert_case-beria-3" | "convert_case-beria-5" | "convert_case-beria-7" => {
                    value.replace('\u{16ea0}', "\u{16ebb}")
                }
                "convert_case-double-thorn-0"
                | "convert_case-double-thorn-2"
                | "convert_case-double-thorn-4"
                | "convert_case-double-thorn-6" => value.replace('ꟓ', "꟒"),
                "convert_case-pharyngeal-2" | "convert_case-pharyngeal-6" => value.replace("ʕⳙ", "ʕⳘ"),
                _ => value,
            }
        } else {
            value
        };
        Ok(V::Str(value))
    });
}

#[test]
fn extreme_lengths_only_allocate_the_actual_output() {
    use laravel_rust_format_core::{number, php, str};

    for pad in [str::pad_left_with, str::pad_right_with, str::pad_both_with] {
        assert!(pad("猫", i64::MAX, ".").is_err());
        assert!(pad("猫", i64::MAX, "🦋.").is_err());
    }
    for pad in [str::pad_left, str::pad_right, str::pad_both] {
        assert!(pad("猫", i64::MAX).is_err());
    }
    assert!(php::str_pad("猫", i64::MAX).is_err());
    assert!(php::mb_str_pad("猫", i64::MAX).is_err());
    assert!(php::str_repeat("猫", i64::MAX).is_err());
    assert!(str::repeat("a", i64::MAX).is_err());
    assert_eq!(str::repeat("", i64::MAX).unwrap(), "");
    assert_eq!(str::word_wrap_with("猫 a", i64::MAX, "|", true).unwrap(), "猫 a");
    assert_eq!(
        php::wordwrap_with("猫 a", i64::MAX, "|", true).unwrap(),
        "猫 a".as_bytes()
    );
    assert_eq!(str::mask_with("abc", "🦋", 1, Some(i64::MAX)).unwrap(), "a🦋🦋");
    assert_eq!(str::limit("猫 a", usize::MAX), "猫 a");
    assert_eq!(str::words("猫 a", usize::MAX), "猫 a");
    assert!(number::pairs(i64::MAX, 1).is_err());
}
