//! PHP-format scanning for Laravel's `Stringable`.
//!
//! | Laravel | Rust |
//! | --- | --- |
//! | `Str::of($subject)->scan($format)` | [`scan`], [`scan_with_limits`] |
//! | `sscanf($subject, $format)` | [`scan`] with Laravel's empty collection behavior |

use crate::{
    Error, Result,
    php::{Limits, PhpValue},
    value::{numeric_prefix, radix_prefix, signed_magnitude},
};

/// Scans a string as Laravel 13's `Str::of($subject)->scan($format)`, which calls
/// PHP's `sscanf($subject, $format)`. Missing conversions are null. When PHP returns
/// null before any conversion, Laravel's collection is empty.
///
/// Formats are byte-oriented and support widths, suppression, numbered fields, and
/// scansets. A conversion producing invalid UTF-8 returns an error.
///
/// ```
/// use laravel_rust_format_core::{php::PhpValue, str::scan};
/// assert_eq!(scan("2025-03", "%d-%d-%d").unwrap(),
///     [PhpValue::Int(2025), PhpValue::Int(3), PhpValue::Null]);
/// ```
pub fn scan(subject: &str, format: &str) -> Result<Vec<PhpValue>> {
    scan_with_limits(subject, format, Limits::default())
}

/// Laravel's `Stringable::scan` with byte and item ceilings for the format and results.
///
/// ```
/// use laravel_rust_format_core::{php::Limits, str::scan_with_limits};
/// assert!(scan_with_limits("42 one", "%d %s", Limits::new(100, 1)).is_err());
/// ```
pub fn scan_with_limits(subject: &str, format: &str, limits: Limits) -> Result<Vec<PhpValue>> {
    let subject = c_string(subject).as_bytes();
    let format = c_string(format).as_bytes();
    limits.check_output(format.len())?;
    let (tokens, mut output) = parse_format(format, limits)?;
    let mut consumed = 0;
    let mut converted = false;
    let mut bytes = 0;
    for token in tokens {
        let conversion = match token {
            Token::Space => {
                consumed += whitespace(&subject[consumed..]);
                continue;
            }
            Token::Literal(literal) => {
                if subject.get(consumed) == Some(&literal) {
                    consumed += 1;
                    continue;
                }
                if consumed == subject.len() && !converted {
                    output.clear();
                }
                break;
            }
            Token::Field(Field { kind: b'n', slot, .. }) => {
                if let Some(slot) = slot {
                    output[slot] = PhpValue::Int(consumed as i64);
                }
                converted = true;
                continue;
            }
            Token::Field(field) => field,
        };
        if !matches!(conversion.kind, b'c' | b'[') {
            consumed += whitespace(&subject[consumed..]);
        }
        let rest = &subject[consumed..];
        if rest.is_empty() {
            if !converted {
                output.clear();
            }
            break;
        }
        let input = &rest[..rest.len().min(conversion.width)];
        let Some((length, value)) = read_field(input, &conversion, limits, &mut bytes)? else {
            break;
        };
        consumed += length;
        converted = true;
        if let Some(slot) = conversion.slot {
            output[slot] = value;
        }
    }
    Ok(output)
}

fn c_string(value: &str) -> &str {
    value.split_once('\0').map_or(value, |(prefix, _)| prefix)
}

fn is_space(byte: u8) -> bool {
    byte.is_ascii_whitespace() || byte == b'\x0b'
}

fn whitespace(bytes: &[u8]) -> usize {
    bytes.iter().take_while(|&&byte| is_space(byte)).count()
}

enum Token<'a> {
    Literal(u8),
    Space,
    Field(Field<'a>),
}

struct Field<'a> {
    kind: u8,
    slot: Option<usize>,
    width: usize,
    scanset: &'a [u8],
}

