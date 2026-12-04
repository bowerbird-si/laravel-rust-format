use std::fmt::Write as _;

use crate::{
    Error, Result,
    php::{AsPhpValue, PhpKeyRef, PhpKind, strval},
};

/// PHP's `addslashes($string)`. Escapes apostrophes, double quotes, backslashes, and NUL.
///
/// ```
/// use laravel_rust_format_core::php::addslashes;
/// assert_eq!(addslashes("'é\0"), "\\'é\\0");
/// ```
pub fn addslashes(value: &str) -> String {
    escape(value, |c| matches!(c, '\'' | '"' | '\\' | '\0'), true)
}

/// PHP's `stripslashes($string)`. A lone final backslash disappears.
///
/// ```
/// use laravel_rust_format_core::php::stripslashes;
/// assert_eq!(stripslashes("\\'\\0\\x\\"), "'\0x");
/// ```
pub fn stripslashes(value: &str) -> String {
    let mut output = String::new();
    let mut characters = value.chars();
    while let Some(character) = characters.next() {
        if character == '\\' {
            if let Some(escaped) = characters.next() {
                output.push(if escaped == '0' { '\0' } else { escaped });
            }
        } else {
            output.push(character);
        }
    }
    output
}

/// PHP's `quotemeta($string)`. Escapes PHP's fixed punctuation set.
///
/// ```
/// use laravel_rust_format_core::php::quotemeta;
/// assert_eq!(quotemeta(".#-={}"), "\\.#-={}");
/// ```
pub fn quotemeta(value: &str) -> String {
    escape(
        value,
        |c| matches!(c, '.' | '\\' | '+' | '*' | '?' | '[' | '^' | ']' | '$' | '(' | ')'),
        false,
    )
}

fn escape(value: &str, meta: impl Fn(char) -> bool, escape_nul: bool) -> String {
    let mut output = String::with_capacity(value.len());
    for character in value.chars() {
        if meta(character) {
            output.push('\\');
        }
        output.push(if character == '\0' && escape_nul {
            '0'
        } else {
            character
        });
    }
    output
}

/// PHP's `urlencode($string)`. Spaces become plus signs and tildes are encoded.
///
/// ```
/// use laravel_rust_format_core::php::urlencode;
/// assert_eq!(urlencode("a +~é"), "a+%2B%7E%C3%A9");
/// ```
pub fn urlencode(value: &str) -> String {
    url_encode(value, QueryEncoding::Rfc1738)
}

/// PHP's `rawurlencode($string)`. Encodes spaces as `%20` and preserves tildes.
///
/// ```
/// use laravel_rust_format_core::php::rawurlencode;
/// assert_eq!(rawurlencode("a +~é"), "a%20%2B~%C3%A9");
/// ```
pub fn rawurlencode(value: &str) -> String {
    url_encode(value, QueryEncoding::Rfc3986)
}

/// PHP's `urldecode($string)`. Decodes escapes to bytes and converts plus signs to spaces.
///
/// ```
/// use laravel_rust_format_core::php::urldecode;
/// assert_eq!(urldecode("+%FF%2b%GG"), [b' ', 0xff, b'+', b'%', b'G', b'G']);
/// ```
pub fn urldecode(value: &str) -> Vec<u8> {
    url_decode(value, true)
}

/// PHP's `rawurldecode($string)`. Only valid percent escapes are decoded.
///
/// ```
/// use laravel_rust_format_core::php::rawurldecode;
/// assert_eq!(rawurldecode("+%2b"), b"++");
/// ```
pub fn rawurldecode(value: &str) -> Vec<u8> {
    url_decode(value, false)
}

fn url_encode(value: &str, encoding: QueryEncoding) -> String {
    let mut output = String::with_capacity(value.len());
    push_url_encoded(&mut output, value, encoding);
    output
}

fn push_url_encoded(output: &mut String, value: &str, encoding: QueryEncoding) {
    for byte in value.bytes() {
        match byte {
            b'-' | b'_' | b'.' | b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' => output.push(char::from(byte)),
            b'~' if encoding == QueryEncoding::Rfc3986 => output.push('~'),
            b' ' if encoding == QueryEncoding::Rfc1738 => output.push('+'),
            _ => {
                let _ = write!(output, "%{byte:02X}");
            }
        }
    }
}

fn url_decode(value: &str, plus_as_space: bool) -> Vec<u8> {
    let mut bytes = value.as_bytes();
    let mut output = Vec::with_capacity(bytes.len());
    while let Some((&byte, rest)) = bytes.split_first() {
        if byte == b'%'
            && let [first, second, tail @ ..] = rest
            && let (Some(first), Some(second)) = (char::from(*first).to_digit(16), char::from(*second).to_digit(16))
        {
            output.push((first * 16 + second) as u8);
            bytes = tail;
        } else {
            output.push(if byte == b'+' && plus_as_space { b' ' } else { byte });
            bytes = rest;
        }
    }
    output
}

