use std::fmt::Write as _;
use std::ops::{BitOr, BitOrAssign};

use super::{AsPhpValue, PhpKeyRef, PhpKind, decimal::general};
use crate::{Error, Result};

/// Options supported by PHP's `json_encode` helper. Combine flags with `|`.
///
/// ```
/// use laravel_rust_format_core::php::{JsonFlags, json_encode};
/// assert_eq!(json_encode("👋/", JsonFlags::UNESCAPED_UNICODE | JsonFlags::UNESCAPED_SLASHES).unwrap(),
///            r#""👋/""#);
/// ```
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct JsonFlags(u16);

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
    /// PHP's `JSON_UNESCAPED_SLASHES`: leaves forward slashes literal.
    pub const UNESCAPED_SLASHES: Self = Self(64);
    /// PHP's `JSON_PRETTY_PRINT`: indents members with four spaces.
    pub const PRETTY_PRINT: Self = Self(128);
    /// PHP's `JSON_UNESCAPED_UNICODE`: leaves Unicode literal except for U+2028 and U+2029.
    pub const UNESCAPED_UNICODE: Self = Self(256);
    /// PHP's `JSON_PRESERVE_ZERO_FRACTION`: keeps the float spelling `1.0` and `-0.0`.
    pub const PRESERVE_ZERO_FRACTION: Self = Self(1024);
    /// Default HTML-safe flags for Blade's `@json` directive.
    pub const BLADE: Self = Self(Self::HEX_TAG.0 | Self::HEX_APOS.0 | Self::HEX_AMP.0 | Self::HEX_QUOT.0);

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
    let mut encoder = Encoder {
        flags,
        out: String::new(),
    };
    encoder.value(value, 0)?;
    Ok(encoder.out)
}

struct Encoder {
    flags: JsonFlags,
    out: String,
}

impl Encoder {
    fn value(&mut self, value: &(impl AsPhpValue + ?Sized), depth: usize) -> Result<()> {
        match value.kind() {
            PhpKind::Null => self.out.push_str("null"),
            PhpKind::Bool(value) => self.out.push_str(if value { "true" } else { "false" }),
            PhpKind::Int(value) => write!(self.out, "{value}").expect("write to string"),
            PhpKind::Float(value) => {
                if !value.is_finite() {
                    return Err(Error::new(
                        crate::ErrorKind::JsonException,
                        "PHP json_encode cannot encode INF or NAN",
                    ));
                }
                let text = general(value, None, 'e');
                self.out.push_str(&text);
                if self.flags.has(JsonFlags::PRESERVE_ZERO_FRACTION) && !text.contains('.') {
                    self.out.push_str(".0");
                }
            }
            PhpKind::String(value) => self.string(value),
            PhpKind::Array(len) => self.array(value, len, depth)?,
        }
        Ok(())
    }

    fn array(&mut self, value: &(impl AsPhpValue + ?Sized), len: usize, depth: usize) -> Result<()> {
        if depth == 512 {
            return Err(Error::new(
                crate::ErrorKind::JsonException,
                "PHP json_encode exceeded depth 512",
            ));
        }
        let list = value
            .entries()
            .enumerate()
            .all(|(index, (key, _))| key == PhpKeyRef::Int(index as i64));
        self.out.push(if list { '[' } else { '{' });
        for (index, (key, item)) in value.entries().enumerate() {
            if index != 0 {
                self.out.push(',');
            }
            self.indent(depth + 1);
            if !list {
                match key {
                    PhpKeyRef::Int(key) => write!(self.out, "\"{key}\"").expect("write to string"),
                    PhpKeyRef::String(key) => self.string(key),
                }
                self.out.push(':');
                if self.flags.has(JsonFlags::PRETTY_PRINT) {
                    self.out.push(' ');
                }
            }
            self.value(item, depth + 1)?;
        }
        if len != 0 {
            self.indent(depth);
        }
        self.out.push(if list { ']' } else { '}' });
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
                    || matches!(ch, '\u{2028}' | '\u{2029}')
                    || (!ch.is_ascii() && !self.flags.has(JsonFlags::UNESCAPED_UNICODE)) =>
                {
                    for unit in ch.encode_utf16(&mut [0; 2]) {
                        write!(self.out, "\\u{unit:04x}").expect("write to string");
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
        self.out.push('"');
    }
}
