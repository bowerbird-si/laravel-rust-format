use std::fmt::Write as _;
use std::ops::{BitOr, BitOrAssign};

use super::{AsPhpValue, PhpKeyRef, PhpKind, decimal::general};
use crate::PhpNumber;
use crate::{Error, Result};

/// Options supported by PHP's `json_encode` helper. Combine flags with `|`.
///
/// ```
/// use laravel_rust_format_core::php::{JsonFlags, json_encode};
/// assert_eq!(json_encode("👋/", JsonFlags::UNESCAPED_UNICODE | JsonFlags::UNESCAPED_SLASHES).unwrap(),
///            r#""👋/""#);
/// ```
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct JsonFlags(u32);

impl JsonFlags {
    /// PHP's default JSON options.
    pub const NONE: Self = Self(0);
    /// PHP's `JSON_HEX_TAG`: escapes angle brackets as Unicode.
    pub const HEX_TAG: Self = Self(1);
    /// PHP's `JSON_HEX_AMP`: escapes ampersands as Unicode.
    pub const HEX_AMP: Self = Self(2);
    /// PHP's `JSON_HEX_APOS`: escapes apostrophes as Unicode.
    pub const HEX_APOS: Self = Self(4);
    /// PHP's `JSON_HEX_QUOT`: escapes quotes as Unicode.
    pub const HEX_QUOT: Self = Self(8);
    /// PHP's `JSON_FORCE_OBJECT`: encodes lists as objects with numeric property names.
    pub const FORCE_OBJECT: Self = Self(16);
    /// PHP's `JSON_NUMERIC_CHECK`: encodes numeric string values as numbers.
    pub const NUMERIC_CHECK: Self = Self(32);
    /// PHP's `JSON_UNESCAPED_SLASHES`: leaves forward slashes literal.
    pub const UNESCAPED_SLASHES: Self = Self(64);
    /// PHP's `JSON_PRETTY_PRINT`: indents members with four spaces.
    pub const PRETTY_PRINT: Self = Self(128);
    /// PHP's `JSON_UNESCAPED_UNICODE`: leaves Unicode literal except for U+2028 and U+2029.
    pub const UNESCAPED_UNICODE: Self = Self(256);
    /// PHP's `JSON_PARTIAL_OUTPUT_ON_ERROR`: replaces nonfinite numbers with zero
    /// and recursive members with null, and permits output past the requested depth.
    pub const PARTIAL_OUTPUT_ON_ERROR: Self = Self(512);
    /// PHP's `JSON_PRESERVE_ZERO_FRACTION`: keeps the float spelling `1.0` and `-0.0`.
    pub const PRESERVE_ZERO_FRACTION: Self = Self(1024);
    /// PHP's `JSON_UNESCAPED_LINE_TERMINATORS`: with Unicode unescaped, leaves U+2028 and U+2029 literal.
    pub const UNESCAPED_LINE_TERMINATORS: Self = Self(2048);
    /// PHP's `JSON_INVALID_UTF8_IGNORE`: drops malformed units in [`json_encode_bytes`].
    pub const INVALID_UTF8_IGNORE: Self = Self(1 << 20);
    /// PHP's `JSON_INVALID_UTF8_SUBSTITUTE`: replaces malformed units in [`json_encode_bytes`] with U+FFFD.
    pub const INVALID_UTF8_SUBSTITUTE: Self = Self(1 << 21);
    /// PHP's `JSON_THROW_ON_ERROR`. Rust reports errors through `Result` with or without this flag.
    pub const THROW_ON_ERROR: Self = Self(1 << 22);
    /// Default HTML-safe flags for Blade's `@json` directive.
    pub const BLADE: Self = Self(Self::HEX_TAG.0 | Self::HEX_APOS.0 | Self::HEX_AMP.0 | Self::HEX_QUOT.0);