/// PHP's URL encoding modes for `http_build_query`.
///
/// ```
/// use laravel_rust_format_core::php::{PhpArray, PhpValue, QueryEncoding, http_build_query_with};
/// let mut params = PhpArray::default();
/// params.append(PhpValue::String("a b".into())).unwrap();
/// assert_eq!(http_build_query_with(&params, "", "&", QueryEncoding::Rfc3986).unwrap(), "0=a%20b");
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QueryEncoding {
    /// PHP `PHP_QUERY_RFC1738`, where spaces become `+`.
    Rfc1738,
    /// PHP `PHP_QUERY_RFC3986`, where spaces become `%20`.
    Rfc3986,
}

impl QueryEncoding {
    /// Converts the integer mode accepted by PHP's `http_build_query`. Values other
    /// than `PHP_QUERY_RFC3986` fall back to RFC 1738.
    ///
    /// ```
    /// use laravel_rust_format_core::php::QueryEncoding;
    /// assert_eq!(QueryEncoding::from_php(2), QueryEncoding::Rfc3986);
    /// assert_eq!(QueryEncoding::from_php(0), QueryEncoding::Rfc1738);
    /// ```
    pub fn from_php(value: i64) -> Self {
        if value == 2 { Self::Rfc3986 } else { Self::Rfc1738 }
    }
}

/// PHP's `http_build_query($data)` on arrays, with RFC 1738 encoding and `&` separators.
///
/// ```
/// use laravel_rust_format_core::php::{PhpArray, PhpValue, http_build_query};
/// let mut params = PhpArray::default();
/// params.append(PhpValue::String("a b".into())).unwrap();
/// assert_eq!(http_build_query(&params).unwrap(), "0=a+b");
/// ```
pub fn http_build_query(data: &(impl AsPhpValue + ?Sized)) -> Result<String> {
    http_build_query_with(data, "", "&", QueryEncoding::Rfc1738)
}

/// PHP's `http_build_query($data, $numeric_prefix, $arg_separator, $encoding_type)`
/// on PHP arrays. Nulls and empty arrays are omitted. Only top-level integer keys gain a prefix.
///
/// ```
/// use laravel_rust_format_core::php::{PhpArray, PhpValue, QueryEncoding, http_build_query_with};
/// let mut params = PhpArray::default();
/// params.append(PhpValue::Bool(false)).unwrap();
/// params.append(PhpValue::Null).unwrap();
/// assert_eq!(http_build_query_with(&params, "n", ";", QueryEncoding::Rfc3986).unwrap(), "n0=0");
/// ```
pub fn http_build_query_with(
    data: &(impl AsPhpValue + ?Sized),
    numeric_prefix: &str,
    separator: &str,
    encoding: QueryEncoding,
) -> Result<String> {
    let kind = data.kind();
    if !matches!(kind, PhpKind::Array(_)) {
        return Err(Error::new(
            crate::ErrorKind::TypeError,
            format!(
                "http_build_query(): Argument #1 ($data) must be of type array, {} given",
                super::type_name(kind)
            ),
        ));
    }
    let mut query = Query {
        output: String::new(),
        separator,
        encoding,
    };
    let mut path = String::new();
    for (key, value) in data.entries() {
        path.clear();
        if matches!(key, PhpKeyRef::Int(_)) {
            path.push_str(numeric_prefix);
        }
        query.push_key(&mut path, key);
        query.append(&mut path, value, 1)?;
    }
    Ok(query.output)
}

struct Query<'a> {
    output: String,
    separator: &'a str,
    encoding: QueryEncoding,
}

impl Query<'_> {
    fn push_key(&self, path: &mut String, key: PhpKeyRef<'_>) {
        match key {
            PhpKeyRef::Int(key) => {
                let _ = write!(path, "{key}");
            }
            PhpKeyRef::String(key) => push_url_encoded(path, key, self.encoding),
        }
    }

    fn append(&mut self, path: &mut String, value: &(impl AsPhpValue + ?Sized), depth: usize) -> Result<()> {
        match value.kind() {
            PhpKind::Null => {}
            PhpKind::Array(_) => {
                crate::error::check_array_depth(depth)?;
                let saved = path.len();
                for (key, element) in value.entries() {
                    path.push_str("%5B");
                    self.push_key(path, key);
                    path.push_str("%5D");
                    self.append(path, element, depth + 1)?;
                    path.truncate(saved);
                }
            }
            kind => {
                if !self.output.is_empty() {
                    self.output.push_str(self.separator);
                }
                self.output.push_str(path);
                self.output.push('=');
                match kind {
                    PhpKind::Bool(value) => self.output.push(if value { '1' } else { '0' }),
                    PhpKind::String(value) => push_url_encoded(&mut self.output, value, self.encoding),
                    _ => push_url_encoded(&mut self.output, &strval(value), self.encoding),
                }
            }
        }
        Ok(())
    }
}

