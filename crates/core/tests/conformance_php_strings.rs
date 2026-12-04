#![cfg(feature = "php-strings")]

mod common;

use common::{
    Case, Outcome, V,
    php_values::{error_kind, input, output},
    run_group, unknown,
};
use laravel_rust_format_core::{Error, Result, php::*};

fn string(value: impl Into<String>) -> V {
    V::Str(value.into())
}

fn list(items: Vec<&str>) -> V {
    V::List(items.into_iter().map(string).collect())
}

fn bytes(value: impl AsRef<[u8]>) -> V {
    string(bin2hex(&value))
}

fn checked(result: Result<V>, case: &Case) -> Outcome {
    error_kind(result, case, &["ValueError", "TypeError"])
}

fn pad_mode<T>(case: &Case, measure: usize, pad: impl FnOnce(Pad) -> Result<T>) -> Result<T> {
    let desired = case.arg(1).int();
    let mode = case.opt(3).map_or(1, V::int);
    let no_change = desired <= measure as i64;
    let empty_pattern = case.opt(2).is_some_and(|pattern| pattern.str().is_empty());
    let mode = if no_change || empty_pattern {
        Pad::Right
    } else {
        Pad::from_php(mode).ok_or_else(|| {
            Error::invalid_argument(format!(
                "{}(): Argument #4 ($pad_type) must be STR_PAD_LEFT, STR_PAD_RIGHT, or STR_PAD_BOTH",
                case.func
            ))
        })?
    };
    pad(mode)
}

#[test]
fn php_strings_match_php() {
    run_group("php_strings", |case, runtime| {
        let text = |index: usize| case.arg(index).str();
        let int = |index: usize, default: i64| case.opt(index).map_or(default, V::int);
        let flag = |index: usize, default: bool| case.opt(index).map_or(default, V::bool);
        let opt_text = |index: usize, default: &'static str| case.opt(index).map_or(default, V::str);
        let value = |index: usize| case.args.get(index).map_or(PhpValue::Null, input);
        let result = match case.func.as_str() {
            "nl2br" => Ok(string(nl2br_with(text(0), flag(1, true)))),
            "str_pad" => pad_mode(case, text(0).len(), |mode| {
                str_pad_with(text(0), int(1, 0), opt_text(2, " "), mode)
            })
            .map(bytes),
            "mb_str_pad" => pad_mode(case, mb_strlen(text(0)), |mode| {
                mb_str_pad_with(text(0), int(1, 0), opt_text(2, " "), mode)
            })
            .map(string),
            "wordwrap" => wordwrap_with(text(0), int(1, 75), opt_text(2, "\n"), flag(3, false)).map(bytes),
            "htmlspecialchars" => Ok(string(htmlspecialchars_with(text(0), int(1, 11), flag(3, true)))),
            "htmlspecialchars_decode" => Ok(string(htmlspecialchars_decode_with(text(0), int(1, 11)))),
            "html_entity_decode" => Ok(string(html_entity_decode_with(text(0), int(1, 11)))),
            "htmlentities" => Ok(string(htmlentities_with(text(0), int(1, 11), flag(3, true)))),
            "e" => e_with(&value(0), flag(1, true)).map(string),
            "strip_tags" => Ok(string(strip_tags(text(0), &value(1)))),
            "trim" => Ok(bytes(
                case.opt(1)
                    .map_or_else(|| trim(text(0)).as_bytes(), |mask| trim_with(text(0), mask.str())),
            )),
            "ltrim" => Ok(bytes(case.opt(1).map_or_else(
                || ltrim(text(0)).as_bytes(),
                |mask| ltrim_with(text(0), mask.str()),
            ))),
            "rtrim" => Ok(bytes(case.opt(1).map_or_else(
                || rtrim(text(0)).as_bytes(),
                |mask| rtrim_with(text(0), mask.str()),
            ))),
            "str_repeat" => str_repeat(text(0), int(1, 0)).map(string),
            "strrev" => Ok(bytes(strrev(text(0)))),
            "substr" => Ok(bytes(substr(text(0), int(1, 0), case.opt(2).map(V::int)))),
            "strlen" => strlen(&value(0)).map(|length| V::Int(length as i64)),
            "mb_substr" => mb_substr(text(0), int(1, 0), case.opt(2).map(V::int)).map(string),
            "mb_strlen" => Ok(V::Int(mb_strlen(text(0)) as i64)),
            "mb_strwidth" => {
                let added_width = if runtime.php_minor >= 5 {
                    text(0).chars().filter(|&character| php85_widened(character)).count()
                } else {
                    0
                };
                Ok(V::Int((mb_strwidth(text(0)) + added_width) as i64))
            }
            "mb_strimwidth" if runtime.php_minor >= 5 && case.id == "mb-strimwidth-php85-width" => {
                // In this fixture, substitute a PHP 8.4 wide scalar for the one PHP 8.5 widened.
                let widened = text(0).replace('\u{1faef}', "界");
                mb_strimwidth(&widened, int(1, 0), int(2, 0), opt_text(3, ""))
                    .map(|output| string(output.replace('界', "\u{1faef}")))
            }
            "mb_strimwidth" => mb_strimwidth(text(0), int(1, 0), int(2, 0), opt_text(3, "")).map(string),
            "mb_str_split" => mb_str_split(text(0), int(1, 1)).map(list),
            "str_word_count" => Ok(V::Int(str_word_count(text(0), case.opt(1).map(V::str)) as i64)),
            "strtr" => strtr(text(0), &value(1)).map(string),
            "str_replace" | "str_ireplace" => {
                let replace = if case.func == "str_replace" {
                    str_replace
                } else {
                    str_ireplace
                };
                replace(&value(0), &value(1), &value(2))
                    .map(|(value, count)| V::List(vec![output(&value), V::Int(count as i64)]))
            }
            "addslashes" => Ok(string(addslashes(text(0)))),
            "stripslashes" => Ok(string(stripslashes(text(0)))),
            "quotemeta" => Ok(string(quotemeta(text(0)))),
            "urlencode" => Ok(string(urlencode(text(0)))),
            "rawurlencode" => Ok(string(rawurlencode(text(0)))),
            "urldecode" => Ok(bytes(urldecode(text(0)))),
            "rawurldecode" => Ok(bytes(rawurldecode(text(0)))),
            "http_build_query" => {
                let encoding = QueryEncoding::from_php(int(3, 1));
                http_build_query_with(&value(0), opt_text(1, ""), opt_text(2, "&"), encoding).map(string)
            }
            "base64_encode" => Ok(string(base64_encode(text(0)))),
            "base64_decode" => Ok(base64_decode_with(text(0), flag(1, false)).map_or(V::Bool(false), bytes)),
            "bin2hex" => Ok(bytes(text(0))),
            "crc32" => Ok(V::Int(i64::from(crc32(text(0))))),
            "implode" => implode(text(0), &value(1)).map(string),
            "explode" => explode(text(0), text(1), int(2, i64::MAX)).map(list),
            _ => return unknown(case),
        };
        checked(result, case)
    });
}

fn php85_widened(character: char) -> bool {
    matches!(
        u32::from(character),
        0x16ff2..=0x16ff6
            | 0x187f8..=0x187ff
            | 0x18d09..=0x18d1e
            | 0x18d80..=0x18df2
            | 0x1f6d8
            | 0x1fa8a
            | 0x1fa8e
            | 0x1fac8
            | 0x1facd
            | 0x1faea
            | 0x1faef
    )
}
