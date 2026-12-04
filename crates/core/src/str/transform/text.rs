use super::{char_offset, signed_position};
use crate::str::case::regex_space;
use crate::{Error, Result};

fn trim_character(character: char) -> bool {
    regex_space(character)
        || matches!(
            character,
            '\0' | '\u{ad}' | '\u{34f}' | '\u{61c}' | '\u{115f}'..='\u{1160}'
            | '\u{17b4}'..='\u{17b5}' | '\u{200b}'..='\u{200f}'
            | '\u{2060}'..='\u{2065}' | '\u{206a}'..='\u{206f}' | '\u{2800}'
            | '\u{3164}' | '\u{feff}' | '\u{ffa0}' | '\u{1d159}'
            | '\u{1d173}'..='\u{1d17a}' | '\u{e0020}'
        )
}

/// Trims both ends as in Laravel's `Str::trim($value)`, including invisible characters.
///
/// ```
/// use laravel_rust_format_core::str::trim;
/// assert_eq!(trim("\0\u{feff}hello\u{200b}\u{a0}"), "hello");
/// ```
pub fn trim(value: &str) -> &str {
    value.trim_matches(trim_character)
}

/// Trims the beginning as in Laravel's `Str::ltrim($value)`.
///
/// ```
/// use laravel_rust_format_core::str::ltrim;
/// assert_eq!(ltrim("\u{3164} hello "), "hello ");
/// ```
pub fn ltrim(value: &str) -> &str {
    value.trim_start_matches(trim_character)
}

/// Trims the end as in Laravel's `Str::rtrim($value)`.
///
/// ```
/// use laravel_rust_format_core::str::rtrim;
/// assert_eq!(rtrim(" hello\u{e0020}\0"), " hello");
/// ```
pub fn rtrim(value: &str) -> &str {
    value.trim_end_matches(trim_character)
}

pub(super) fn byte_mask(mut list: &[u8]) -> [bool; 256] {
    let mut mask = [false; 256];
    while let Some((&first, remaining)) = list.split_first() {
        if let [b'.', b'.', last, tail @ ..] = remaining
            && first <= *last
        {
            mask[first as usize..=*last as usize].fill(true);
            list = tail;
        } else {
            mask[first as usize] = true;
            list = remaining;
        }
    }
    mask
}

fn trim_prefix(value: &[u8], mask: &[bool; 256]) -> usize {
    value.iter().take_while(|&&byte| mask[byte as usize]).count()
}

fn trim_suffix(value: &[u8], mask: &[bool; 256]) -> usize {
    value.iter().rev().take_while(|&&byte| mask[byte as usize]).count()
}

/// Applies Laravel's `Str::trim($value, $charlist)`. A supplied list uses PHP's
/// byte-oriented rules, including ranges such as `a..z`. The output can contain invalid UTF-8.
///
/// ```
/// use laravel_rust_format_core::str::trim_with;
/// assert_eq!(trim_with(b"abcHELLOzyx", b"a..z"), b"HELLO");
/// assert_eq!(trim_with("é".as_bytes(), &[0xc3]), &[0xa9]);
/// ```
pub fn trim_with<'a>(value: &'a [u8], charlist: &[u8]) -> &'a [u8] {
    let mask = byte_mask(charlist);
    let remaining = &value[trim_prefix(value, &mask)..];
    &remaining[..remaining.len() - trim_suffix(remaining, &mask)]
}

/// Applies the byte-based charlist in Laravel's `Str::ltrim($value, $charlist)`.
///
/// ```
/// use laravel_rust_format_core::str::ltrim_with;
/// assert_eq!(ltrim_with(b"---hi---", b"-"), b"hi---");
/// ```
pub fn ltrim_with<'a>(value: &'a [u8], charlist: &[u8]) -> &'a [u8] {
    &value[trim_prefix(value, &byte_mask(charlist))..]
}

/// Applies the byte-based charlist in Laravel's `Str::rtrim($value, $charlist)`.
///
/// ```
/// use laravel_rust_format_core::str::rtrim_with;
/// assert_eq!(rtrim_with(b"...hi...", b"."), b"...hi");
/// ```
pub fn rtrim_with<'a>(value: &'a [u8], charlist: &[u8]) -> &'a [u8] {
    &value[..value.len() - trim_suffix(value, &byte_mask(charlist))]
}

/// Collapses whitespace as in Laravel's `Str::squish`. Some invisible characters
/// are removed from the ends while remaining intact in the middle.
///
/// ```
/// use laravel_rust_format_core::str::squish;
/// assert_eq!(squish("\u{200b} hello\u{3164}\n world \0"), "hello world");
/// ```
pub fn squish(value: &str) -> String {
    let mut output = String::new();
    let mut in_space = false;
    for character in trim(value).chars() {
        if regex_space(character) || matches!(character, '\u{3164}' | '\u{1160}') {
            if !in_space {
                output.push(' ');
            }
            in_space = true;
        } else {
            output.push(character);
            in_space = false;
        }
    }
    output
}

