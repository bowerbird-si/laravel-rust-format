//! PHP 8.4 string operations for template migrations.
//!
//! | PHP | Rust |
//! | --- | --- |
//! | Newlines, padding, wrapping | [nl2br], [str_pad], [mb_str_pad], [wordwrap] |
//! | HTML escaping and markup | [htmlspecialchars], [htmlspecialchars_decode], [html_entity_decode], [htmlentities], [e], [strip_tags] |
//! | Trimming and text manipulation | [trim], [ltrim], [rtrim], [str_repeat], [strrev], [substr], [strlen], [str_word_count] |
//! | UTF-8 character operations | [mb_substr], [mb_strlen], [mb_strwidth], [mb_strimwidth], [mb_str_split] |
//! | Replacement and joining | [strtr], [str_replace], [str_ireplace], [implode], [explode] |
//! | Slash escaping | [addslashes], [stripslashes], [quotemeta] |
//! | Transfer encodings | [urlencode], [rawurlencode], [urldecode], [rawurldecode], [http_build_query], [base64_encode], [base64_decode], [bin2hex], [crc32] |
//!
//! PHP strings carry arbitrary bytes. Operations that can split UTF-8 return bytes.
//! The `mb_*` helpers use PHP's UTF-8 mode and count Unicode scalars, never grapheme clusters.

mod encoding;
mod html;
mod markup;
mod replace;
#[rustfmt::skip]
mod tables;

pub use encoding::*;
pub use html::*;
pub use markup::strip_tags;
pub use replace::*;

use super::{AsPhpValue, Limits, PhpKind, strval};
use crate::{Error, Result};

/// PHP's `nl2br($string)`. Inserts XHTML breaks before LF, CR, CRLF, and LFCR.
///
/// ```
/// use laravel_rust_format_core::php::nl2br;
/// assert_eq!(nl2br("a\r\nb\n"), "a<br />\r\nb<br />\n");
/// ```
pub fn nl2br(value: &str) -> String {
    nl2br_with(value, true)
}

/// PHP's `nl2br($string, $is_xhtml)`. The original newline bytes stay in the output.
///
/// ```
/// use laravel_rust_format_core::php::nl2br_with;
/// assert_eq!(nl2br_with("a\n\rb", false), "a<br>\n\rb");
/// ```
pub fn nl2br_with(value: &str, is_xhtml: bool) -> String {
    let mut output = String::new();
    let mut remaining = value;
    let tag = if is_xhtml { "<br />" } else { "<br>" };
    while let Some(index) = remaining.find(['\n', '\r']) {
        let newline = &remaining.as_bytes()[index..];
        let length = if newline.starts_with(b"\r\n") || newline.starts_with(b"\n\r") {
            2
        } else {
            1
        };
        output.push_str(&remaining[..index]);
        output.push_str(tag);
        output.push_str(&remaining[index..index + length]);
        remaining = &remaining[index + length..];
    }
    output.push_str(remaining);
    output
}

/// PHP's `STR_PAD_LEFT`, `STR_PAD_RIGHT`, and `STR_PAD_BOTH` modes.
///
/// ```
/// use laravel_rust_format_core::php::{Pad, str_pad_with};
/// assert_eq!(str_pad_with("x", 4, "-", Pad::Both).unwrap(), b"-x--");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pad {
    /// PHP `STR_PAD_LEFT`: prepend the pattern.
    Left,
    /// PHP `STR_PAD_RIGHT`: append the pattern.
    Right,
    /// PHP `STR_PAD_BOTH`: put any odd extra unit on the right.
    Both,
}

impl Pad {
    /// Converts the integer PHP constants used by `str_pad` and `mb_str_pad`.
    ///
    /// ```
    /// use laravel_rust_format_core::php::Pad;
    /// assert_eq!(Pad::from_php(1), Some(Pad::Right));
    /// ```
    pub fn from_php(value: i64) -> Option<Self> {
        match value {
            0 => Some(Self::Left),
            1 => Some(Self::Right),
            2 => Some(Self::Both),
            _ => None,
        }
    }

