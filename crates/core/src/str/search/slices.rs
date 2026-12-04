use std::borrow::Cow;

use crate::{
    Error, Result,
    php::{PhpArray, PhpKey, PhpKeyRef, PhpValue},
};

use super::encoding::Encoding;

/// Laravel's `Str::length` in UTF-8. Counts Unicode scalars, including combining marks.
///
/// ```
/// use laravel_rust_format_core::str::length;
/// assert_eq!(length("e\u{301}🙂"), 3);
/// ```
pub fn length(value: &str) -> usize {
    value.chars().count()
}

/// Laravel's `Str::length` with an encoding name. PHP interprets the existing bytes
/// in that encoding. Supports the encodings accepted by [position_with].
///
/// ```
/// use laravel_rust_format_core::str::length_with;
/// assert_eq!(length_with("é🙂", "8bit").unwrap(), 6);
/// ```
pub fn length_with(value: &str, encoding: &str) -> Result<usize> {
    Ok(Encoding::parse(encoding, "mb_strlen", 2)?.length(value))
}

/// Laravel's `Str::position` in UTF-8 from offset zero. An empty needle matches at zero.
///
/// ```
/// use laravel_rust_format_core::str::position;
/// assert_eq!(position("é🙂z", "z"), Some(2));
/// assert_eq!(position("", ""), Some(0));
/// ```
pub fn position(haystack: &str, needle: &str) -> Option<usize> {
    haystack.find(needle).map(|byte| length(&haystack[..byte]))
}

/// Laravel's `Str::position` with a signed offset and optional encoding name. Negative
/// offsets are relative to the end. Offset and result are characters in UTF-8 and
/// bytes in single-byte encodings. Also supports UTF-16, UTF-32, UCS-2 and UCS-4
/// with their PHP byte-order variants and aliases.
///
/// ```
/// use laravel_rust_format_core::str::position_with;
/// assert_eq!(position_with("éaéa", "a", -2, None).unwrap(), Some(3));
/// assert_eq!(position_with("éaéa", "a", 0, Some("8bit")).unwrap(), Some(2));
/// ```
pub fn position_with(haystack: &str, needle: &str, offset: i64, encoding: Option<&str>) -> Result<Option<usize>> {
    let bad_offset =
        || Error::invalid_argument("mb_strpos(): Argument #3 ($offset) must be contained in argument #1 ($haystack)");
    let encoding = Encoding::parse(encoding.unwrap_or("UTF-8"), "mb_strpos", 4)?;
    if let Encoding::Utf8 = encoding {
        let start = signed_offset(offset, length(haystack)).ok_or_else(bad_offset)?;
        let tail = &haystack[byte_index(haystack, start)..];
        return Ok(position(tail, needle).map(|index| start + index));
    }
    encoding.position(haystack, needle, offset).ok_or_else(bad_offset)
}

pub(super) fn signed_offset(offset: i64, size: usize) -> Option<usize> {
    let index = if offset < 0 {
        size.checked_sub(offset.unsigned_abs() as usize)?
    } else {
        offset as usize
    };
    (index <= size).then_some(index)
}

pub(super) fn clamped_offset(offset: i64, size: usize) -> usize {
    signed_offset(offset, size).unwrap_or(if offset < 0 { 0 } else { size })
}

fn byte_index(text: &str, index: usize) -> usize {
    text.char_indices().nth(index).map_or(text.len(), |(byte, _)| byte)
}

pub(super) fn slice_end(start: usize, size: usize, count: Option<i64>) -> usize {
    match count {
        Some(count) if count < 0 => clamped_offset(count, size).max(start),
        Some(count) => start.saturating_add(count as usize).min(size),
        None => size,
    }
}

/// Laravel's `Str::substr` from the given start to the end of the string.
///
/// ```
/// use laravel_rust_format_core::str::substr;
/// assert_eq!(substr("é🙂z", -2), "🙂z");
/// ```
pub fn substr(value: &str, start: i64) -> &str {
    substr_with(value, start, None)
}