/// Keeps the ASCII digits in a string as in Laravel's `Str::numbers`.
///
/// ```
/// use laravel_rust_format_core::str::numbers;
/// assert_eq!(numbers("١٢ (123) ４５"), "123");
/// ```
pub fn numbers(value: &str) -> String {
    value.chars().filter(char::is_ascii_digit).collect()
}

/// Reverses Unicode scalars as in Laravel's `Str::reverse`. Combining marks
/// and emoji sequences are reversed one scalar at a time.
///
/// ```
/// use laravel_rust_format_core::str::reverse;
/// assert_eq!(reverse("a\u{301}🦋"), "🦋\u{301}a");
/// ```
pub fn reverse(value: &str) -> String {
    value.chars().rev().collect()
}

/// Masks all scalars from the given index, as in Laravel's `Str::mask($string, $character, $index)`.
///
/// ```
/// use laravel_rust_format_core::str::mask;
/// assert_eq!(mask("a🦋é", "∗", -2).unwrap(), "a∗∗");
/// ```
pub fn mask(value: &str, character: &str, index: i64) -> Result<String> {
    mask_with(value, character, index, None)
}

/// Masks a span as in Laravel's `Str::mask($string, $character, $index, $length)`.
/// Negative indexes count from the end, negative lengths leave trailing scalars,
/// and Laravel repeats only the first scalar of the mask string.
///
/// ```
/// use laravel_rust_format_core::str::mask_with;
/// assert_eq!(mask_with("a🦋éb", "⭐!", -99, Some(-1)).unwrap(), "⭐⭐⭐b");
/// ```
pub fn mask_with(value: &str, character: &str, index: i64, length: Option<i64>) -> Result<String> {
    let Some(character) = character.chars().next() else {
        return Ok(value.into());
    };
    let invalid_argument = if index == i64::MIN {
        Some("#2 ($start)")
    } else if length == Some(i64::MIN) {
        Some("#3 ($length)")
    } else {
        None
    };
    if let Some(argument) = invalid_argument {
        return Err(Error::invalid_argument(format!(
            "mb_substr(): Argument {argument} must be between -9223372036854775807 and 9223372036854775807"
        )));
    }
    let size = value.chars().count();
    let start = signed_position(index, size);
    let end = match length {
        Some(length) if length < 0 => signed_position(length, size),
        Some(length) => start
            .saturating_add(usize::try_from(length).unwrap_or(usize::MAX))
            .min(size),
        None => size,
    };
    if end <= start {
        return Ok(value.into());
    }
    let before = &value[..char_offset(value, start)];
    let after = &value[char_offset(value, end)..];
    let too_large = || Error::invalid_argument("masked string is too large");
    let capacity = (end - start)
        .checked_mul(character.len_utf8())
        .and_then(|bytes| bytes.checked_add(before.len())?.checked_add(after.len()))
        .ok_or_else(too_large)?;
    let mut output = String::new();
    output.try_reserve_exact(capacity).map_err(|_| too_large())?;
    output.push_str(before);
    output.extend(std::iter::repeat_n(character, end - start));
    output.push_str(after);
    Ok(output)
}

/// Pads both sides with spaces as in Laravel's `Str::padBoth`.
/// The right side receives the extra space for an odd difference.
///
/// ```
/// use laravel_rust_format_core::str::pad_both;
/// assert_eq!(pad_both("é", 4).unwrap(), " é  ");
/// ```
pub fn pad_both(value: &str, length: i64) -> Result<String> {
    pad_both_with(value, length, " ")
}

/// Pads both sides as in Laravel's `Str::padBoth($value, $length, $pad)`.
/// Each side starts from the first scalar of the pad string.
///
/// ```
/// use laravel_rust_format_core::str::pad_both_with;
/// assert_eq!(pad_both_with("a", 6, "é🦋").unwrap(), "é🦋aé🦋é");
/// ```
pub fn pad_both_with(value: &str, length: i64, pad: &str) -> Result<String> {
    crate::php::mb_str_pad_with(value, length, pad, crate::php::Pad::Both)
}

/// Pads the left with spaces as in Laravel's `Str::padLeft`.
///
/// ```
/// use laravel_rust_format_core::str::pad_left;
/// assert_eq!(pad_left("🦋", 3).unwrap(), "  🦋");
/// ```
pub fn pad_left(value: &str, length: i64) -> Result<String> {
    pad_left_with(value, length, " ")
}

