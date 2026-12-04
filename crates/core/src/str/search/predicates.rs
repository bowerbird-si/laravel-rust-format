use std::sync::LazyLock;

use crate::{
    PhpNumber, Result,
    str::{RegexLimits, check_limit, pcre_error},
};

use pcre2::bytes::{Regex, RegexBuilder};

use super::{length, substr_with};

mod json;
pub use json::is_json;

const URL_PROTOCOLS: &str = include_str!("url_protocols.txt");
const URL_PATTERN: &str = include_str!("url_pattern.txt");
static DEFAULT_URL: LazyLock<Option<Regex>> = LazyLock::new(|| url_regex(literal_body(URL_PROTOCOLS).trim_end()));

fn regex() -> RegexBuilder {
    let mut builder = RegexBuilder::new();
    builder.utf(true).ucp(true);
    builder
}

fn preg_quote(value: &str, wildcard: bool) -> String {
    let mut output = String::with_capacity(value.len());
    for character in value.chars() {
        match character {
            '*' if wildcard => output.push_str(".*"),
            '\0' => output.push_str(r"\x00"),
            '.' | '\\' | '+' | '*' | '?' | '[' | '^' | ']' | '$' | '(' | ')' | '{' | '}' | '=' | '!' | '<' | '>'
            | '|' | ':' | '-' | '#' => {
                output.push('\\');
                output.push(character);
            }
            _ => output.push(character),
        }
    }
    output
}

/// Laravel's `Str::is` with one pattern. An asterisk matches any number of characters,
/// including newlines. Other pattern characters are literal.
///
/// ```
/// use laravel_rust_format_core::str::is;
/// assert!(is("a*z", "a\n🙂z"));
/// assert!(!is("a?z", "abz"));
/// ```
pub fn is(pattern: &str, value: &str) -> bool {
    is_with(pattern, value, false)
}

/// Laravel's `Str::is` with one pattern and its `ignoreCase` argument. Laravel tries an
/// exact comparison with mbstring lowercase before PCRE's Unicode caseless match.
///
/// ```
/// use laravel_rust_format_core::str::is_with;
/// assert!(is_with("Σ*", "ς!", true));
/// ```
pub fn is_with(pattern: &str, value: &str, ignore_case: bool) -> bool {
    try_is_with(pattern, value, ignore_case).unwrap_or(false)
}

/// Laravel's Str::is with errors for pattern, subject or PCRE2 limits.
///
/// ~~~
/// use laravel_rust_format_core::str::try_is_with;
/// assert!(try_is_with("a*z", "a\nz", false).unwrap());
/// ~~~
pub fn try_is_with(pattern: &str, value: &str, ignore_case: bool) -> Result<bool> {
    let limits = RegexLimits::default();
    check_limit(pattern.len(), limits.max_pattern_bytes, "wildcard pattern bytes")?;
    check_limit(value.len(), limits.max_subject_bytes, "wildcard subject bytes")?;
    if pattern == "*" || pattern == value {
        return Ok(true);
    }
    if ignore_case && super::super::lower(pattern) == super::super::lower(value) {
        return Ok(true);
    }
    let pattern = format!(r"{}^{}\z", limits.directives(), preg_quote(pattern, true));
    let matcher = regex()
        .dotall(true)
        .caseless(ignore_case)
        .build(&pattern)
        .map_err(pcre_error)?;
    matcher.is_match(value.as_bytes()).map_err(pcre_error)
}