/// Laravel's `Str::substr` in UTF-8 with a signed length. A negative length drops
/// characters from the end of the entire string.
///
/// ```
/// use laravel_rust_format_core::str::substr_with;
/// assert_eq!(substr_with("é🙂z", 1, Some(-1)), "🙂");
/// ```
pub fn substr_with(value: &str, start: i64, count: Option<i64>) -> &str {
    let size = length(value);
    let start = clamped_offset(start, size);
    let end = slice_end(start, size, count);
    &value[byte_index(value, start)..byte_index(value, end)]
}

/// Laravel's `Str::substr` with an explicit encoding. Returns bytes, since a
/// single-byte encoding can cut into a Rust UTF-8 character. UTF-16 may re-encode
/// the selected characters. See [position_with] for supported encodings.
///
/// ```
/// use laravel_rust_format_core::str::substr_encoded;
/// assert_eq!(&*substr_encoded("é", 1, None, "8bit").unwrap(), &[0xa9]);
/// ```
pub fn substr_encoded<'a>(value: &'a str, start: i64, count: Option<i64>, encoding: &str) -> Result<Cow<'a, [u8]>> {
    Ok(Encoding::parse(encoding, "mb_substr", 4)?.slice(value, start, count))
}

/// Laravel's `Str::charAt`. Returns `None` for PHP's out-of-bounds `false`.
///
/// ```
/// use laravel_rust_format_core::str::char_at;
/// assert_eq!(char_at("e\u{301}🙂", -2), Some("\u{301}"));
/// assert_eq!(char_at("é", 1), None);
/// ```
pub fn char_at(value: &str, index: i64) -> Option<&str> {
    let part = substr_with(value, index, Some(1));
    if part.is_empty() || index < 0 && signed_offset(index, length(value)).is_none() {
        return None;
    }
    Some(part)
}

/// Laravel's `Str::take`. Positive limits take from the start and negative limits
/// take from the end.
///
/// ```
/// use laravel_rust_format_core::str::take;
/// assert_eq!(take("a🙂é", -2), "🙂é");
/// ```
pub fn take(value: &str, limit: i64) -> &str {
    if limit < 0 {
        substr(value, limit)
    } else {
        substr_with(value, 0, Some(limit))
    }
}

/// Laravel's `Str::substrCount` over the entire haystack. Matches do not overlap.
/// An empty needle is an error.
///
/// ```
/// use laravel_rust_format_core::str::substr_count;
/// assert_eq!(substr_count("aaaaa", "aa").unwrap(), 2);
/// ```
pub fn substr_count(haystack: &str, needle: &str) -> Result<usize> {
    substr_count_with(haystack, needle, 0, None)
}

/// Laravel's `Str::substrCount` with a byte offset and optional byte length.
/// PHP permits a range to cut through a Unicode character. An out-of-range offset
/// or length is an error.
///
/// ```
/// use laravel_rust_format_core::str::substr_count_with;
/// assert_eq!(substr_count_with("ééx", "é", 1, Some(-1)).unwrap(), 1);
/// ```
pub fn substr_count_with(haystack: &str, needle: &str, offset: i64, count: Option<i64>) -> Result<usize> {
    if needle.is_empty() {
        return Err(Error::invalid_argument(
            "substr_count(): Argument #2 ($needle) must not be empty",
        ));
    }
    let start = signed_offset(offset, haystack.len()).ok_or_else(|| {
        Error::invalid_argument("substr_count(): Argument #3 ($offset) must be contained in argument #1 ($haystack)")
    })?;
    let end = slice_end(start, haystack.len(), count);
    let remaining = (haystack.len() - start) as u64;
    if count.is_some_and(|count| count.unsigned_abs() > remaining) {
        return Err(Error::invalid_argument(
            "substr_count(): Argument #4 ($length) must be contained in argument #1 ($haystack)",
        ));
    }
    // A valid UTF-8 needle cannot begin or end inside a scalar.
    let start = haystack.ceil_char_boundary(start);
    let end = haystack.floor_char_boundary(end);
    Ok(haystack.get(start..end).map_or(0, |text| text.matches(needle).count()))
}

/// Laravel's `Str::substrReplace` for strings with default offset and length.
/// The replacement covers the whole subject.
///
/// ```
/// use laravel_rust_format_core::str::substr_replace;
/// assert_eq!(substr_replace("hello", "hi"), "hi");
/// ```
pub fn substr_replace(value: &str, replacement: &str) -> String {
    substr_replace_with(value, replacement, 0, None)
}