    fn lengths(self, total: usize) -> (usize, usize) {
        let left = match self {
            Self::Left => total,
            Self::Right => 0,
            Self::Both => total / 2,
        };
        (left, total - left)
    }
}

/// PHP's `str_pad($string, $length)`, padding on the right with spaces up to a byte length.
///
/// ```
/// use laravel_rust_format_core::php::str_pad;
/// assert_eq!(str_pad("é", 3).unwrap(), "é ".as_bytes());
/// ```
pub fn str_pad(value: &str, length: i64) -> Result<Vec<u8>> {
    str_pad_with(value, length, " ", Pad::Right)
}

/// PHP's `str_pad($string, $length, $pad_string, $pad_type)`. The pattern can end mid-character.
///
/// ```
/// use laravel_rust_format_core::php::{Pad, str_pad_with};
/// assert_eq!(str_pad_with("x", 2, "é", Pad::Right).unwrap(), [b'x', 0xc3]);
/// ```
pub fn str_pad_with(value: &str, length: i64, pattern: &str, mode: Pad) -> Result<Vec<u8>> {
    str_pad_with_limits(value, length, pattern, mode, Limits::UNLIMITED)
}

/// PHP's str_pad with an output byte ceiling.
///
/// ~~~
/// use laravel_rust_format_core::php::{Limits, Pad, str_pad_with_limits};
/// assert!(str_pad_with_limits("x", 5, "é", Pad::Right, Limits::new(4, 0)).is_err());
/// ~~~
pub fn str_pad_with_limits(value: &str, length: i64, pattern: &str, mode: Pad, limits: Limits) -> Result<Vec<u8>> {
    let total = padding_needed("str_pad", value.len(), length, pattern)?;
    let (left, right) = mode.lengths(total);
    limits.check_growth(value.len(), total)?;
    let mut result = Vec::new();
    result
        .try_reserve_exact(value.len() + total)
        .map_err(|_| Error::invalid_argument("str_pad(): output too large"))?;
    let pattern = pattern.as_bytes().iter().copied();
    result.extend(pattern.clone().cycle().take(left));
    result.extend_from_slice(value.as_bytes());
    result.extend(pattern.cycle().take(right));
    Ok(result)
}

/// PHP's `mb_str_pad($string, $length)` in UTF-8 mode, padding by character count.
///
/// ```
/// use laravel_rust_format_core::php::mb_str_pad;
/// assert_eq!(mb_str_pad("猫", 3).unwrap(), "猫  ");
/// ```
pub fn mb_str_pad(value: &str, length: i64) -> Result<String> {
    mb_str_pad_with(value, length, " ", Pad::Right)
}

/// PHP's `mb_str_pad($string, $length, $pad_string, $pad_type, 'UTF-8')`.
/// Each side starts from the beginning of the pad string.
///
/// ```
/// use laravel_rust_format_core::php::{Pad, mb_str_pad_with};
/// assert_eq!(mb_str_pad_with("x", 4, "猫犬", Pad::Both).unwrap(), "猫x猫犬");
/// ```
pub fn mb_str_pad_with(value: &str, length: i64, pattern: &str, mode: Pad) -> Result<String> {
    mb_str_pad_with_limits(value, length, pattern, mode, Limits::UNLIMITED)
}