fn parse_format(mut format: &[u8], limits: Limits) -> Result<(Vec<Token<'_>>, Vec<PhpValue>)> {
    let mut tokens = Vec::new();
    let mut assigned = Vec::new();
    let mut numbered = None;
    while let Some((&byte, rest)) = format.split_first() {
        if tokens.len() == limits.max_output_bytes / std::mem::size_of::<Token<'_>>() {
            return Err(Error::new(
                crate::ErrorKind::LimitExceeded,
                "scan format token limit exceeded",
            ));
        }
        format = rest;
        if is_space(byte) {
            tokens.push(Token::Space);
            format = &format[whitespace(format)..];
            continue;
        }
        if byte != b'%' {
            tokens.push(Token::Literal(byte));
            continue;
        }
        if let Some(rest) = format.strip_prefix(b"%") {
            tokens.push(Token::Literal(b'%'));
            format = rest;
            continue;
        }

        let suppressed = format.starts_with(b"*");
        format = &format[usize::from(suppressed)..];
        let (mut width, rest) = decimal(format);
        format = rest;
        let mut position = None;
        if !suppressed
            && width.is_some()
            && let Some(rest) = format.strip_prefix(b"$")
        {
            // PHP positions are one-based and bounded to 255.
            position = Some(
                width
                    .filter(|&value| (1..=255).contains(&value))
                    .ok_or_else(|| Error::invalid_argument("\"%n$\" argument index out of range"))?
                    - 1,
            );
            (width, format) = decimal(rest);
        }
        if matches!(format.first(), Some(b'h' | b'l' | b'L')) {
            format = &format[1..];
        }
        let (kind, scanset) = match format.split_first() {
            Some((
                &kind @ (b'd' | b'D' | b'i' | b'u' | b'o' | b'x' | b'X' | b'e' | b'E' | b'f' | b'g' | b'c' | b's'
                | b'n'),
                rest,
            )) => {
                format = rest;
                (kind, &[][..])
            }
            Some((b'[', rest)) => {
                let first = usize::from(rest.starts_with(b"^"));
                let first = first + usize::from(rest.get(first) == Some(&b']'));
                let end = rest
                    .get(first..)
                    .and_then(|tail| tail.iter().position(|&b| b == b']'))
                    .map(|length| first + length)
                    .ok_or_else(|| Error::invalid_argument("Unmatched [ in format string"))?;
                format = &rest[end + 1..];
                (b'[', &rest[..end])
            }
            _ => {
                let suffix = format
                    .first()
                    .map_or_else(String::new, |&byte| format!("{}\"", char::from(byte)));
                return Err(Error::invalid_argument(format!(
                    "Bad scan conversion character \"{suffix}"
                )));
            }
        };
        let slot = if suppressed {
            None
        } else {
            let is_numbered = position.is_some();
            if *numbered.get_or_insert(is_numbered) != is_numbered {
                return Err(Error::invalid_argument(
                    "cannot mix \"%\" and \"%n$\" conversion specifiers",
                ));
            }
            let slot = position.unwrap_or(assigned.len());
            if slot >= limits.collection_limit::<PhpValue>() {
                return Err(Error::new(
                    crate::ErrorKind::LimitExceeded,
                    "scan result item limit exceeded",
                ));
            }
            if slot >= assigned.len() {
                assigned.resize(slot + 1, false);
            }
            if std::mem::replace(&mut assigned[slot], true) {
                return Err(Error::invalid_argument(
                    "Variable is assigned by multiple \"%n$\" conversion specifiers",
                ));
            }
            Some(slot)
        };
        let default_width = if kind == b'c' { 1 } else { usize::MAX };
        tokens.push(Token::Field(Field {
            kind,
            slot,
            width: width.filter(|&w| w != 0).unwrap_or(default_width),
            scanset,
        }));
    }
    Ok((tokens, vec![PhpValue::Null; assigned.len()]))
}

