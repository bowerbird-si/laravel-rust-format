//! Laravel `Stringable` chains, `preg_split` and `scan` against the PHP fixtures.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use common::{Case, Outcome, V, php_values, unknown};
use laravel_rust_format_core::{
    Result, php,
    str::{self, SplitOptions, SplitPart, Stringable, of},
};
use std::{borrow::Cow, fmt::Write as _};

fn transform<'a>(text: Stringable<'a>, method: &str, args: &[V]) -> Result<Stringable<'a>> {
    let s = |i: usize| args[i].str();
    let n = |i: usize| args[i].int();
    let b = |i: usize| args[i].bool();
    let terms = |i: usize| args[i].list().iter().map(V::str).collect::<Vec<_>>();
    let map = |i: usize| {
        args[i]
            .map()
            .iter()
            .map(|(key, value)| {
                let php::PhpKey::String(key) = key else {
                    panic!("expected a string key")
                };
                (key.as_str(), value.str())
            })
            .collect::<Vec<_>>()
    };
    Ok(match method {
        "after" => text.after(s(0)),
        "afterLast" => text.after_last(s(0)),
        "append" => text.append(&args.iter().map(php_values::input).collect::<Vec<_>>()),
        "ascii" => text.ascii_with(s(0)),
        "before" => text.before(s(0)),
        "beforeLast" => text.before_last(s(0)),
        "between" => text.between(s(0), s(1)),
        "betweenFirst" => text.between_first(s(0), s(1)),
        "camel" => text.camel(),
        "chopEnd" => text.chop_end_any(&terms(0)),
        "chopStart" => text.chop_start_any(&terms(0)),
        "convertCase" => text.convert_case(),
        "counted" => text.counted(args[0].number()),
        "deduplicate" => text.deduplicate(),
        "finish" => text.finish(s(0)),
        "fromBase64" => text.from_base64()?,
        "headline" => text.headline(),
        "initials" => text.initials_with(b(0)),
        "kebab" => text.kebab(),
        "lcfirst" => text.lcfirst(),
        "limit" => {
            let options = str::Limit::new(n(0) as usize).end(s(1));
            text.limit_with(if b(2) { options.preserve_words() } else { options })
        }
        "lower" => text.lower(),
        "ltrim" => text.ltrim(),
        "mask" => text.mask_with(s(0), n(1), Some(n(2)))?,
        "match" => text.match_first(s(0))?,
        #[cfg(feature = "markdown")]
        "markdown" => text.markdown(),
        #[cfg(feature = "markdown")]
        "inlineMarkdown" => text.inline_markdown(),
        "newLine" => text.new_line_with(n(0))?,
        "numbers" => text.numbers(),
        "padBoth" => text.pad_both_with(n(0), s(1))?,
        "padLeft" => text.pad_left_with(n(0), s(1))?,
        "padRight" => text.pad_right_with(n(0), s(1))?,
        "pascal" => text.pascal_with(b(0)),
        "plural" if b(1) => text.plural_with_count(args[0].number()),
        "plural" => text.plural_for(args[0].number()),
        "pluralPascal" => text.plural_pascal(args[0].number()),
        "pluralStudly" => text.plural_studly(args[0].number()),
        "prepend" => text.prepend(&args.iter().map(php_values::input).collect::<Vec<_>>()),
        "remove" if args.len() == 1 => text.remove(s(0)),
        "remove" => text.remove_with(&terms(0), b(1)),
        "repeat" => text.repeat(n(0))?,
        "replace" if matches!(args[0], V::Str(_)) => text.replace_with(s(0), s(1), b(2)),
        "replace" => text.replace_many(&terms(0), str::Replacements::Each(&terms(1)), b(2)),
        "replaceArray" => text.replace_array(s(0), &terms(1).into_iter().map(Some).collect::<Vec<_>>())?,
        "replaceFirst" => text.replace_first(s(0), s(1)),
        "replaceLast" => text.replace_last(s(0), s(1)),
        "replaceStart" => text.replace_start(s(0), s(1)),
        "replaceEnd" => text.replace_end(s(0), s(1)),
        "replaceMatches" => text.replace_matches_with_limit(s(0), s(1), n(2))?,
        "reverse" => text.reverse(),
        "rtrim" => text.rtrim(),
        "singular" => text.singular(),
        "slug" => text.slug_with(str::Slug::new().separator(s(0)).language(Some(s(1))).dictionary(map(2))),
        "snake" => text.snake_with(s(0)),
        "squish" => text.squish(),
        "start" => text.start(s(0)),
        "stripTags" => text.strip_tags_with(s(0)),
        "studly" if args.is_empty() => text.studly(),
        "studly" => text.studly_with(b(0)),
        "substr" => text.substr_with(n(0), Some(n(1))),
        "substrReplace" => text.substr_replace_with(s(0), n(1), Some(n(2))),
        "swap" => text.swap(&map(0)),
        "take" => text.take(n(0)),
        "title" => text.title(),
        "toBase64" => text.to_base64(),
        "transliterate" => text.transliterate_with(Some(s(0))),
        "trim" if !args.is_empty() => text.trim_with(s(0).as_bytes())?,
        "trim" => text.trim(),
        "ucfirst" => text.ucfirst(),
        "ucwords" => text.ucwords_with(s(0))?,
        "upper" => text.upper(),
        "unwrap" => text.unwrap_with(s(0), s(1)),
        "words" => text.words_with(n(0) as usize, s(1)),
        "wordWrap" => text.word_wrap_with(n(0), s(1), b(2))?,
        "wrap" => text.wrap_with(s(0), s(1)),
        "apa" => text.apa(),
        _ => panic!("unknown transform {method}"),
    })
}

