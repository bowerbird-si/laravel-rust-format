use std::borrow::Cow;

use super::casing::lookup;
use super::words::portable_ascii_byte;
use crate::Result;

#[path = "encoding_data.rs"]
mod data;

const BANK_DATA: &[u8] = include_bytes!("encoding_banks.bin");
const VALUE_DATA: &[u8] = include_bytes!("encoding_values.bin");
const BASE64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Encodes bytes as in Laravel's `Str::toBase64`, using the standard alphabet and padding.
///
/// ```
/// use laravel_rust_format_core::str::to_base64;
/// assert_eq!(to_base64("é"), "w6k=");
/// assert_eq!(to_base64([0xff, 0x00]), "/wA=");
/// ```
pub fn to_base64(value: impl AsRef<[u8]>) -> String {
    let value = value.as_ref();
    let mut output = String::with_capacity(value.len().div_ceil(3) * 4);
    for chunk in value.chunks(3) {
        let first = chunk[0];
        let second = chunk.get(1).copied().unwrap_or_default();
        let third = chunk.get(2).copied().unwrap_or_default();
        output.push(BASE64[(first >> 2) as usize] as char);
        output.push(BASE64[((first & 3) << 4 | second >> 4) as usize] as char);
        output.push(if chunk.len() > 1 {
            BASE64[((second & 15) << 2 | third >> 6) as usize] as char
        } else {
            '='
        });
        output.push(if chunk.len() > 2 {
            BASE64[(third & 63) as usize] as char
        } else {
            '='
        });
    }
    output
}

/// Decodes bytes as in Laravel's permissive `Str::fromBase64($string)`.
/// Nonalphabet bytes are ignored. The decoded bytes can be arbitrary binary data.
///
/// ```
/// use laravel_rust_format_core::str::from_base64;
/// assert_eq!(from_base64("/!wA=~"), [0xff, 0x00]);
/// ```
pub fn from_base64(value: impl AsRef<[u8]>) -> Vec<u8> {
    from_base64_with(value, false).expect("permissive decoding")
}

/// Decodes as in Laravel's `Str::fromBase64($string, $strict)`.
/// Strict decoding returns `None` for malformed alphabet or padding, and accepts unpadded input.
///
/// ```
/// use laravel_rust_format_core::str::from_base64_with;
/// assert_eq!(from_base64_with("YQ", true), Some(b"a".to_vec()));
/// assert_eq!(from_base64_with("YQ=", true), None);
/// ```
pub fn from_base64_with(value: impl AsRef<[u8]>, strict: bool) -> Option<Vec<u8>> {
    let value = value.as_ref();
    let mut output = Vec::with_capacity(value.len() / 4 * 3);
    let mut digits = 0;
    let mut padding = 0;
    let mut pending = 0;
    for &byte in value {
        let digit = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => {
                padding += 1;
                continue;
            }
            b' ' | b'\t' | b'\r' | b'\n' => continue,
            _ if strict => return None,
            _ => continue,
        };
        if strict && padding != 0 {
            return None;
        }
        match digits % 4 {
            0 => pending = digit << 2,
            1 => {
                output.push(pending | digit >> 4);
                pending = digit << 4;
            }
            2 => {
                output.push(pending | digit >> 2);
                pending = digit << 6;
            }
            _ => output.push(pending | digit),
        }
        digits += 1;
    }
    if strict && (digits % 4 == 1 || (padding > 0 && (padding > 2 || (digits + padding) % 4 != 0))) {
        return None;
    }
    Some(output)
}

fn transliteration(character: char) -> Option<&'static str> {
    let point = u32::from(character);
    let bank = data::BANKS.binary_search(&(point >> 8)).ok()?;
    let slot = (bank * 256 + (point as usize & 255)) * 2;
    let index = u16::from_le_bytes(BANK_DATA[slot..slot + 2].try_into().expect("bank entry"));
    if index == 0 {
        return None;
    }
    let offset = index as usize * 4;
    let start = u32::from_le_bytes(VALUE_DATA[offset..offset + 4].try_into().expect("value offset"));
    let end = u32::from_le_bytes(VALUE_DATA[offset + 4..offset + 8].try_into().expect("end offset"));
    let pool = &VALUE_DATA[data::VALUE_INDEX_BYTES..];
    Some(std::str::from_utf8(&pool[start as usize..end as usize]).expect("UTF-8 table entry"))
}