/// PHP's mb_str_pad with an output byte ceiling.
///
/// ~~~
/// use laravel_rust_format_core::php::{Limits, Pad, mb_str_pad_with_limits};
/// assert!(mb_str_pad_with_limits("x", 5, "é", Pad::Right, Limits::new(4, 0)).is_err());
/// ~~~
pub fn mb_str_pad_with_limits(value: &str, length: i64, pattern: &str, mode: Pad, limits: Limits) -> Result<String> {
    let total = padding_needed("mb_str_pad", value.chars().count(), length, pattern)?;
    let (left, right) = mode.lengths(total);
    let mut result = String::new();
    let capacity = if total == 0 {
        Some(value.len())
    } else {
        let pattern_chars = pattern.chars().count();
        let byte_count = |chars| {
            let prefix: usize = pattern.chars().take(chars % pattern_chars).map(char::len_utf8).sum();
            pattern.len().checked_mul(chars / pattern_chars)?.checked_add(prefix)
        };
        byte_count(left)
            .zip(byte_count(right))
            .and_then(|(left, right)| value.len().checked_add(left)?.checked_add(right))
    }
    .ok_or_else(|| Error::invalid_argument("mb_str_pad(): output too large"))?;
    limits.check_output(capacity)?;
    result
        .try_reserve_exact(capacity)
        .map_err(|_| Error::invalid_argument("mb_str_pad(): output too large"))?;
    result.extend(pattern.chars().cycle().take(left));
    result.push_str(value);
    result.extend(pattern.chars().cycle().take(right));
    Ok(result)
}

fn padding_needed(function: &str, current: usize, target: i64, pattern: &str) -> Result<usize> {
    let target = usize::try_from(target.max(0)).map_err(|_| Error::invalid_argument("padding length out of range"))?;
    let total = target.saturating_sub(current);
    if total > 0 && pattern.is_empty() {
        return Err(Error::invalid_argument(format!(
            "{function}(): Argument #3 ($pad_string) must not be empty"
        )));
    }
    Ok(total)
}

/// PHP's `wordwrap($string)`, wrapping at ASCII spaces with a width of 75 bytes.
///
/// ```
/// use laravel_rust_format_core::php::wordwrap;
/// assert_eq!(wordwrap("short line").unwrap(), b"short line");
/// ```
pub fn wordwrap(value: &str) -> Result<Vec<u8>> {
    wordwrap_with(value, 75, "\n", false)
}

/// PHP's `wordwrap($string, $width, $break, $cut_long_words)`. A hard cut can split UTF-8.
///
/// ```
/// use laravel_rust_format_core::php::wordwrap_with;
/// assert_eq!(wordwrap_with("abcd ef", 2, "|", true).unwrap(), b"ab|cd|ef");
/// ```
pub fn wordwrap_with(value: &str, width: i64, line_break: &str, cut: bool) -> Result<Vec<u8>> {
    if value.is_empty() {
        return Ok(Vec::new());
    }
    if line_break.is_empty() {
        return Err(Error::invalid_argument(
            "wordwrap(): Argument #3 ($break) must not be empty",
        ));
    }
    if cut && width == 0 {
        return Err(Error::invalid_argument(
            "wordwrap(): Argument #4 ($cut_long_words) cannot be true when argument #2 ($width) is 0",
        ));
    }
    wrap_bytes(value.as_bytes(), width, line_break.as_bytes(), cut)
}

fn wrap_bytes(value: &[u8], width: i64, line_break: &[u8], cut: bool) -> Result<Vec<u8>> {
    let mut output = Vec::new();
    let mut append = |chunk: &[u8]| {
        output
            .try_reserve(chunk.len())
            .map_err(|_| Error::invalid_argument("wordwrap(): output too large"))?;
        output.extend_from_slice(chunk);
        Ok::<(), Error>(())
    };
    let mut start = 0;
    let mut last_space = 0;
    let mut cursor = 0;
    while cursor < value.len() {
        if value[cursor..].starts_with(line_break) {
            cursor += line_break.len();
            append(&value[start..cursor])?;
            start = cursor;
            last_space = start;
            continue;
        }
        let at_width = (cursor - start) as i64 >= width;
        if value[cursor] == b' ' {
            if at_width {
                append(&value[start..cursor])?;
                append(line_break)?;
                start = cursor + 1;
            }
            last_space = cursor;
        } else if at_width && last_space > start {
            append(&value[start..last_space])?;
            append(line_break)?;
            start = last_space + 1;
        } else if at_width && cut {
            append(&value[start..cursor])?;
            append(line_break)?;
            start = cursor;
        }
        cursor += 1;
    }
    append(&value[start..])?;
    Ok(output)
}