    /// Interprets an integer bitmask as in PHP's `json_encode($value, $flags)`.
    /// Unknown bits have no effect.
    ///
    /// ```
    /// use laravel_rust_format_core::php::JsonFlags;
    /// assert_eq!(JsonFlags::from_bits(128), JsonFlags::PRETTY_PRINT);
    /// ```
    pub const fn from_bits(bits: u32) -> Self {
        Self(bits)
    }

    /// Clears the given PHP `json_encode` option bits.
    ///
    /// ```
    /// use laravel_rust_format_core::php::JsonFlags;
    /// assert_eq!(JsonFlags::HEX_TAG.without(JsonFlags::HEX_TAG), JsonFlags::NONE);
    /// ```
    pub const fn without(self, flags: Self) -> Self {
        Self(self.0 & !flags.0)
    }

    fn has(self, flag: Self) -> bool {
        self.0 & flag.0 != 0
    }
}

impl BitOr for JsonFlags {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self {
        Self(self.0 | rhs.0)
    }
}

impl BitOrAssign for JsonFlags {
    fn bitor_assign(&mut self, rhs: Self) {
        *self = *self | rhs;
    }
}

/// PHP's `json_encode($value, $flags, 512)`, with default `serialize_precision=-1`.
///
/// PHP arrays serialize as lists only when the keys in order are `0, 1, …`. Nonfinite floats
/// and arrays nested beyond depth 512 return [`crate::ErrorKind::JsonException`].
///
/// ```
/// use laravel_rust_format_core::php::{JsonFlags, json_encode};
/// assert_eq!(json_encode("</script>", JsonFlags::BLADE).unwrap(), r#""\u003C\/script\u003E""#);
/// assert_eq!(json_encode(&1.0, JsonFlags::PRESERVE_ZERO_FRACTION).unwrap(), "1.0");
/// assert!(json_encode(&f64::NAN, JsonFlags::NONE).is_err());
/// ```
pub fn json_encode(value: &(impl AsPhpValue + ?Sized), flags: JsonFlags) -> Result<String> {
    json_encode_with(value, flags, 512)
}

/// PHP's `json_encode($value, $flags, $depth)`.
///
/// Scalars do not count toward depth. PHP's partial-output flag takes precedence over
/// the throw flag. PHP interprets depth as a signed 32-bit integer.
/// Use [`json_encode_bytes`] when encoding a PHP byte string.
///
/// ```
/// use laravel_rust_format_core::php::{JsonFlags, PhpArray, json_encode_with};
/// assert_eq!(json_encode_with("01", JsonFlags::NUMERIC_CHECK, 1).unwrap(), "1");
/// assert!(json_encode_with(&PhpArray::default(), JsonFlags::THROW_ON_ERROR, 0).is_err());
/// ```
pub fn json_encode_with(value: &(impl AsPhpValue + ?Sized), flags: JsonFlags, depth: i64) -> Result<String> {
    let mut encoder = Encoder {
        flags,
        out: String::new(),
    };
    encoder.encode(value, i64::from(depth as i32))?;
    Ok(encoder.out)
}

/// PHP's `json_encode($string, $flags)` for a PHP byte string.
///
/// The ignore flag takes precedence over substitution. With neither flag, malformed UTF-8
/// returns a JSON error, or emits `null` if partial output is requested.
///
/// ```
/// use laravel_rust_format_core::php::{JsonFlags, json_encode_bytes};
/// assert_eq!(json_encode_bytes(b"a\xffb", JsonFlags::INVALID_UTF8_SUBSTITUTE).unwrap(), r#""a\ufffdb""#);
/// assert_eq!(json_encode_bytes(b"a\xffb", JsonFlags::INVALID_UTF8_IGNORE).unwrap(), r#""ab""#);
/// ```
pub fn json_encode_bytes(bytes: &[u8], flags: JsonFlags) -> Result<String> {
    if let Ok(text) = std::str::from_utf8(bytes) {
        return json_encode(text, flags);
    }

    let ignore = flags.has(JsonFlags::INVALID_UTF8_IGNORE);
    let substitute = flags.has(JsonFlags::INVALID_UTF8_SUBSTITUTE);
    if !ignore && !substitute {
        if flags.has(JsonFlags::PARTIAL_OUTPUT_ON_ERROR) {
            return Ok("null".into());
        }
        return Err(json_error("Malformed UTF-8 characters, possibly incorrectly encoded"));
    }

    // Malformed input is never numeric in PHP, even if removing malformed bytes
    // produces a numeric-looking string.
    let mut encoder = Encoder {
        flags,
        out: String::new(),
    };
    encoder.out.push('"');
    let mut rest = bytes;
    loop {
        match std::str::from_utf8(rest) {
            Ok(valid) => {
                encoder.string_body(valid);
                break;
            }
            Err(error) => {
                let (prefix, invalid) = rest.split_at(error.valid_up_to());
                if let Ok(prefix) = std::str::from_utf8(prefix) {
                    encoder.string_body(prefix);
                }
                if !ignore {
                    encoder.string_body("\u{fffd}");
                }
                rest = &invalid[malformed_width(invalid)..];
            }
        }
    }
    encoder.out.push('"');
    Ok(encoder.out)
}