/// Laravel's `Str::substrReplace` for strings with a signed character offset and
/// optional signed length. A negative length keeps that many trailing characters
/// of the suffix beginning at the offset.
///
/// ```
/// use laravel_rust_format_core::str::substr_replace_with;
/// assert_eq!(substr_replace_with("a🙂éz", "_", 1, Some(-1)), "a_z");
/// ```
pub fn substr_replace_with(value: &str, replacement: &str, offset: i64, count: Option<i64>) -> String {
    let prefix = substr_with(value, 0, Some(offset));
    let tail = count.map_or("", |count| substr(substr(value, offset), count));
    [prefix, replacement, tail].concat()
}

/// Laravel's `Str::substrReplace` with scalar or PHP array arguments. The subject's
/// keys survive. Array replacements, offsets, and lengths are consumed by position.
/// Missing entries default to the empty replacement, zero offset, or remaining length.
///
/// ```
/// use laravel_rust_format_core::{php::{PhpArray, PhpValue}, str::substr_replace_values};
/// let text = PhpValue::String("abc".into());
/// let mut replacements = PhpArray::default();
/// replacements.append(PhpValue::String("X".into())).unwrap();
/// assert_eq!(substr_replace_values(&text, &PhpValue::Array(replacements),
///     &PhpValue::Int(1), &PhpValue::Null).unwrap(), PhpValue::String("aX".into()));
/// ```
pub fn substr_replace_values(
    subject: &PhpValue,
    replacement: &PhpValue,
    offset: &PhpValue,
    count: &PhpValue,
) -> Result<PhpValue> {
    use crate::php::AsPhpValue;

    let replace_at = |value: &PhpValue, replacement: &PhpValue, offset: &PhpValue, count: &PhpValue| {
        let value = replace_string(value)?;
        let replacement = replace_string(replacement)?;
        let offset = replace_integer(offset)?.unwrap_or(0);
        let count = replace_integer(count)?;
        Ok(PhpValue::String(substr_replace_with(value, replacement, offset, count)))
    };
    let mut replacements = replacement.entries();
    let mut offsets = offset.entries();
    let mut counts = count.entries();
    if let PhpValue::Array(subject) = subject {
        let mut result = PhpArray::default();
        for (key, value) in subject.entries() {
            let replacement = nth_parameter(replacement, &mut replacements);
            let offset = nth_parameter(offset, &mut offsets);
            let count = nth_parameter(count, &mut counts);
            let key = match key {
                PhpKeyRef::Int(key) => PhpKey::Int(key),
                PhpKeyRef::String(key) => PhpKey::String(key.into()),
            };
            result.insert(key, replace_at(value, replacement, offset, count)?);
        }
        Ok(PhpValue::Array(result))
    } else {
        for (parameter, name) in [(offset, "#3 ($offset)"), (count, "#4 ($length)")] {
            if matches!(parameter, PhpValue::Array(_)) {
                return Err(Error::invalid_argument(format!(
                    "substr_replace(): Argument {name} cannot be an array when working on a single string"
                )));
            }
        }
        replace_at(subject, nth_parameter(replacement, &mut replacements), offset, count)
    }
}

fn nth_parameter<'a>(
    parameter: &'a PhpValue,
    entries: &mut impl Iterator<Item = (crate::php::PhpKeyRef<'a>, &'a PhpValue)>,
) -> &'a PhpValue {
    if matches!(parameter, PhpValue::Array(_)) {
        entries.next().map_or(&PhpValue::Null, |(_, value)| value)
    } else {
        parameter
    }
}

fn replace_string(value: &PhpValue) -> Result<&str> {
    match value {
        PhpValue::String(value) => Ok(value),
        PhpValue::Null => Ok(""),
        _ => Err(Error::invalid_argument("Str::substrReplace expects string values")),
    }
}

fn replace_integer(value: &PhpValue) -> Result<Option<i64>> {
    match value {
        PhpValue::Int(value) => Ok(Some(*value)),
        PhpValue::Null => Ok(None),
        _ => Err(Error::invalid_argument(
            "Str::substrReplace expects integer offsets and lengths",
        )),
    }
}