fn decimal(bytes: &[u8]) -> (Option<usize>, &[u8]) {
    let length = bytes.iter().take_while(|byte| byte.is_ascii_digit()).count();
    let value = bytes[..length].iter().fold(0_usize, |value, &byte| {
        value.saturating_mul(10).saturating_add(usize::from(byte - b'0'))
    });
    ((length != 0).then_some(value), &bytes[length..])
}

fn read_field(input: &[u8], field: &Field<'_>, limits: Limits, bytes: &mut usize) -> Result<Option<(usize, PhpValue)>> {
    match field.kind {
        b'c' | b's' | b'[' => {
            let length = if field.kind == b'[' {
                let set = scan_set(field.scanset);
                input.iter().take_while(|&&byte| set[usize::from(byte)]).count()
            } else {
                input.iter().take_while(|&&byte| !is_space(byte)).count()
            };
            if length == 0 && field.kind != b'c' {
                return Ok(None);
            }
            let value = if field.slot.is_some() {
                limits.check_growth(*bytes, length)?;
                *bytes += length;
                let text = std::str::from_utf8(&input[..length])
                    .map_err(|_| Error::unsupported("scan field is not valid UTF-8"))?;
                PhpValue::String(text.to_owned())
            } else {
                PhpValue::Null
            };
            Ok(Some((length, value)))
        }
        kind => {
            // PHP inspects no more than 63 bytes of a numeric field.
            let input = &input[..input.len().min(63)];
            if matches!(kind, b'e' | b'E' | b'f' | b'g') {
                let ascii = &input[..input.iter().take_while(|byte| byte.is_ascii()).count()];
                let parsed = std::str::from_utf8(ascii)
                    .ok()
                    .and_then(numeric_prefix)
                    .and_then(|prefix| Some((prefix.len(), PhpValue::Float(prefix.parse().ok()?))));
                return Ok(parsed);
            }
            let parsed = read_integer(input, kind);
            if let Some((_, PhpValue::String(value))) = &parsed
                && field.slot.is_some()
            {
                limits.check_growth(*bytes, value.len())?;
                *bytes += value.len();
            }
            Ok(parsed)
        }
    }
}

fn scan_set(mut format: &[u8]) -> [bool; 256] {
    let negated = format.starts_with(b"^");
    format = &format[usize::from(negated)..];
    let mut set = [negated; 256];
    while let Some((&byte, rest)) = format.split_first() {
        if let [b'-', end, tail @ ..] = rest {
            if *end != b'-' || !tail.is_empty() {
                set[usize::from(byte.min(*end))..=usize::from(byte.max(*end))].fill(!negated);
            }
            // The ending byte can start another range, as in [a-c-e].
            format = &rest[1..];
        } else {
            set[usize::from(byte)] = !negated;
            format = rest;
        }
    }
    set
}

fn read_integer(input: &[u8], kind: u8) -> Option<(usize, PhpValue)> {
    let sign = usize::from(matches!(input.first(), Some(b'-' | b'+')));
    let negative = input.first() == Some(&b'-');
    let digits = &input[sign..];
    let hexadecimal = matches!(digits, [b'0', b'x' | b'X', next, ..] if next.is_ascii_hexdigit());
    let radix = match kind {
        b'x' | b'X' => 16,
        b'i' if hexadecimal => 16,
        b'o' => 8,
        b'i' if digits.starts_with(b"0") => 8,
        _ => 10,
    };
    let prefix = if radix == 16 && hexadecimal { 2 } else { 0 };
    let (length, magnitude) = radix_prefix(&digits[prefix..], radix);
    if length == 0 {
        return None;
    }
    let value = if kind == b'u' {
        let value = match magnitude {
            Some(value) if negative => value.wrapping_neg(),
            Some(value) => value,
            None => u64::MAX,
        };
        i64::try_from(value).map_or_else(|_| PhpValue::String(value.to_string()), PhpValue::Int)
    } else {
        PhpValue::Int(signed_magnitude(magnitude, negative))
    };
    Some((sign + prefix + length, value))
}