fn terminal(text: &Stringable<'_>, method: &str, args: &[V]) -> Result<Option<V>> {
    let s = |i: usize| args[i].str();
    let terms = |i: usize| args[i].list().iter().map(V::str).collect::<Vec<_>>();
    Ok(Some(match method {
        "contains" => V::Bool(text.contains_any_with(&terms(0), args[1].bool())),
        "containsAll" => V::Bool(text.contains_all(&terms(0))),
        "is" => V::Bool(text.is(s(0))),
        "length" => V::Int(text.length() as i64),
        "position" => text
            .position_with(s(0), args[1].int(), None)?
            .map_or(V::Bool(false), |index| V::Int(index as i64)),
        "substrCount" => V::Int(text.substr_count(s(0))? as i64),
        "test" => V::Bool(text.test(s(0))?),
        "matchAll" => strings(text.match_all(s(0))?),
        "ucsplit" => strings(text.ucsplit()),
        "wordCount" => V::Int(text.word_count() as i64),
        "charAt" => text.char_at(args[0].int()).map_or(V::Bool(false), string),
        "parseCallback" => {
            let (class, method) = text.parse_callback_with(Some(s(0)));
            V::List(vec![string(class), method.map_or(V::Null, string)])
        }
        "excerpt" => text.excerpt(s(0)).map_or(V::Null, V::Str),
        "startsWith" => V::Bool(text.starts_with_any(&terms(0))),
        "endsWith" => V::Bool(text.ends_with_any(&terms(0))),
        "doesntContain" => V::Bool(text.doesnt_contain(s(0))),
        "doesntStartWith" => V::Bool(text.doesnt_start_with(s(0))),
        "doesntEndWith" => V::Bool(text.doesnt_end_with(s(0))),
        "isAscii" => V::Bool(text.is_ascii()),
        "isJson" => V::Bool(text.is_json()),
        "isUrl" => V::Bool(text.is_url()),
        "isUuid" => V::Bool(text.is_uuid()),
        "isUlid" => V::Bool(text.is_ulid()),
        "isEmpty" => V::Bool(text.is_empty()),
        "isNotEmpty" => V::Bool(text.is_not_empty()),
        "exactly" => V::Bool(text.exactly(s(0))),
        _ => return Ok(None),
    }))
}

fn chain(text: &str, steps: &[V]) -> Result<V> {
    let mut text = of(text);
    for step in steps {
        let (method, args) = step.list().split_first().unwrap();
        if let Some(result) = terminal(&text, method.str(), args)? {
            return Ok(result);
        }
        text = transform(text, method.str(), args)?;
    }
    Ok(V::Str(text.into_string()))
}

fn string(value: &str) -> V {
    V::Str(value.to_owned())
}

