use super::tables;
use crate::{
    Error, Result,
    php::{AsPhpValue, PhpKind, strval},
};

/// PHP's `ENT_NOQUOTES` flag. Preserves both kinds of quotes.
///
/// ```
/// use laravel_rust_format_core::php::{ENT_NOQUOTES, htmlspecialchars_with};
/// assert_eq!(htmlspecialchars_with("'&", ENT_NOQUOTES, true), "'&amp;");
/// ```
pub const ENT_NOQUOTES: i64 = 0;

/// PHP's `ENT_COMPAT` flag. Escapes double quotes.
///
/// ```
/// use laravel_rust_format_core::php::{ENT_COMPAT, htmlspecialchars_with};
/// assert_eq!(htmlspecialchars_with("'\"", ENT_COMPAT, true), "'&quot;");
/// ```
pub const ENT_COMPAT: i64 = 2;

/// PHP's `ENT_QUOTES` flag. Escapes single and double quotes.
///
/// ```
/// use laravel_rust_format_core::php::{ENT_QUOTES, htmlspecialchars_with};
/// assert_eq!(htmlspecialchars_with("'\"", ENT_QUOTES, true), "&#039;&quot;");
/// ```
pub const ENT_QUOTES: i64 = 3;

/// PHP's `ENT_SUBSTITUTE` flag. Rust strings already guarantee valid UTF-8.
///
/// ```
/// use laravel_rust_format_core::php::{ENT_SUBSTITUTE, htmlspecialchars_with};
/// assert_eq!(htmlspecialchars_with("é", ENT_SUBSTITUTE, true), "é");
/// ```
pub const ENT_SUBSTITUTE: i64 = 8;

/// PHP's `ENT_HTML401` document flag.
///
/// ```
/// use laravel_rust_format_core::php::{ENT_HTML401, ENT_QUOTES, htmlspecialchars_with};
/// assert_eq!(htmlspecialchars_with("'", ENT_HTML401 | ENT_QUOTES, true), "&#039;");
/// ```
pub const ENT_HTML401: i64 = 0;

/// PHP's `ENT_HTML5` document flag, including HTML5 named entities.
///
/// ```
/// use laravel_rust_format_core::php::{ENT_HTML5, ENT_QUOTES, htmlspecialchars_with};
/// assert_eq!(htmlspecialchars_with("'", ENT_HTML5 | ENT_QUOTES, true), "&apos;");
/// ```
pub const ENT_HTML5: i64 = 48;

const ENT_DISALLOWED: i64 = 128;
const DEFAULT_FLAGS: i64 = ENT_QUOTES | ENT_SUBSTITUTE | ENT_HTML401;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Document {
    Html401,
    Xml1,
    Xhtml,
    Html5,
}

impl Document {
    fn from_flags(flags: i64) -> Self {
        match flags & 48 {
            16 => Self::Xml1,
            32 => Self::Xhtml,
            48 => Self::Html5,
            _ => Self::Html401,
        }
    }

    fn encoding(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Self::Html401 => tables::HTML401_ENCODE,
            Self::Xml1 => tables::XML1_ENCODE,
            Self::Xhtml => tables::XHTML_ENCODE,
            Self::Html5 => tables::HTML5_ENCODE,
        }
    }

    fn decoding(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Self::Html401 => tables::HTML401_DECODE,
            Self::Xml1 => tables::XML1_DECODE,
            Self::Xhtml => tables::XHTML_DECODE,
            Self::Html5 => tables::HTML5_DECODE,
        }
    }

    fn permits_numeric_reference(self, code: u32) -> bool {
        match self {
            Self::Html401 => true,
            Self::Xml1 | Self::Xhtml => char::from_u32(code).is_some_and(|character| self.permits(character)),
            Self::Html5 => {
                matches!(code, 9 | 10 | 12 | 32..=126 | 160..)
                    && !(0xfdd0..=0xfdef).contains(&code)
                    && code & 0xffff < 0xfffe
            }
        }
    }

    fn permits(self, character: char) -> bool {
        let code = u32::from(character);
        match self {
            Self::Html401 => matches!(code, 9 | 10 | 13 | 32..=126 | 160..),
            Self::Xml1 | Self::Xhtml => matches!(code, 9 | 10 | 13 | 32..=0xfffd | 0x10000..),
            Self::Html5 => {
                matches!(code, 9 | 10 | 12 | 13 | 32..=126 | 160..)
                    && !(0xfdd0..=0xfdef).contains(&code)
                    && code & 0xffff < 0xfffe
            }
        }
    }
}

fn lookup(table: &[(&'static str, &'static str)], key: &str) -> Option<&'static str> {
    table
        .binary_search_by_key(&key, |&(name, _)| name)
        .ok()
        .map(|index| table[index].1)
}

fn allowed_quote(character: char, flags: i64) -> bool {
    match character {
        '\'' => flags & 1 != 0,
        '"' => flags & ENT_COMPAT != 0,
        _ => true,
    }
}