const DEFAULT_MASK: &str = " \t\n\r\x0b\0";

fn char_mask(mask: &str) -> [bool; 256] {
    let mut matches = [false; 256];
    let mut bytes = mask.as_bytes();
    while let Some((&first, remaining)) = bytes.split_first() {
        if let [b'.', b'.', last, rest @ ..] = remaining
            && first <= *last
        {
            matches[usize::from(first)..=usize::from(*last)].fill(true);
            bytes = rest;
        } else {
            matches[usize::from(first)] = true;
            bytes = remaining;
        }
    }
    matches
}

fn trim_bytes<'a>(value: &'a str, mask: &str, left: bool, right: bool) -> &'a [u8] {
    let mask = char_mask(mask);
    let value = value.as_bytes();
    let start = if left {
        value.iter().take_while(|&&byte| mask[usize::from(byte)]).count()
    } else {
        0
    };
    let end = if right {
        value.len()
            - value[start..]
                .iter()
                .rev()
                .take_while(|&&byte| mask[usize::from(byte)])
                .count()
    } else {
        value.len()
    };
    &value[start..end]
}

/// PHP's `trim($string)`. The default mask includes NUL and vertical tab, but excludes form feed.
///
/// ```
/// use laravel_rust_format_core::php::trim;
/// assert_eq!(trim("\0 x\t\n"), "x");
/// ```
pub fn trim(value: &str) -> &str {
    value.trim_matches(|c| DEFAULT_MASK.contains(c))
}

/// PHP's `ltrim($string)`. Removes the default PHP whitespace characters from the left.
///
/// ```
/// use laravel_rust_format_core::php::ltrim;
/// assert_eq!(ltrim("\n x "), "x ");
/// ```
pub fn ltrim(value: &str) -> &str {
    value.trim_start_matches(|c| DEFAULT_MASK.contains(c))
}

/// PHP's `rtrim($string)`. Removes the default PHP whitespace characters from the right.
///
/// ```
/// use laravel_rust_format_core::php::rtrim;
/// assert_eq!(rtrim(" x\0"), " x");
/// ```
pub fn rtrim(value: &str) -> &str {
    value.trim_end_matches(|c| DEFAULT_MASK.contains(c))
}

/// PHP's `trim($string, $characters)`. The mask uses bytes and supports inclusive ranges.
///
/// ```
/// use laravel_rust_format_core::php::trim_with;
/// assert_eq!(trim_with("ab!c", "a..c"), b"!");
/// ```
pub fn trim_with<'a>(value: &'a str, mask: &str) -> &'a [u8] {
    trim_bytes(value, mask, true, true)
}

/// PHP's `ltrim($string, $characters)`. A mask can remove part of a UTF-8 character.
///
/// ```
/// use laravel_rust_format_core::php::ltrim_with;
/// assert_eq!(ltrim_with("ac-b", "a..c"), b"-b");
/// ```
pub fn ltrim_with<'a>(value: &'a str, mask: &str) -> &'a [u8] {
    trim_bytes(value, mask, true, false)
}

/// PHP's `rtrim($string, $characters)`. Ranges are inclusive byte ranges.
///
/// ```
/// use laravel_rust_format_core::php::rtrim_with;
/// assert_eq!(rtrim_with("a-cc", "a..c"), b"a-");
/// ```
pub fn rtrim_with<'a>(value: &'a str, mask: &str) -> &'a [u8] {
    trim_bytes(value, mask, false, true)
}

/// PHP's `str_repeat($string, $times)`. Negative repeat counts give a value error.
///
/// ```
/// use laravel_rust_format_core::php::str_repeat;
/// assert_eq!(str_repeat("é", 2).unwrap(), "éé");
/// ```
pub fn str_repeat(value: &str, times: i64) -> Result<String> {
    str_repeat_with_limits(value, times, Limits::UNLIMITED)
}