fn strings(values: Vec<&str>) -> V {
    V::List(values.into_iter().map(string).collect())
}

fn hex(value: &[u8]) -> V {
    let mut output = String::new();
    for byte in value {
        write!(output, "{byte:02x}").unwrap();
    }
    V::Str(output)
}

fn split<T>(parts: Vec<SplitPart<T>>, map: impl Fn(T) -> V) -> V {
    V::List(
        parts
            .into_iter()
            .map(|part| match part {
                SplitPart::Text(value) => map(value),
                SplitPart::Offset(value, offset) => V::List(vec![map(value), V::Int(offset)]),
            })
            .collect(),
    )
}

fn evaluate(case: &Case) -> Outcome {
    let s = |i: usize| case.arg(i).str();
    let n = |i: usize| case.arg(i).int();
    let options = || SplitOptions::new(n(2), n(3));
    let err = |error: laravel_rust_format_core::Error| error.to_string();
    Ok(match case.func.as_str() {
        "chain" | "markdown_chain" => chain(s(0), case.arg(1).list()).map_err(err)?,
        "callback_chain" => V::Str(
            of(s(0))
                .trim()
                .when(true, Stringable::upper)
                .when(false, Stringable::lower)
                .unless(false, |s| s.append(&["!"]))
                .pipe(|s| format!("[{s}]"))
                .into_string(),
        ),
        "to_boolean" => V::Bool(of(s(0)).to_boolean()),
        "to_integer" => V::Int(of(s(0)).to_integer_with_base(n(1))),
        "to_float" => V::Float(of(s(0)).to_float()),
        "scan" => match of(s(0)).scan(s(1)) {
            Ok(values) => V::List(values.iter().map(php_values::output).collect()),
            Err(error) => V::Error {
                class: "ValueError".into(),
                message: error.to_string(),
            },
        },
        "preg_split" => match php::preg_split_with(s(0), s(1), options()) {
            Ok(parts) => split(parts, hex),
            Err(error) if error.kind() == laravel_rust_format_core::ErrorKind::InvalidArgument => V::Bool(false),
            Err(error) => return Err(error.to_string()),
        },
        "stringable_split" => split(of(s(0)).split_with(s(1), options()).map_err(err)?, string),
        "split_chars" => strings(of(s(0)).split_chars(n(1)).map_err(err)?),
        "explode" => strings(of(s(0)).explode_with(s(1), n(2)).map_err(err)?),
        _ => return unknown(case),
    })
}

#[test]
fn stringable_matches_php() {
    common::run_group_where(
        "str_stringable",
        |case| cfg!(feature = "markdown") || case.func != "markdown_chain",
        |case, _| evaluate(case),
    );
}

#[test]
fn stringable_borrows_inputs_and_keeps_owned_slice_allocations() {
    let input = "  [été]  ";
    let borrowed = of(input).trim().unwrap_with("[", "]");
    assert!(matches!(Cow::from(borrowed), Cow::Borrowed("été")));

    let owned = String::from(input);
    let allocation = owned.as_ptr();
    let output: String = of(owned).trim().unwrap_with("[", "]").into();
    assert_eq!(output, "été");
    assert_eq!(allocation, output.as_ptr());

    assert!(php::boolval("false"));
    assert!(!of("false").to_boolean());
}

#[test]
fn prepared_split_respects_match_and_output_limits() {
    let limits = str::RegexLimits {
        max_matches: 1,
        ..str::RegexLimits::default()
    };
    let pattern = str::Pattern::with_limits("/,/", limits).unwrap();
    assert!(pattern.split("a,b,c").is_err());
    assert_eq!(
        pattern.split_with("a,b,c", SplitOptions::default().limit(2)).unwrap(),
        [SplitPart::Text("a"), SplitPart::Text("b,c")]
    );
    let limits = str::RegexLimits {
        output: php::Limits::new(4, 2),
        ..str::RegexLimits::default()
    };
    let pattern = str::Pattern::with_limits("/(,)/", limits).unwrap();
    assert!(
        pattern
            .split_with("a,b", SplitOptions::default().delimiter_capture(true))
            .is_err()
    );
    assert!(pattern.split("abcdef").is_err());
    assert!(of("é").split("//").is_err());
    assert!(of("é").scan("%c").is_err());
}
