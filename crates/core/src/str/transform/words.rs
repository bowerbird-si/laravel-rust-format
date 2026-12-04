use super::text::byte_mask;
use crate::{Error, Result};

/// Counts words like Laravel's `Str::wordCount($string)` in PHP's default C locale.
/// ASCII letters, apostrophes and hyphens can form words.
///
/// ```
/// use laravel_rust_format_core::str::word_count;
/// assert_eq!(word_count("don't stop now"), 3);
/// assert_eq!(word_count("東京"), 0);
/// ```
pub fn word_count(value: &str) -> usize {
    word_count_with(value, b"")
}

/// Counts words like Laravel's `Str::wordCount($string, $characters)` in PHP's
/// default C locale. The additional character list contains bytes and PHP-style ranges.
///
/// ```
/// use laravel_rust_format_core::str::word_count_with;
/// assert_eq!(word_count_with("123 and 45", b"0..9"), 3);
/// ```
pub fn word_count_with(value: &str, characters: &[u8]) -> usize {
    let extra = byte_mask(characters);
    let mut bytes = value.as_bytes();
    if bytes
        .first()
        .is_some_and(|&byte| matches!(byte, b'-' | b'\'') && !extra[byte as usize])
    {
        bytes = &bytes[1..];
    }
    if !extra[b'-' as usize] {
        bytes = bytes.strip_suffix(b"-").unwrap_or(bytes);
    }
    bytes
        .split(|&byte| !(byte.is_ascii_alphabetic() || matches!(byte, b'-' | b'\'') || extra[byte as usize]))
        .filter(|word| !word.is_empty())
        .count()
}

/// Wraps on spaces to 75 columns with LF, as in Laravel's default `Str::wordWrap`.
///
/// ```
/// use laravel_rust_format_core::str::word_wrap;
/// assert_eq!(word_wrap(&format!("{} end", "x".repeat(75))).unwrap(), format!("{}\nend", "x".repeat(75)));
/// ```
pub fn word_wrap(value: &str) -> Result<String> {
    word_wrap_with(value, 75, "\n", false)
}

/// Wraps text as in Laravel's `Str::wordWrap($string, $characters, $break, $cutLongWords)`.
/// Only ASCII spaces serve as soft break points. For non-ASCII input, width
/// counts Unicode scalars and existing copies of the output break lose their special meaning.
///
/// ```
/// use laravel_rust_format_core::str::word_wrap_with;
/// assert_eq!(word_wrap_with("猫鳥馬 犬", 2, "|", true).unwrap(), "猫鳥|馬|犬");
/// ```
pub fn word_wrap_with(value: &str, width: i64, line_break: &str, cut_long_words: bool) -> Result<String> {
    if value.is_empty() {
        return Ok(String::new());
    }
    if line_break.is_empty() {
        return Err(Error::invalid_argument(
            "wordwrap(): Argument #3 ($break) must not be empty",
        ));
    }
    if width == 0 && cut_long_words {
        return Err(Error::invalid_argument(
            "wordwrap(): Argument #4 ($cut_long_words) cannot be true when argument #2 ($width) is 0",
        ));
    }
    if value.bytes().all(portable_ascii_byte) {
        return wrap_ascii(value, width, line_break, cut_long_words);
    }

    // Mirror Laravel's one-byte placeholders, including for literal SUB bytes.
    // NUL runs are used for break markers so arbitrary user breaks cannot match
    // part of the skeleton or act as placeholders during reconstruction.
    let too_large = || Error::invalid_argument("wordwrap(): output too large");
    let mut skeleton = String::new();
    skeleton.try_reserve_exact(value.len()).map_err(|_| too_large())?;
    let mut replaced = Vec::new();
    let mut nul_run = 0;
    let mut longest_nul_run = 0;
    for character in value.chars() {
        if !character.is_ascii() || character == '\x1a' {
            replaced.try_reserve(1).map_err(|_| too_large())?;
            replaced.push(character);
            skeleton.push('\x1a');
        } else {
            skeleton.push(character);
        }
        if character == '\0' {
            nul_run += 1;
            longest_nul_run = longest_nul_run.max(nul_run);
        } else {
            nul_run = 0;
        }
    }
    let token = crate::php::str_repeat("\0", longest_nul_run + 1)?;
    let wrapped = wrap_ascii(&skeleton, width, &token, cut_long_words)?;
    let mut replaced = replaced.into_iter();
    let breaks = wrapped.matches(&token).count();
    let capacity = wrapped.len() - breaks * token.len();
    let capacity = breaks
        .checked_mul(line_break.len())
        .and_then(|bytes| bytes.checked_add(capacity))
        .and_then(|bytes| bytes.checked_add(value.len() - skeleton.len()))
        .ok_or_else(too_large)?;
    let mut output = String::new();
    output.try_reserve_exact(capacity).map_err(|_| too_large())?;
    for (index, segment) in wrapped.split(&token).enumerate() {
        if index != 0 {
            output.push_str(line_break);
        }
        for character in segment.chars() {
            if character == '\x1a' {
                if let Some(replacement) = replaced.next() {
                    output.push(replacement);
                }
            } else {
                output.push(character);
            }
        }
    }
    Ok(output)
}

fn starts_with_break(value: &[u8], line_break: &[u8]) -> bool {
    let Some(prefix) = value.get(..line_break.len()) else {
        return false;
    };
    // PHP's multibyte-break path uses C-string comparison at each candidate.
    // A matching NUL byte short-circuits even when the remaining bytes differ.
    for (&actual, &expected) in prefix.iter().zip(line_break) {
        if actual != expected {
            return false;
        }
        if actual == 0 {
            break;
        }
    }
    true
}

fn wrap_ascii(value: &str, width: i64, line_break: &str, cut_long_words: bool) -> Result<String> {
    let mut output = String::new();
    let mut append = |chunk: &str| {
        output
            .try_reserve(chunk.len())
            .map_err(|_| Error::invalid_argument("wordwrap(): output too large"))?;
        output.push_str(chunk);
        Ok::<(), Error>(())
    };
    let mut start = 0;
    let mut offset = 0;
    let mut last_space = None;
    while let Some(&byte) = value.as_bytes().get(offset) {
        if starts_with_break(&value.as_bytes()[offset..], line_break.as_bytes()) {
            offset += line_break.len();
            append(&value[start..offset])?;
            start = offset;
            last_space = None;
            continue;
        }

        let column = (offset - start) as i64;
        if byte == b' ' {
            if column >= width {
                append(&value[start..offset])?;
                append(line_break)?;
                start = offset + 1;
                last_space = None;
            } else {
                last_space = Some(offset);
            }
        } else if column >= width {
            if let Some(space_offset) = last_space.take().filter(|&offset| offset > start) {
                append(&value[start..space_offset])?;
                append(line_break)?;
                start = space_offset + 1;
            } else if cut_long_words {
                append(&value[start..offset])?;
                append(line_break)?;
                start = offset;
            }
        }
        offset += 1;
    }
    append(&value[start..])?;
    Ok(output)
}

pub(super) fn portable_ascii_byte(byte: u8) -> bool {
    matches!(byte, b'\t' | b'\n' | b'\r' | 0x10 | 0x13 | b' '..=b'~')
}
