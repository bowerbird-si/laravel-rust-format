//! Laravel string casing and limits against PHP.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use common::{Runtime, V, run_group, unknown};
use laravel_rust_format_core::str::{
    Limit, headline, lcfirst, limit, limit_with, lower, title, ucfirst, ucsplit, upper, words, words_with,
};

// The Debian PHP fixture builds link PCRE2 10.45, which adds these Unicode 16
// uppercase letters to Lu. The pinned FrankenPHP image bundles PCRE2 10.44.
fn uses_pcre_16(runtime: Runtime) -> bool {
    runtime.icu_major == 76 && matches!(runtime.php_minor, 4 | 5)
}

fn new_uppercase_letter(c: char) -> bool {
    matches!(c, 'Ᲊ' | 'Ɤ' | 'Ꟍ' | 'Ꟛ' | 'Ƛ' | '\u{10d50}'..='\u{10d65}')
}

fn ucsplit_pcre_16(value: &str) -> Vec<&str> {
    ucsplit(value)
        .into_iter()
        .flat_map(|piece| {
            let cuts = piece
                .char_indices()
                .filter_map(|(offset, c)| (offset > 0 && new_uppercase_letter(c)).then_some(offset));
            let bounds = std::iter::once(0).chain(cuts).chain(std::iter::once(piece.len()));
            let mut start = 0;
            bounds.skip(1).map(move |end| {
                let part = &piece[start..end];
                start = end;
                part
            })
        })
        .collect()
}

fn headline_pcre_16(value: &str) -> String {
    // Whitespace-separated parts follow the same path on both versions.
    // If there's a single part, pre-split it with the newer uppercase category.
    let mut parts = value
        .split(|c: char| c.is_whitespace() || c == '\u{180e}')
        .filter(|part| !part.is_empty());
    if let Some(part) = parts.next()
        && parts.next().is_none()
        && part.chars().any(new_uppercase_letter)
    {
        return headline(&ucsplit_pcre_16(part).join(" "));
    }
    headline(value)
}

#[test]
fn str_case_matches_php() {
    run_group("str_case", |case, runtime| {
        let value = case.arg(0).str();
        let count = || usize::try_from(case.arg(1).int()).expect("non-negative count");
        let output = match case.func.as_str() {
            "limit" => limit(value, count()),
            "limit_with" => limit_with(value, count(), case.arg(2).str()),
            "limit_preserve_words" => {
                let mut builder = Limit::new(count()).preserve_words();
                if let Some(end) = case.opt(2) {
                    builder = builder.end(end.str());
                }
                builder.apply(value)
            }
            "words" => words(value, count()),
            "words_with" => words_with(value, count(), case.arg(2).str()),
            "title" => title(value),
            "headline" if uses_pcre_16(runtime) => headline_pcre_16(value),
            "headline" => headline(value),
            "ucfirst" => ucfirst(value),
            "lcfirst" => lcfirst(value),
            "upper" => upper(value),
            "lower" => lower(value),
            "ucsplit" => {
                let pieces = if uses_pcre_16(runtime) {
                    ucsplit_pcre_16(value)
                } else {
                    ucsplit(value)
                };
                return Ok(V::List(
                    pieces.into_iter().map(|piece| V::Str(piece.to_owned())).collect(),
                ));
            }
            _ => return unknown(case),
        };
        let output = if runtime.php_minor == 5 {
            // mbstring upgraded to Unicode 17. PHP 8.4 checks the same inputs
            // against the underlying Unicode 16 implementations above.
            match case.id.as_str() {
                // In Unicode 17, trombone became wide and stops fitting after "x".
                "unicode-17-trombone-width" => limit("x東y", count()),
                // Unicode 17 added case mappings to the Beria Erfe alphabet and
                // added the capital double thorn as the uppercase form of U+A7D3.
                "unicode-17-beria-upper" | "unicode-17-beria-title" | "unicode-17-beria-ucfirst" => {
                    output.replace('\u{16ebb}', "\u{16ea0}")
                }
                "unicode-17-beria-lower" | "unicode-17-beria-lcfirst" => output.replace('\u{16ea0}', "\u{16ebb}"),
                "sample-title-Ll-0"
                | "sample-headline-Ll-0"
                | "sample-ucfirst-Ll-0"
                | "sample-upper-Ll-0"
                | "sample-upper-Ll-3" => output.replace('ꟓ', "꟒"),
                // U+0295 became uncased, so the following Coptic letter starts
                // a new titlecased segment.
                "sample-title-Cased-2" | "sample-headline-Cased-2" => output.replace("ʕⳙ", "ʕⳘ"),
                _ => output,
            }
        } else {
            output
        };
        Ok(V::Str(output))
    });
}