fn ascii(value: &str) -> bool {
    value.bytes().all(portable_ascii_byte)
}

fn clean<'a>(value: &'a str, unknown: Option<&str>) -> Cow<'a, str> {
    if unknown != Some("?")
        && !value
            .bytes()
            .any(|byte| matches!(byte, 0xc2 | 0xe2 | 0..=8 | 11 | 12 | 14..=31 | 127))
    {
        return Cow::Borrowed(value);
    }

    let mut normalized = String::with_capacity(value.len());
    for character in value.chars() {
        if let Some(replacement) = lookup(character, data::BIDI)
            .or_else(|| lookup(character, data::WHITESPACE))
            .or_else(|| lookup(character, data::MSWORD))
        {
            normalized.push_str(replacement);
        } else if !matches!(character, '\0'..='\x08' | '\x0b'..='\x0c' | '\x0e'..='\x1f' | '\x7f') {
            normalized.push(character);
        }
    }
    Cow::Owned(normalized)
}

fn portable(value: &str, unknown: Option<&str>) -> String {
    let mut output = String::with_capacity(value.len());
    for character in value.chars() {
        if character.is_ascii() {
            output.push(character);
        } else {
            match transliteration(character) {
                Some("") if unknown.is_none() => output.push(character),
                Some(mapped) => output.push_str(mapped),
                None => match unknown {
                    Some(unknown) => output.push_str(unknown),
                    None => output.push(character),
                },
            }
        }
    }
    output
}

/// Transliterates as in Laravel's `Str::transliterate($string)`, using portable-ascii's
/// bank tables and `?` for unknown characters.
///
/// ```
/// use laravel_rust_format_core::str::transliterate;
/// assert_eq!(transliterate("déjà σσς 🦋"), "deja sss ?");
/// ```
pub fn transliterate(value: &str) -> String {
    transliterate_with(value, Some("?"))
}

/// Transliterates as in Laravel's `Str::transliterate($string, $unknown, false)`.
/// `None` preserves unknown characters and characters with an empty mapping.
///
/// ```
/// use laravel_rust_format_core::str::transliterate_with;
/// assert_eq!(transliterate_with("déjà 🦋", None), "deja 🦋");
/// ```
pub fn transliterate_with(value: &str, unknown: Option<&str>) -> String {
    if ascii(value) {
        return value.into();
    }
    portable(&clean(value, unknown), unknown)
}

/// Applies Laravel's strict `Str::transliterate($string, $unknown, true)` pipeline.
/// Supply an ICU transliterator with the production ICU version and the rules
/// `NFKC; [:Nonspacing Mark:] Remove; NFKC; Any-Latin; Latin-ASCII;`.
/// Like portable-ascii, it calls ICU only if a string still needs transliteration after cleanup.
///
/// ```
/// use laravel_rust_format_core::str::transliterate_strict;
/// let output = transliterate_strict("déjà 🦋", Some("?"), |text| {
///     assert_eq!(text, "déjà 🦋");
///     Ok("deja 🦋".into()) // Output of the ICU rules for this input.
/// });
/// assert_eq!(output.unwrap(), "deja ?");
/// ```
pub fn transliterate_strict(
    value: &str,
    unknown: Option<&str>,
    intl: impl FnOnce(&str) -> Result<String>,
) -> Result<String> {
    if ascii(value) {
        return Ok(value.into());
    }
    let cleaned = clean(value, unknown);
    if ascii(&cleaned) {
        return Ok(cleaned.into_owned());
    }
    let translated = intl(&cleaned)?;
    Ok(portable(&translated, unknown))
}