/// PHP's str_repeat with an output byte ceiling.
///
/// ~~~
/// use laravel_rust_format_core::php::{Limits, str_repeat_with_limits};
/// assert_eq!(str_repeat_with_limits("é", 2, Limits::new(4, 0)).unwrap(), "éé");
/// ~~~
pub fn str_repeat_with_limits(value: &str, times: i64, limits: Limits) -> Result<String> {
    if times < 0 {
        return Err(Error::invalid_argument(
            "str_repeat(): Argument #2 ($times) must be greater than or equal to 0",
        ));
    }
    if value.is_empty() {
        return Ok(String::new());
    }
    let times = usize::try_from(times).map_err(|_| Error::invalid_argument("str_repeat(): output too large"))?;
    let length = value
        .len()
        .checked_mul(times)
        .ok_or_else(|| Error::invalid_argument("str_repeat(): output too large"))?;
    limits.check_output(length)?;
    let mut output = String::new();
    output
        .try_reserve_exact(length)
        .map_err(|_| Error::invalid_argument("str_repeat(): output too large"))?;
    for _ in 0..times {
        output.push_str(value);
    }
    Ok(output)
}

/// PHP's `strrev($string)`. Reverses bytes, including those inside a character.
///
/// ```
/// use laravel_rust_format_core::php::strrev;
/// assert_eq!(strrev("é!"), [b'!', 0xa9, 0xc3]);
/// ```
pub fn strrev(value: &str) -> Vec<u8> {
    value.bytes().rev().collect()
}

/// PHP's `substr($string, $offset, $length)`. Negative length omits bytes from the end.
///
/// ```
/// use laravel_rust_format_core::php::substr;
/// assert_eq!(substr("é!", 1, Some(1)), [0xa9]);
/// assert_eq!(substr("abcd", -3, Some(-1)), b"bc");
/// ```
pub fn substr(value: &str, offset: i64, length: Option<i64>) -> &[u8] {
    &value.as_bytes()[slice_range(value.len(), offset, length)]
}

/// PHP's `strlen($string)`. Measures bytes, including on scalar values coerced by PHP.
///
/// ```
/// use laravel_rust_format_core::php::strlen;
/// assert_eq!(strlen("é").unwrap(), 2);
/// assert_eq!(strlen(&false).unwrap(), 0);
/// ```
pub fn strlen(value: &(impl AsPhpValue + ?Sized)) -> Result<usize> {
    match value.kind() {
        PhpKind::String(value) => Ok(value.len()),
        PhpKind::Array(_) => Err(Error::new(
            crate::ErrorKind::TypeError,
            "strlen(): Argument #1 ($string) must be of type string, array given",
        )),
        _ => Ok(strval(value).len()),
    }
}

/// PHP's `mb_substr($string, $start, $length, 'UTF-8')`. Counts Unicode scalars.
///
/// ```
/// use laravel_rust_format_core::php::mb_substr;
/// assert_eq!(mb_substr("a猫b", -2, Some(-1)).unwrap(), "猫");
/// ```
pub fn mb_substr(value: &str, start: i64, length: Option<i64>) -> Result<&str> {
    for (argument, name, value) in [(2, "start", Some(start)), (3, "length", length)] {
        if value == Some(i64::MIN) {
            return Err(Error::invalid_argument(format!(
                "mb_substr(): Argument #{argument} (${name}) must be between -9223372036854775807 and 9223372036854775807"
            )));
        }
    }
    Ok(mb_slice(value, start, length))
}

fn mb_slice(value: &str, start: i64, length: Option<i64>) -> &str {
    let range = slice_range(value.chars().count(), start, length);
    let mut boundaries = value.char_indices().map(|(index, _)| index).chain([value.len()]);
    let start = boundaries.nth(range.start).expect("start within the character count");
    let end = if range.is_empty() {
        start
    } else {
        boundaries.nth(range.len() - 1).expect("end within the character count")
    };
    &value[start..end]
}