fn special(character: char, document: Document) -> Option<&'static str> {
    match character {
        '&' => Some("&amp;"),
        '<' => Some("&lt;"),
        '>' => Some("&gt;"),
        '"' => Some("&quot;"),
        '\'' if document != Document::Html401 => Some("&apos;"),
        '\'' => Some("&#039;"),
        _ => None,
    }
}

#[derive(Clone, Copy)]
enum Entity<'a> {
    Named(&'a str),
    Numeric(u32),
}

fn parse_entity(after_amp: &str) -> Option<(usize, Entity<'_>)> {
    let (radix, digits) = match after_amp.strip_prefix('#') {
        Some(number) => match number.strip_prefix(['x', 'X']) {
            Some(hex) => (16, hex),
            None => (10, number),
        },
        None => {
            let end = after_amp.bytes().take_while(u8::is_ascii_alphanumeric).count();
            return (end != 0 && after_amp.as_bytes().get(end) == Some(&b';'))
                .then(|| (end + 1, Entity::Named(&after_amp[..end])));
        }
    };
    let mut bytes = digits.bytes().peekable();
    let mut code = 0;
    let mut count = 0;
    while let Some(digit) = bytes.peek().and_then(|byte| char::from(*byte).to_digit(radix)) {
        code = code * radix + digit;
        if code > 0x10ffff {
            return None;
        }
        count += 1;
        bytes.next();
    }
    (count != 0 && bytes.next() == Some(b';'))
        .then_some((after_amp.len() - digits.len() + count + 1, Entity::Numeric(code)))
}

fn encode(value: &str, flags: i64, double_encode: bool, all: bool) -> String {
    let document = Document::from_flags(flags);
    let mut output = String::with_capacity(value.len());
    let mut text = value;
    while let Some(character) = text.chars().next() {
        let single = &text[..character.len_utf8()];
        let rest = &text[single.len()..];
        if character.is_ascii_alphanumeric() && document != Document::Html5 {
            output.push(character);
            text = rest;
            continue;
        }
        if character == '&'
            && !double_encode
            && let Some((length, entity)) = parse_entity(rest)
            && match entity {
                Entity::Named(name) => lookup(document.decoding(), name).is_some(),
                Entity::Numeric(code) => flags & ENT_DISALLOWED == 0 || document.permits_numeric_reference(code),
            }
        {
            output.push_str(&text[..length + 1]);
            text = &rest[length..];
            continue;
        }
        if all
            && document == Document::Html5
            && let Some(next) = rest.chars().next()
            && let Some(entity) = lookup(document.encoding(), &text[..single.len() + next.len_utf8()])
        {
            output.push_str(entity);
            text = &rest[next.len_utf8()..];
            continue;
        }
        let entity = if !allowed_quote(character, flags) {
            None
        } else if all {
            lookup(document.encoding(), single)
        } else {
            special(character, document)
        };
        if let Some(entity) = entity {
            output.push_str(entity);
        } else if flags & ENT_DISALLOWED != 0 && !document.permits(character) {
            output.push('\u{fffd}');
        } else {
            output.push(character);
        }
        text = rest;
    }
    output
}

fn decode(value: &str, flags: i64, all: bool) -> String {
    let document = Document::from_flags(flags);
    let mut output = String::with_capacity(value.len());
    let mut text = value;
    while let Some(start) = text.find('&') {
        output.push_str(&text[..start]);
        let rest = &text[start + 1..];
        if let Some((length, entity)) = parse_entity(rest) {
            let decoded = match entity {
                Entity::Numeric(code) => char::from_u32(code)
                    .filter(|&character| {
                        (if all {
                            document.permits(character) && !(document == Document::Html5 && character == '\r')
                        } else {
                            special(character, document).is_some()
                        }) && allowed_quote(character, flags)
                    })
                    .map(|character| {
                        output.push(character);
                    }),
                Entity::Named(name) => {
                    let replacement = if all {
                        lookup(document.decoding(), name)
                    } else {
                        match name {
                            "amp" => Some("&"),
                            "lt" => Some("<"),
                            "gt" => Some(">"),
                            "quot" => Some("\""),
                            "apos" if document != Document::Html401 => Some("'"),
                            _ => None,
                        }
                    };
                    replacement
                        .filter(|replacement| replacement.chars().all(|c| allowed_quote(c, flags)))
                        .map(|replacement| output.push_str(replacement))
                }
            };
            if decoded.is_some() {
                text = &rest[length..];
                continue;
            }
        }
        output.push('&');
        text = rest;
    }
    output.push_str(text);
    output
}

/// PHP's `htmlspecialchars($string)` with UTF-8 and its default flags.
///
/// ```
/// use laravel_rust_format_core::php::htmlspecialchars;
/// assert_eq!(htmlspecialchars("<é '&amp;'>"), "&lt;é &#039;&amp;amp;&#039;&gt;");
/// ```
pub fn htmlspecialchars(value: &str) -> String {
    htmlspecialchars_with(value, DEFAULT_FLAGS, true)
}

