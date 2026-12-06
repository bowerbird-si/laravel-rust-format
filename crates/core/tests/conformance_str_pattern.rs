//! PHP regex, Markdown and identifier conformance.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

#[cfg(any(feature = "random", feature = "markdown"))]
use common::Case;
#[cfg(feature = "random")]
use common::Outcome;
use common::{V, run_group_where, unknown};
use laravel_rust_format_core::{ErrorKind, Result, str::*};
#[cfg(feature = "markdown")]
use std::collections::BTreeMap;
#[cfg(any(feature = "random", feature = "markdown"))]
use std::collections::HashSet;

#[test]
fn php_utf_word_classes_include_nonspacing_marks() {
    // Mn joins a word, as does Pc. A spacing combining mark (Mc) does not.
    let subject = "يوسُف e\u{0301} q\u{203f}r क\u{093e}";
    let words = ["يوسُف", "e\u{0301}", "q\u{203f}r", "क"];
    assert_eq!(match_all(r"~\b\w+\b~u", subject).unwrap(), words);
    assert_eq!(match_all(r"~[\w]+~xu", subject).unwrap(), words);
    assert_eq!(match_all(r"~\w+~", subject).unwrap(), ["e", "q", "r"]);
}

#[test]
fn str_pattern_matches_php_with_documented_limits() {
    #[cfg(feature = "markdown")]
    let differences: BTreeMap<String, BTreeMap<String, String>> = serde_json::from_str(include_str!(
        "../../../conformance/tools/str_pattern_markdown_differences.json"
    ))
    .unwrap();
    #[cfg(feature = "markdown")]
    let mut exercised_differences = HashSet::new();
    run_group_where(
        "str_pattern",
        |case| match case.func.as_str() {
            "markdown" | "inline_markdown" => cfg!(feature = "markdown"),
            function if function.ends_with("_properties") => cfg!(feature = "random"),
            _ => true,
        },
        |case, runtime| {
            let any_patterns = |index| match case.arg(index) {
                V::Str(pattern) => vec![pattern.as_str()],
                V::List(patterns) => patterns.iter().map(V::str).collect(),
                other => panic!("expected a string or list of patterns, got {other:?}"),
            };
            let strings = |index| case.arg(index).list().iter().map(V::str).collect::<Vec<_>>();
            let arg = |index| case.arg(index).str();
            let limit = |index| case.arg(index).int();
            let text = |value: Result<String>| value.map(V::Str).map_err(|error| error.to_string());
            let actual = match case.func.as_str() {
                "match_first" => text(match_first(arg(0), arg(1)).map(str::to_owned)),
                "match_all" => match_all(arg(0), arg(1))
                    .map(|hits| V::List(hits.into_iter().map(|hit| V::Str(hit.to_owned())).collect()))
                    .map_err(|error| error.to_string()),
                "is_match" => is_match(any_patterns(0).as_slice(), arg(1))
                    .map(V::Bool)
                    .map_err(|e| e.to_string()),
                "replace_matches" => text(replace_matches_with_limit(
                    any_patterns(0).as_slice(),
                    arg(1),
                    arg(2),
                    limit(3),
                )),
                "replace_matches_many" => text(replace_matches_many(&strings(0), &strings(1), arg(2), limit(3))),
                "replace_matches_callback" => text(replace_matches_with(
                    any_patterns(0).as_slice(),
                    arg(1),
                    limit(2),
                    |hit| {
                        Ok(format!(
                            "{}[{}|{}|{}]",
                            hit.name("word")?.unwrap_or("~"),
                            hit.get(0)?.unwrap(),
                            hit.get(1)?.unwrap_or("~"),
                            hit.get(2)?.unwrap_or("~")
                        ))
                    },
                )),
                "match_first_limit" => {
                    let error = match_first(arg(0), arg(1)).expect_err("explicit regex limit");
                    let (kind, oracle) = match case.id.as_str() {
                        "byte-output" => (ErrorKind::Unsupported, [V::Bool(true), V::Str("c3".into())]),
                        "modifier-anchored" | "modifier-dollar-end" => {
                            (ErrorKind::Unsupported, [V::Bool(true), V::Str("".into())])
                        }
                        _ => (ErrorKind::InvalidArgument, [V::Bool(false), V::Str("".into())]),
                    };
                    assert_eq!(error.kind(), kind);
                    Ok(V::List(oracle.into()))
                }
                #[cfg(feature = "random")]
                "random_properties" => random_properties(case),
                #[cfg(feature = "random")]
                "password_properties" => password_properties(case),
                #[cfg(feature = "random")]
                "uuid_properties" | "ordered_uuid_properties" | "uuid7_properties" | "ulid_properties" => {
                    id_properties(case)
                }
                #[cfg(feature = "markdown")]
                "markdown" | "inline_markdown" => {
                    let actual = render_markdown(case);
                    if let Some(known) = differences.get(&case.id) {
                        assert_eq!(&known["php"], case.out.str(), "PHP output changed for {}", case.id);
                        assert_eq!(actual, known["rust"], "Rust output changed for {}", case.id);
                        assert_ne!(actual, case.out.str(), "documented mismatch closed for {}", case.id);
                        exercised_differences.insert(case.id.clone());
                        Ok(V::Str(known["php"].clone()))
                    } else {
                        Ok(V::Str(actual))
                    }
                }
                _ => unknown(case),
            }?;

            // Debian's external PCRE2 10.45 puts U+00B7 in 16 additional
            // Script_Extensions sets. In byte mode it sees B7 inside UTF-8 η.
            let byte_difference = match case.id.as_str() {
                "regex-08-00"
                | "regex-08-01"
                | "regex-08-02"
                | "regex-08-03"
                | "regex-08-04"
                | "regex-08-05"
                | "regex-08-06"
                | "regex-08-07"
                | "regex-byte-script-ucp"
                | "regex-byte-script-latin"
                | "regex-byte-script-comment" => Some((V::Bool(false), V::Bool(true))),
                "regex-byte-script-negated-caret" => Some((V::Bool(true), V::Bool(false))),
                "regex-byte-script-capture" => Some((V::Str("".into()), V::Str("η".into()))),
                "regex-byte-script-class" => Some((V::List(vec![]), V::List(vec![V::Str("η".into())]))),
                "regex-byte-script-replace" => Some((V::Str("η".into()), V::Str("X".into()))),
                "regex-byte-script-negated" => Some((V::Str("X".into()), V::Str("η".into()))),
                _ => None,
            };
            let difference = match (runtime.icu_major, case.id.as_str()) {
                (76, _) => byte_difference,
                // Production's PCRE2 10.44 uses Unicode 15. Rust's PCRE2 uses
                // Unicode 16 in UTF mode, including the new Cyrillic case pair.
                (72, "regex-utf-middle-dot" | "regex-utf-new-letter" | "regex-utf-new-caseless-pair") => {
                    Some((V::Bool(true), V::Bool(false)))
                }
                _ => None,
            };
            if let Some((rust, php)) = difference {
                assert_eq!(actual, rust);
                Ok(php)
            } else {
                Ok(actual)
            }
        },
    );
    #[cfg(feature = "markdown")]
    assert_eq!(exercised_differences.len(), differences.len());
}