fn slice_range(size: usize, offset: i64, length: Option<i64>) -> std::ops::Range<usize> {
    let magnitude = |n: i64| usize::try_from(n.unsigned_abs()).unwrap_or(usize::MAX);
    let start = if offset < 0 {
        size.saturating_sub(magnitude(offset))
    } else {
        size.min(magnitude(offset))
    };
    let end = match length {
        Some(n) if n < 0 => size.saturating_sub(magnitude(n)).max(start),
        Some(n) => size.min(start.saturating_add(magnitude(n))),
        None => size,
    };
    start..end
}

/// PHP's `mb_strlen($string, 'UTF-8')`. Combining marks count separately.
///
/// ```
/// use laravel_rust_format_core::php::mb_strlen;
/// assert_eq!(mb_strlen("e\u{301}猫"), 3);
/// ```
pub fn mb_strlen(value: &str) -> usize {
    value.chars().count()
}

fn width_of(character: char) -> usize {
    let scalar = u32::from(character);
    let index = tables::WIDE.partition_point(|&(_, end)| end < scalar);
    1 + usize::from(tables::WIDE.get(index).is_some_and(|&(start, _)| start <= scalar))
}

pub(crate) fn width_prefix(value: &str, mut width: usize) -> &str {
    for (index, character) in value.char_indices() {
        let columns = width_of(character);
        let Some(remaining) = width.checked_sub(columns) else {
            return &value[..index];
        };
        width = remaining;
    }
    value
}

/// PHP's `mb_strwidth($string, 'UTF-8')`. A combining mark counts as one column.
///
/// ```
/// use laravel_rust_format_core::php::mb_strwidth;
/// assert_eq!(mb_strwidth("猫e\u{301}"), 4);
/// ```
pub fn mb_strwidth(value: &str) -> usize {
    value.chars().map(width_of).sum()
}

/// PHP's `mb_strimwidth($string, $start, $width, $trim_marker, 'UTF-8')`.
/// The marker can exceed the budget when PHP trims. Negative widths are relative to the measured tail.
///
/// ```
/// use laravel_rust_format_core::php::mb_strimwidth;
/// assert_eq!(mb_strimwidth("猫犬x", 0, 3, "!").unwrap(), "猫!");
/// ```
pub fn mb_strimwidth(value: &str, start: i64, width: i64, marker: &str) -> Result<String> {
    let count = value.chars().count() as i64;
    let start = if start < 0 { count + start } else { start };
    if !(0..=count).contains(&start) {
        return Err(Error::invalid_argument(
            "mb_strimwidth(): Argument #2 ($start) is out of range",
        ));
    }
    let tail = mb_slice(value, start, None);
    let measured = mb_strwidth(tail);
    let width = if width < 0 { measured as i64 + width } else { width };
    let width = usize::try_from(width)
        .map_err(|_| Error::invalid_argument("mb_strimwidth(): Argument #3 ($width) is out of range"))?;
    if measured <= width {
        return Ok(tail.to_string());
    }
    let prefix = width_prefix(tail, width.saturating_sub(mb_strwidth(marker)));
    Ok(format!("{prefix}{marker}"))
}

/// PHP's `mb_str_split($string, $length, 'UTF-8')`. An empty string gives an empty list.
///
/// ```
/// use laravel_rust_format_core::php::mb_str_split;
/// assert_eq!(mb_str_split("猫ab", 2).unwrap(), ["猫a", "b"]);
/// ```
pub fn mb_str_split(value: &str, length: i64) -> Result<Vec<&str>> {
    if length <= 0 {
        return Err(Error::invalid_argument(
            "mb_str_split(): Argument #2 ($length) must be greater than 0",
        ));
    }
    if length > i64::from(i32::MAX) / 2 {
        return Err(Error::invalid_argument(
            "mb_str_split(): Argument #2 ($length) is too large",
        ));
    }
    let chunk = length as usize;
    let mut boundaries = value
        .char_indices()
        .map(|(index, _)| index)
        .step_by(chunk)
        .chain([value.len()]);
    let mut start = boundaries.next().expect("final boundary");
    Ok(boundaries
        .map(|end| {
            let segment = &value[start..end];
            start = end;
            segment
        })
        .collect())
}