// PHP consumes the continuation bytes of a structurally recognizable unit even when
// the code point is out of range, a surrogate, or overlong.
fn malformed_width(bytes: &[u8]) -> usize {
    let width = match bytes[0] {
        0xc2..=0xdf => 2,
        0xe0..=0xef => 3,
        0xf0..=0xf4 => 4,
        _ => 1,
    };
    1 + bytes[1..]
        .iter()
        .take(width - 1)
        .take_while(|&&byte| byte & 0xc0 == 0x80)
        .count()
}

struct Encoder {
    flags: JsonFlags,
    out: String,
}

struct Frame<'a, T: ?Sized> {
    entries: std::vec::IntoIter<(PhpKeyRef<'a>, &'a T)>,
    identity: (*const (), &'static str),
    list: bool,
    first: bool,
}

impl Encoder {
    fn encode<V: AsPhpValue + ?Sized>(&mut self, root: &V, max_depth: i64) -> Result<()> {
        let partial = self.flags.has(JsonFlags::PARTIAL_OUTPUT_ON_ERROR);
        let mut stack = Vec::new();
        let mut ancestors = std::collections::HashSet::new();
        if let Some(frame) = self.start(root)? {
            ancestors.insert(frame.identity);
            stack.push(frame);
        }
        while let Some(depth) = stack.len().checked_sub(1) {
            let frame = &mut stack[depth];
            let Some((key, value)) = frame.entries.next() else {
                if !partial && (depth as i64) >= max_depth {
                    return Err(json_error("Maximum stack depth exceeded"));
                }
                if !frame.first {
                    self.indent(depth);
                }
                self.out.push(if frame.list { ']' } else { '}' });
                ancestors.remove(&frame.identity);
                stack.pop();
                continue;
            };
            if !frame.first {
                self.out.push(',');
            }
            frame.first = false;
            self.indent(depth + 1);
            if !frame.list {
                match key {
                    PhpKeyRef::Int(key) => {
                        let _ = write!(self.out, "\"{key}\"");
                    }
                    PhpKeyRef::String(key) => self.string(key),
                }
                self.out.push(':');
                if self.flags.has(JsonFlags::PRETTY_PRINT) {
                    self.out.push(' ');
                }
            }
            if matches!(value.kind(), PhpKind::Array(_)) && ancestors.contains(&identity(value)) {
                if !partial {
                    return Err(json_error("Recursion detected"));
                }
                self.out.push_str("null");
            } else if let Some(frame) = self.start(value)? {
                ancestors.insert(frame.identity);
                stack.push(frame);
            }
        }
        Ok(())
    }