/// PHP's `htmlspecialchars($string, $flags, 'UTF-8', $double_encode)`.
/// Disabling double encoding preserves entities known to the selected document type.
///
/// ```
/// use laravel_rust_format_core::php::{ENT_HTML5, ENT_QUOTES, htmlspecialchars_with};
/// assert_eq!(htmlspecialchars_with("&AMP; &bogus; '", ENT_HTML5 | ENT_QUOTES, false), "&AMP; &amp;bogus; &apos;");
/// ```
pub fn htmlspecialchars_with(value: &str, flags: i64, double_encode: bool) -> String {
    encode(value, flags, double_encode, false)
}

/// PHP's `htmlspecialchars_decode($string)`. Decodes the five special characters once.
///
/// ```
/// use laravel_rust_format_core::php::htmlspecialchars_decode;
/// assert_eq!(htmlspecialchars_decode("&amp;lt; &#039;"), "&lt; '");
/// ```
pub fn htmlspecialchars_decode(value: &str) -> String {
    htmlspecialchars_decode_with(value, DEFAULT_FLAGS)
}

/// PHP's `htmlspecialchars_decode($string, $flags)`.
/// PHP accepts decimal and hexadecimal numeric forms of the special characters.
///
/// ```
/// use laravel_rust_format_core::php::{ENT_NOQUOTES, htmlspecialchars_decode_with};
/// assert_eq!(htmlspecialchars_decode_with("&#x3C;&quot;", ENT_NOQUOTES), "<&quot;");
/// ```
pub fn htmlspecialchars_decode_with(value: &str, flags: i64) -> String {
    decode(value, flags, false)
}

/// PHP's `html_entity_decode($string)` in UTF-8 with HTML 4.01 entities.
///
/// ```
/// use laravel_rust_format_core::php::html_entity_decode;
/// assert_eq!(html_entity_decode("&eacute; &#x1F600; &apos;"), "é 😀 &apos;");
/// ```
pub fn html_entity_decode(value: &str) -> String {
    html_entity_decode_with(value, DEFAULT_FLAGS)
}

/// PHP's `html_entity_decode($string, $flags, 'UTF-8')`.
/// Named references are case sensitive and must end with a semicolon.
///
/// ```
/// use laravel_rust_format_core::php::{ENT_HTML5, ENT_QUOTES, html_entity_decode_with};
/// assert_eq!(html_entity_decode_with("&nvlt;&AMP;&amp", ENT_HTML5 | ENT_QUOTES), "<\u{20d2}&&amp");
/// ```
pub fn html_entity_decode_with(value: &str, flags: i64) -> String {
    decode(value, flags, true)
}

/// PHP's `htmlentities($string)` in UTF-8 with HTML 4.01 entities.
///
/// ```
/// use laravel_rust_format_core::php::htmlentities;
/// assert_eq!(htmlentities("é 猫"), "&eacute; 猫");
/// ```
pub fn htmlentities(value: &str) -> String {
    htmlentities_with(value, DEFAULT_FLAGS, true)
}

/// PHP's `htmlentities($string, $flags, 'UTF-8', $double_encode)`.
/// In HTML5 mode some named references encode a pair of characters.
///
/// ```
/// use laravel_rust_format_core::php::{ENT_HTML5, ENT_QUOTES, htmlentities_with};
/// assert_eq!(htmlentities_with("fj", ENT_HTML5 | ENT_QUOTES, true), "&fjlig;");
/// ```
pub fn htmlentities_with(value: &str, flags: i64, double_encode: bool) -> String {
    encode(value, flags, double_encode, true)
}

/// Laravel's `e($value)` for scalar template values. Null becomes an empty string.
///
/// Behavioral reference: illuminate/support v13.39.0 (MIT).
///
/// ```
/// use laravel_rust_format_core::php::e;
/// assert_eq!(e("<p>&amp;").unwrap(), "&lt;p&gt;&amp;amp;");
/// assert_eq!(e(&true).unwrap(), "1");
/// ```
pub fn e(value: &(impl AsPhpValue + ?Sized)) -> Result<String> {
    e_with(value, true)
}

/// Laravel's `e($value, $doubleEncode)` for scalar template values. Host objects
/// implementing Laravel's Htmlable behavior must be handled by the caller.
///
/// ```
/// use laravel_rust_format_core::php::e_with;
/// assert_eq!(e_with("&amp;", false).unwrap(), "&amp;");
/// ```
pub fn e_with(value: &(impl AsPhpValue + ?Sized), double_encode: bool) -> Result<String> {
    let escape = |value| htmlspecialchars_with(value, DEFAULT_FLAGS, double_encode);
    match value.kind() {
        PhpKind::String(value) => Ok(escape(value)),
        PhpKind::Array(_) => Err(Error::new(
            crate::ErrorKind::TypeError,
            "htmlspecialchars(): Argument #1 ($string) must be of type string, array given",
        )),
        _ => Ok(htmlspecialchars_with(&strval(value), DEFAULT_FLAGS, double_encode)),
    }
}