/// Pads the left as in Laravel's `Str::padLeft($value, $length, $pad)`.
/// The length is in Unicode scalars.
///
/// ```
/// use laravel_rust_format_core::str::pad_left_with;
/// assert_eq!(pad_left_with("x", 4, "é🦋").unwrap(), "é🦋éx");
/// ```
pub fn pad_left_with(value: &str, length: i64, pad: &str) -> Result<String> {
    crate::php::mb_str_pad_with(value, length, pad, crate::php::Pad::Left)
}

/// Pads the right with spaces as in Laravel's `Str::padRight`.
///
/// ```
/// use laravel_rust_format_core::str::pad_right;
/// assert_eq!(pad_right("🦋", 3).unwrap(), "🦋  ");
/// ```
pub fn pad_right(value: &str, length: i64) -> Result<String> {
    pad_right_with(value, length, " ")
}

/// Pads the right as in Laravel's `Str::padRight($value, $length, $pad)`.
/// An empty pad string is an error only when padding is needed.
///
/// ```
/// use laravel_rust_format_core::str::pad_right_with;
/// assert_eq!(pad_right_with("x", 4, "é🦋").unwrap(), "xé🦋é");
/// ```
pub fn pad_right_with(value: &str, length: i64, pad: &str) -> Result<String> {
    crate::php::mb_str_pad_with(value, length, pad, crate::php::Pad::Right)
}

/// Repeats text as in Laravel's `Str::repeat`. Negative counts return an error.
///
/// ```
/// use laravel_rust_format_core::str::repeat;
/// assert_eq!(repeat("é🦋", 2).unwrap(), "é🦋é🦋");
/// assert!(repeat("x", -1).is_err());
/// ```
pub fn repeat(value: &str, times: i64) -> Result<String> {
    crate::php::str_repeat(value, times)
}

/// Laravel's Str::padBoth with an output byte ceiling.
///
/// ~~~
/// use laravel_rust_format_core::{php::Limits, str::pad_both_with_limits};
/// assert!(pad_both_with_limits("x", 3, "猫", Limits::new(6, 0)).is_err());
/// ~~~
pub fn pad_both_with_limits(value: &str, length: i64, pad: &str, limits: crate::php::Limits) -> Result<String> {
    crate::php::mb_str_pad_with_limits(value, length, pad, crate::php::Pad::Both, limits)
}

/// Laravel's Str::padLeft with an output byte ceiling.
///
/// ~~~
/// use laravel_rust_format_core::{php::Limits, str::pad_left_with_limits};
/// assert!(pad_left_with_limits("x", 3, "猫", Limits::new(6, 0)).is_err());
/// ~~~
pub fn pad_left_with_limits(value: &str, length: i64, pad: &str, limits: crate::php::Limits) -> Result<String> {
    crate::php::mb_str_pad_with_limits(value, length, pad, crate::php::Pad::Left, limits)
}

/// Laravel's Str::padRight with an output byte ceiling.
///
/// ~~~
/// use laravel_rust_format_core::{php::Limits, str::pad_right_with_limits};
/// assert!(pad_right_with_limits("x", 3, "猫", Limits::new(6, 0)).is_err());
/// ~~~
pub fn pad_right_with_limits(value: &str, length: i64, pad: &str, limits: crate::php::Limits) -> Result<String> {
    crate::php::mb_str_pad_with_limits(value, length, pad, crate::php::Pad::Right, limits)
}

/// Laravel's Str::repeat with an output byte ceiling.
///
/// ~~~
/// use laravel_rust_format_core::{php::Limits, str::repeat_with_limits};
/// assert!(repeat_with_limits("🙂", 3, Limits::new(10, 0)).is_err());
/// ~~~
pub fn repeat_with_limits(value: &str, times: i64, limits: crate::php::Limits) -> Result<String> {
    crate::php::str_repeat_with_limits(value, times, limits)
}

/// PHP's `Str::of($value)->append(...$parts)`, using PHP string coercion for each argument.
///
/// ```
/// use laravel_rust_format_core::{php::PhpValue, str::append};
/// assert_eq!(append("item ", &[PhpValue::Int(7), PhpValue::Bool(true)]), "item 71");
/// ```
pub fn append(value: &str, parts: &[impl crate::php::AsPhpValue]) -> String {
    let mut output = value.to_owned();
    for part in parts {
        output.push_str(&crate::php::strval(part));
    }
    output
}

/// PHP's `Str::of($value)->prepend(...$parts)`. The parts keep their argument order.
///
/// ```
/// use laravel_rust_format_core::str::prepend;
/// assert_eq!(prepend("end", &["first ", "second "]), "first second end");
/// ```
pub fn prepend(value: &str, parts: &[impl crate::php::AsPhpValue]) -> String {
    let mut output = append("", parts);
    output.push_str(value);
    output
}