    fn start<'a, V: AsPhpValue + ?Sized>(&mut self, value: &'a V) -> Result<Option<Frame<'a, V::Element>>> {
        match value.kind() {
            PhpKind::Null => self.out.push_str("null"),
            PhpKind::Bool(value) => self.out.push_str(if value { "true" } else { "false" }),
            PhpKind::Int(value) => self.number(PhpNumber::Int(value))?,
            PhpKind::Float(value) => self.number(PhpNumber::Float(value))?,
            PhpKind::String(value) => {
                if self.flags.has(JsonFlags::NUMERIC_CHECK)
                    && let Some(number) = PhpNumber::from_numeric_str(value)
                    && number.as_f64().is_finite()
                {
                    self.number(number)?;
                } else {
                    self.string(value);
                }
            }
            PhpKind::Array(_) => {
                let entries: Vec<_> = value.entries().collect();
                let list = !self.flags.has(JsonFlags::FORCE_OBJECT)
                    && !value.is_json_object()
                    && entries
                        .iter()
                        .enumerate()
                        .all(|(index, (key, _))| *key == PhpKeyRef::Int(index as i64));
                self.out.push(if list { '[' } else { '{' });
                return Ok(Some(Frame {
                    entries: entries.into_iter(),
                    identity: identity(value),
                    list,
                    first: true,
                }));
            }
        }
        Ok(None)
    }

    fn number(&mut self, number: PhpNumber) -> Result<()> {
        match number {
            PhpNumber::Int(value) => {
                let _ = write!(self.out, "{value}");
            }
            PhpNumber::Float(value) if value.is_finite() => {
                let text = general(value, None, 'e');
                self.out.push_str(&text);
                if self.flags.has(JsonFlags::PRESERVE_ZERO_FRACTION) && !text.contains('.') {
                    self.out.push_str(".0");
                }
            }
            PhpNumber::Float(_) if self.flags.has(JsonFlags::PARTIAL_OUTPUT_ON_ERROR) => self.out.push('0'),
            PhpNumber::Float(_) => return Err(json_error("Inf and NaN cannot be JSON encoded")),
        }
        Ok(())
    }

    fn indent(&mut self, depth: usize) {
        if self.flags.has(JsonFlags::PRETTY_PRINT) {
            self.out.push('\n');
            self.out.extend(std::iter::repeat_n(' ', depth * 4));
        }
    }

    fn string(&mut self, text: &str) {
        self.out.push('"');
        self.string_body(text);
        self.out.push('"');
    }

    fn string_body(&mut self, text: &str) {
        for ch in text.chars() {
            let escaped = match ch {
                '<' if self.flags.has(JsonFlags::HEX_TAG) => r"\u003C",
                '>' if self.flags.has(JsonFlags::HEX_TAG) => r"\u003E",
                '&' if self.flags.has(JsonFlags::HEX_AMP) => r"\u0026",
                '\'' if self.flags.has(JsonFlags::HEX_APOS) => r"\u0027",
                '"' if self.flags.has(JsonFlags::HEX_QUOT) => r"\u0022",
                '/' if !self.flags.has(JsonFlags::UNESCAPED_SLASHES) => r"\/",
                '"' => r#"\""#,
                '\\' => r"\\",
                '\n' => r"\n",
                '\r' => r"\r",
                '\t' => r"\t",
                '\u{8}' => r"\b",
                '\u{c}' => r"\f",
                ch if ch < ' '
                    || (matches!(ch, '\u{2028}' | '\u{2029}')
                        && !self.flags.has(JsonFlags::UNESCAPED_LINE_TERMINATORS))
                    || (!ch.is_ascii() && !self.flags.has(JsonFlags::UNESCAPED_UNICODE)) =>
                {
                    for unit in ch.encode_utf16(&mut [0; 2]) {
                        let _ = write!(self.out, "\\u{unit:04x}");
                    }
                    continue;
                }
                ch => {
                    self.out.push(ch);
                    continue;
                }
            };
            self.out.push_str(escaped);
        }
    }
}

fn json_error(message: &str) -> Error {
    Error::new(crate::ErrorKind::JsonException, message)
}

fn identity(value: &(impl AsPhpValue + ?Sized)) -> (*const (), &'static str) {
    value.array_identity().map_or_else(
        || (std::ptr::from_ref(value).cast(), std::any::type_name_of_val(value)),
        |identity| (identity, ""),
    )
}