/// PHP's `str_word_count($string, 0, $characters)` in the C locale.
/// ASCII apostrophes and hyphens can be word characters, with special treatment at the string's edges.
///
/// ```
/// use laravel_rust_format_core::php::str_word_count;
/// assert_eq!(str_word_count("one two-three élan", None), 3);
/// assert_eq!(str_word_count("ab12 cd", Some("0..9")), 2);
/// ```
pub fn str_word_count(value: &str, characters: Option<&str>) -> usize {
    let mask = char_mask(characters.unwrap_or(""));
    let bytes = value.as_bytes();
    let start = usize::from(matches!(bytes.first(), Some(b'\'' | b'-')) && !mask[usize::from(bytes[0])]);
    let end = bytes.len() - usize::from(bytes.last() == Some(&b'-') && !mask[usize::from(b'-')]);
    if start >= end {
        return 0;
    }
    bytes[start..end]
        .split(|byte| !byte.is_ascii_alphabetic() && !matches!(byte, b'\'' | b'-') && !mask[usize::from(*byte)])
        .filter(|word| !word.is_empty())
        .count()
}

/// PHP's `implode($separator, $array)`. Converts the values to strings and ignores the keys.
///
/// ```
/// use laravel_rust_format_core::php::{PhpArray, PhpValue, implode};
/// let mut parts = PhpArray::default();
/// parts.append(PhpValue::Int(12)).unwrap();
/// parts.append(PhpValue::Bool(false)).unwrap();
/// assert_eq!(implode("/", &parts).unwrap(), "12/");
/// ```
pub fn implode(separator: &str, parts: &(impl AsPhpValue + ?Sized)) -> Result<String> {
    match parts.kind() {
        PhpKind::Array(_) => {}
        PhpKind::Null => {
            return Err(Error::new(
                crate::ErrorKind::TypeError,
                "implode(): If argument #1 ($separator) is of type string, argument #2 ($array) must be of type array, null given",
            ));
        }
        kind => {
            return Err(Error::new(
                crate::ErrorKind::TypeError,
                format!(
                    "implode(): Argument #2 ($array) must be of type ?array, {} given",
                    type_name(kind),
                ),
            ));
        }
    }
    let mut output = String::new();
    for (index, (_, value)) in parts.entries().enumerate() {
        if index != 0 {
            output.push_str(separator);
        }
        match value.kind() {
            PhpKind::String(value) => output.push_str(value),
            _ => output.push_str(&strval(value)),
        }
    }
    Ok(output)
}

/// PHP's `explode($separator, $string, $limit)`. Zero means one part. A negative limit
/// drops that many trailing parts and can return an empty array.
///
/// ```
/// use laravel_rust_format_core::php::explode;
/// assert_eq!(explode(",", "a,b,c", 2).unwrap(), ["a", "b,c"]);
/// assert_eq!(explode(",", "a,b,c", -1).unwrap(), ["a", "b"]);
/// ```
pub fn explode<'a>(separator: &str, value: &'a str, limit: i64) -> Result<Vec<&'a str>> {
    if separator.is_empty() {
        return Err(Error::invalid_argument(
            "explode(): Argument #1 ($separator) cannot be empty",
        ));
    }
    if limit < 0 {
        let mut parts: Vec<_> = value.split(separator).collect();
        let drop = usize::try_from(limit.unsigned_abs()).unwrap_or(usize::MAX);
        parts.truncate(parts.len().saturating_sub(drop));
        return Ok(parts);
    }
    Ok(value
        .splitn(usize::try_from(limit.max(1)).unwrap_or(usize::MAX), separator)
        .collect())
}

fn type_name(kind: PhpKind<'_>) -> &'static str {
    match kind {
        PhpKind::Null => "null",
        PhpKind::Bool(false) => "false",
        PhpKind::Bool(true) => "true",
        PhpKind::Int(_) => "int",
        PhpKind::Float(_) => "float",
        PhpKind::String(_) => "string",
        PhpKind::Array(_) => "array",
    }
}