#[cfg(feature = "random")]
fn bools<const N: usize>(checks: [bool; N]) -> V {
    V::List(checks.into_iter().map(V::Bool).collect())
}

#[cfg(feature = "random")]
fn random_properties(case: &Case) -> Outcome {
    let len = case.opt(0).map_or(16, V::int);
    let mut checks = [true; 2];
    for _ in 0..24 {
        let value = random(len).map_err(|error| error.to_string())?;
        checks[0] &= value.len() as i64 == len.max(0);
        checks[1] &= value.bytes().all(|byte| byte.is_ascii_alphanumeric());
    }
    Ok(bools(checks))
}

#[cfg(feature = "random")]
fn password_properties(case: &Case) -> Outcome {
    let options = if case.args.is_empty() {
        PasswordOptions::default()
    } else {
        PasswordOptions {
            length: case.arg(0).int(),
            letters: case.arg(1).bool(),
            numbers: case.arg(2).bool(),
            symbols: case.arg(3).bool(),
            spaces: case.arg(4).bool(),
        }
    };
    let allowed: Vec<&[u8]> = [
        (
            options.letters,
            b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ".as_slice(),
        ),
        (options.numbers, b"0123456789".as_slice()),
        (options.symbols, b"~!#$%^&*()-_.,<>?/\\{}[]|:;".as_slice()),
        (options.spaces, b" ".as_slice()),
    ]
    .into_iter()
    .filter_map(|(enabled, pool)| enabled.then_some(pool))
    .collect();
    let mut checks = [true; 3];
    for _ in 0..24 {
        let value = match if case.args.is_empty() {
            password()
        } else {
            password_with(options)
        } {
            Ok(value) => value,
            Err(error) if allowed.is_empty() && error.kind() == ErrorKind::InvalidArgument => {
                return Ok(V::Error {
                    class: "InvalidArgumentException".to_owned(),
                    message: error.to_string(),
                });
            }
            Err(error) => return Err(error.to_string()),
        };
        let length = options.length.max(0) as usize;
        let present = allowed
            .iter()
            .filter(|pool| value.bytes().any(|byte| pool.contains(&byte)))
            .count();
        checks[0] &= value.len() == length;
        checks[1] &= value
            .bytes()
            .all(|byte| allowed.iter().any(|pool| pool.contains(&byte)));
        checks[2] &= present == length.min(allowed.len());
    }
    Ok(bools(checks))
}

#[cfg(feature = "random")]
const CROCKFORD: &[u8] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