/// Laravel's Str::is with an ordered list, returning the first matching result or error.
///
/// ~~~
/// use laravel_rust_format_core::str::try_is_any_with;
/// assert!(try_is_any_with(&["no", "yes*"], "yes!", false).unwrap());
/// ~~~
pub fn try_is_any_with(patterns: &[&str], value: &str, ignore_case: bool) -> Result<bool> {
    check_limit(patterns.len(), 128, "wildcard pattern count")?;
    for pattern in patterns {
        if try_is_with(pattern, value, ignore_case)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Laravel's `Str::is` with a slice of patterns. An empty slice has no match.
///
/// ```
/// use laravel_rust_format_core::str::is_any;
/// assert!(is_any(&["admin/*", "docs/*"], "docs/setup"));
/// ```
pub fn is_any(patterns: &[&str], value: &str) -> bool {
    is_any_with(patterns, value, false)
}

/// Laravel's `Str::is` with a slice of patterns and its `ignoreCase` argument.
///
/// ```
/// use laravel_rust_format_core::str::is_any_with;
/// assert!(is_any_with(&["admin/*", "DOCS/*"], "docs/setup", true));
/// ```
pub fn is_any_with(patterns: &[&str], value: &str, ignore_case: bool) -> bool {
    try_is_any_with(patterns, value, ignore_case).unwrap_or(false)
}

/// Laravel's `Str::excerpt`. Uses a 100-character radius and `"..."` for omitted text.
/// Returns `None` if the PCRE pattern cannot find the phrase.
///
/// ```
/// use laravel_rust_format_core::str::excerpt;
/// assert_eq!(excerpt("A CAFÉ in town", "café").as_deref(), Some("A CAFÉ in town"));
/// ```
pub fn excerpt(text: &str, phrase: &str) -> Option<String> {
    excerpt_with(text, phrase, 100, "...")
}

/// Laravel's `Str::excerpt` with a radius and omission marker. Preserves the phrase's
/// original case. The surrounding text is matched without PCRE's dot-all option.
/// A fractional radius is truncated when each slice is taken, after computing the
/// left start from the original radius. A non-finite or out-of-range radius returns `None`.
///
/// ```
/// use laravel_rust_format_core::str::excerpt_with;
/// assert_eq!(excerpt_with("Long prefix CAFÉ long suffix", "café", 0, "…").as_deref(),
///            Some("…CAFÉ…"));
/// ```
pub fn excerpt_with(text: &str, phrase: &str, radius: impl Into<PhpNumber>, omission: &str) -> Option<String> {
    let pattern = format!("^(.*?)({})(.*)$", preg_quote(phrase, false));
    let matcher = regex().caseless(true).build(&pattern).ok()?;
    let captures = matcher.captures(text.as_bytes()).ok()??;
    let capture = |index| std::str::from_utf8(captures.get(index)?.as_bytes()).ok();
    let left = capture(1)?.trim_start_matches(php_trim);
    let right = capture(3)?.trim_end_matches(php_trim);
    let (start, radius) = match radius.into() {
        PhpNumber::Int(radius) => ((length(left) as i64).saturating_sub(radius).max(0), radius),
        PhpNumber::Float(radius) => {
            if !(-9_223_372_036_854_775_808.0..9_223_372_036_854_775_808.0).contains(&radius) {
                return None;
            }
            (((length(left) as f64 - radius).max(0.0)) as i64, radius as i64)
        }
    };
    let left_excerpt = substr_with(left, start, Some(radius)).trim_start_matches(laravel_trim);
    let right_excerpt = substr_with(right, 0, Some(radius)).trim_end_matches(laravel_trim);
    let prefix = if left_excerpt == left { "" } else { omission };
    let suffix = if right_excerpt == right { "" } else { omission };
    Some([prefix, left_excerpt, capture(2)?, right_excerpt, suffix].concat())
}

fn php_trim(value: char) -> bool {
    matches!(value, ' ' | '\t' | '\r' | '\n' | '\x0b' | '\0')
}

// PCRE's \s and Str::INVISIBLE_CHARACTERS in Laravel 13.39.
fn laravel_trim(value: char) -> bool {
    value.is_whitespace()
        || matches!(
            value,
            '\0' | '\u{00ad}' | '\u{034f}' | '\u{061c}' | '\u{115f}'..='\u{1160}' | '\u{17b4}'..='\u{17b5}'
            | '\u{180e}' | '\u{200b}'..='\u{200f}' | '\u{2060}'..='\u{2065}' | '\u{206a}'..='\u{206f}'
            | '\u{2800}' | '\u{3164}' | '\u{feff}' | '\u{ffa0}' | '\u{1d159}' | '\u{1d173}'..='\u{1d17a}' | '\u{e0020}'
        )
}

/// Laravel's `Str::isAscii`. Portable ASCII accepts printable ASCII and five selected
/// control bytes (tab, LF, CR, DLE and DC3).
///
/// ```
/// use laravel_rust_format_core::str::is_ascii;
/// assert!(is_ascii("hello\n"));
/// assert!(!is_ascii("hello\0"));
/// ```
pub fn is_ascii(value: &str) -> bool {
    value
        .bytes()
        .all(|byte| matches!(byte, b'\t' | b'\n' | b'\r' | 0x10 | 0x13 | b' '..=b'~'))
}

/// Laravel's `Str::isUrl` with its standard protocol list. The Laravel/Symfony
/// pattern requires `://`, even for schemes commonly written without it.
///
/// ```
/// use laravel_rust_format_core::str::is_url;
/// assert!(is_url("https://例子.中国/パス?x=夏"));
/// assert!(!is_url("mailto:hi@example.com"));
/// ```
pub fn is_url(value: &str) -> bool {
    DEFAULT_URL
        .as_ref()
        .is_some_and(|pattern| pattern.is_match(value.as_bytes()).unwrap_or(false))
}

/// Laravel's `Str::isUrl` with a protocol list. An empty list selects the standard
/// protocols. Nonempty entries are PCRE alternatives, as in Laravel.
///
/// ```
/// use laravel_rust_format_core::str::is_url_with;
/// assert!(is_url_with("dev+https://localhost", &[r"dev\+https"]));
/// assert!(!is_url_with("https://localhost", &["http"]));
/// ```
pub fn is_url_with(value: &str, protocols: &[&str]) -> bool {
    if protocols.is_empty() {
        return is_url(value);
    }
    let protocols = protocols.join("|");
    if has_regex_delimiter(&protocols) {
        return false;
    }
    url_regex(&protocols).is_some_and(|pattern| pattern.is_match(value.as_bytes()).unwrap_or(false))
}

fn url_regex(protocols: &str) -> Option<Regex> {
    let pattern = literal_body(URL_PATTERN)
        .trim_end()
        .replace("LARAVEL_PROTOCOLS", protocols);
    regex().caseless(true).extended(true).build(&pattern).ok()
}

fn literal_body(text: &str) -> &str {
    text.split_once('\n').map_or(text, |(_, body)| body)
}

fn has_regex_delimiter(protocols: &str) -> bool {
    let mut escaped = false;
    for byte in protocols.bytes() {
        if escaped {
            escaped = false;
        } else if byte == b'~' {
            return true;
        } else {
            escaped = byte == b'\\';
        }
    }
    escaped // A trailing backslash would escape the pattern's closing parenthesis.
}

/// Laravel's `Str::isUuid` without a version. Checks only the canonical hex shape,
/// regardless of the variant or version bits.
///
/// ```
/// use laravel_rust_format_core::str::is_uuid;
/// assert!(is_uuid("00000000-0000-f000-c000-000000000000"));
/// ```
pub fn is_uuid(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() == 36
        && bytes.iter().enumerate().all(|(index, byte)| {
            if matches!(index, 8 | 13 | 18 | 23) {
                *byte == b'-'
            } else {
                byte.is_ascii_hexdigit()
            }
        })
}

/// The version argument to Laravel's `Str::isUuid`.
///
/// ```
/// use laravel_rust_format_core::str::{UuidVersion, is_uuid_with};
/// assert!(is_uuid_with("00000000-0000-0000-0000-000000000000", UuidVersion::Nil));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UuidVersion {
    /// PHP's integer version argument. Zero checks for a nil UUID.
    Number(i64),
    /// PHP's string `"nil"`, equivalent to version zero.
    Nil,
    /// PHP's string `"max"`, the UUID with every bit set.
    Max,
}

/// Laravel's `Str::isUuid` with a version. Ramsey's parser accepts compact hex,
/// braces and URN syntax and checks the RFC 9562 variant for numbered versions.
///
/// ```
/// use laravel_rust_format_core::str::{UuidVersion, is_uuid_with};
/// assert!(is_uuid_with("urn:uuid:00000000-0000-4000-8000-000000000000", UuidVersion::Number(4)));
/// ```
pub fn is_uuid_with(value: &str, version: UuidVersion) -> bool {
    let mut hex = value.to_ascii_lowercase();
    for token in ["urn:", "uuid:", "{", "}", "-"] {
        hex = hex.replace(token, "");
    }
    let hex = hex.as_bytes();
    if hex.len() != 32 || !hex.iter().all(u8::is_ascii_hexdigit) {
        return false;
    }
    match version {
        UuidVersion::Nil | UuidVersion::Number(0) => hex.iter().all(|&byte| byte == b'0'),
        UuidVersion::Max => hex.iter().all(|&byte| byte == b'f'),
        UuidVersion::Number(version @ 1..=8) => {
            matches!(hex[16], b'8' | b'9' | b'a' | b'b') && hex[12] == b'0' + version as u8
        }
        UuidVersion::Number(_) => false,
    }
}

/// Laravel's `Str::isUlid`. Accepts 26 case-insensitive Crockford Base32 digits,
/// with a first digit between zero and seven.
///
/// ```
/// use laravel_rust_format_core::str::is_ulid;
/// assert!(is_ulid("01arz3ndektsv4rrffq69g5fav"));
/// assert!(!is_ulid("81arz3ndektsv4rrffq69g5fav"));
/// ```
pub fn is_ulid(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() == 26
        && matches!(bytes[0], b'0'..=b'7')
        && bytes[1..]
            .iter()
            .all(|byte| b"0123456789ABCDEFGHJKMNPQRSTVWXYZ".contains(&byte.to_ascii_uppercase()))
}