const BASE64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// PHP's `base64_encode($string)`. Accepts UTF-8 or arbitrary bytes without adding line breaks.
///
/// ```
/// use laravel_rust_format_core::php::base64_encode;
/// assert_eq!(base64_encode(&[0xff, 0x00]), "/wA=");
/// ```
pub fn base64_encode(value: &(impl AsRef<[u8]> + ?Sized)) -> String {
    let bytes = value.as_ref();
    let mut encoded = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let first = chunk[0];
        let second = chunk.get(1).copied().unwrap_or(0);
        let third = chunk.get(2).copied().unwrap_or(0);
        encoded.push(char::from(BASE64[usize::from(first >> 2)]));
        encoded.push(char::from(BASE64[usize::from((first & 3) << 4 | second >> 4)]));
        encoded.push(if chunk.len() > 1 {
            char::from(BASE64[usize::from((second & 15) << 2 | third >> 6)])
        } else {
            '='
        });
        encoded.push(if chunk.len() > 2 {
            char::from(BASE64[usize::from(third & 63)])
        } else {
            '='
        });
    }
    encoded
}

/// PHP's `base64_decode($string)`. Nonalphabet bytes are skipped, including padding.
///
/// ```
/// use laravel_rust_format_core::php::base64_decode;
/// assert_eq!(base64_decode("Z!g="), b"f");
/// ```
pub fn base64_decode(value: &str) -> Vec<u8> {
    base64_decode_bytes(value.as_bytes())
}

pub(crate) fn base64_decode_bytes(value: &[u8]) -> Vec<u8> {
    // All rejection branches in decode_base64 require strict mode.
    #[expect(clippy::expect_used)]
    let decoded = decode_base64(value, false).expect("permissive base64 always decodes");
    decoded
}

/// PHP's `base64_decode($string, $strict)`. Returns `None` where PHP returns false.
///
/// ```
/// use laravel_rust_format_core::php::base64_decode_with;
/// assert_eq!(base64_decode_with("Zg", true).as_deref(), Some(b"f".as_slice()));
/// assert_eq!(base64_decode_with("Zg=", true), None);
/// ```
pub fn base64_decode_with(value: &str, strict: bool) -> Option<Vec<u8>> {
    decode_base64(value.as_bytes(), strict)
}

fn decode_base64(value: &[u8], strict: bool) -> Option<Vec<u8>> {
    let mut output = Vec::with_capacity(value.len() / 4 * 3);
    let mut partial = 0u8;
    let mut bits = 0;
    let mut padding = 0;
    let mut digits = 0;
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
        digits += 1;
        if bits >= 2 {
            output.push((partial << (8 - bits)) | (digit >> (bits - 2)));
            bits -= 2;
        } else {
            bits += 6;
        }
        partial = digit;
    }
    if strict && (digits % 4 == 1 || (padding != 0 && (padding > 2 || (digits + padding) % 4 != 0))) {
        return None;
    }
    Some(output)
}

/// PHP's `bin2hex($string)`. Accepts UTF-8 or arbitrary bytes and produces lowercase hex.
///
/// ```
/// use laravel_rust_format_core::php::bin2hex;
/// assert_eq!(bin2hex(&[0, 0xff]), "00ff");
/// ```
pub fn bin2hex(value: &(impl AsRef<[u8]> + ?Sized)) -> String {
    let bytes = value.as_ref();
    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(output, "{byte:02x}");
    }
    output
}

/// PHP's `crc32($string)`: IEEE CRC-32, interpreted as unsigned on 64-bit PHP.
///
/// ```
/// use laravel_rust_format_core::php::crc32;
/// assert_eq!(crc32("123456789"), 3_421_780_262);
/// ```
pub fn crc32(value: &(impl AsRef<[u8]> + ?Sized)) -> u32 {
    let mut remainder = !0u32;
    for byte in value.as_ref() {
        remainder ^= u32::from(*byte);
        for _ in 0..8 {
            let feedback = 0u32.wrapping_sub(remainder & 1);
            remainder = (remainder >> 1) ^ (0xedb8_8320 & feedback);
        }
    }
    !remainder
}