#[cfg(feature = "random")]
fn id_properties(case: &Case) -> Outcome {
    let mut generator = StrGenerator::system();
    let time = case
        .opt(0)
        .map_or("2026-12-04T11:22:33.456789+01:00", V::str)
        .parse::<jiff::Timestamp>()
        .unwrap();
    let is_ulid = case.func == "ulid_properties";
    let is_ordered = case.func == "ordered_uuid_properties";
    let is_v7 = case.func == "uuid7_properties";
    let mut ids = Vec::new();
    for _ in 0..24 {
        let generated = match case.func.as_str() {
            "uuid_properties" => uuid(),
            "ordered_uuid_properties" => ordered_uuid(time),
            "uuid7_properties" => generator.uuid7(time),
            "ulid_properties" => generator.ulid(time),
            _ => unreachable!(),
        };
        match generated {
            Ok(id) => ids.push(id),
            Err(error)
                if is_ulid && time < jiff::Timestamp::UNIX_EPOCH && error.kind() == ErrorKind::InvalidArgument =>
            {
                return Ok(V::Error {
                    class: "Symfony\\Component\\Uid\\Exception\\InvalidArgumentException".to_owned(),
                    message: error.to_string(),
                });
            }
            Err(error) => return Err(error.to_string()),
        }
    }
    let unique = ids.iter().collect::<HashSet<_>>().len() == ids.len();
    let increasing = ids.windows(2).all(|pair| pair[0] < pair[1]);
    if is_ulid {
        let format = ids.iter().all(|id| {
            id.len() == 26
                && matches!(id.as_bytes()[0], b'0'..=b'7')
                && id.bytes().all(|byte| CROCKFORD.contains(&byte))
        });
        let prefix = ids.iter().all(|id| {
            id.bytes().take(10).fold(0_i64, |number, byte| {
                number * 32 + CROCKFORD.iter().position(|&candidate| candidate == byte).unwrap() as i64
            }) == time.as_millisecond()
        });
        return Ok(bools([unique, format, prefix, increasing]));
    }

    let version = if is_v7 { b'7' } else { b'4' };
    let format = ids.iter().all(|id| {
        id.len() == 36
            && id.bytes().enumerate().all(|(index, byte)| match index {
                8 | 13 | 18 | 23 => byte == b'-',
                14 => byte == version,
                19 => b"89ab".contains(&byte),
                _ => matches!(byte, b'0'..=b'9' | b'a'..=b'f'),
            })
    });
    let prefix = |ticks| {
        ids.iter()
            .all(|id| i64::from_str_radix(&id[..13].replace('-', ""), 16).unwrap() == ticks)
    };
    if is_v7 {
        Ok(bools([unique, format, prefix(time.as_millisecond()), increasing]))
    } else if is_ordered {
        Ok(bools([unique, format, prefix(time.as_microsecond() / 10)]))
    } else {
        Ok(bools([unique, format]))
    }
}

#[cfg(feature = "markdown")]
fn render_markdown(case: &Case) -> String {
    let options = MarkdownOptions::default()
        .html_input(match case.opt(1).map_or("allow", V::str) {
            "allow" => HtmlInput::Allow,
            "escape" => HtmlInput::Escape,
            "strip" => HtmlInput::Strip,
            other => panic!("unknown HTML input mode {other}"),
        })
        .allow_unsafe_links(case.opt(2).is_none_or(V::bool))
        .soft_break(case.opt(3).map_or("\n", V::str));
    match case.func.as_str() {
        "markdown" => markdown_with(case.arg(0).str(), &options),
        "inline_markdown" => inline_markdown_with(case.arg(0).str(), &options),
        _ => unreachable!(),
    }
}

#[cfg(feature = "random")]
#[test]
fn identifier_sequences_are_scoped_and_cross_boundaries() {
    let epoch = jiff::Timestamp::UNIX_EPOCH;
    let later = jiff::Timestamp::new(0, 1_000_000).unwrap();
    let mut generator = StrGenerator::new(|bytes: &mut [u8]| {
        bytes.fill(255);
        Ok(())
    });
    assert_eq!(generator.uuid().unwrap(), "ffffffff-ffff-4fff-bfff-ffffffffffff");
    assert_eq!(generator.uuid7(epoch).unwrap(), "00000000-0000-7fff-bfff-ffffffffffff");
    assert_eq!(generator.uuid7(epoch).unwrap(), "00000000-0001-7fff-bfff-ffffffffffff");
    assert_eq!(generator.ulid(epoch).unwrap(), "0000000000ZZZZZZZZZZZZZZZZ");
    assert_eq!(generator.ulid(epoch).unwrap(), "0000000001ZZZZZZZZZZZZZZZZ");

    let mut generator = StrGenerator::new(|bytes: &mut [u8]| {
        bytes.fill(0);
        Ok(())
    });
    let first = generator.uuid7(epoch).unwrap();
    assert!(first < generator.uuid7(later).unwrap());
    assert_eq!(first, generator.uuid7(epoch).unwrap());
    assert!(generator.ordered_uuid(epoch).unwrap() < generator.ordered_uuid(later).unwrap());
}
