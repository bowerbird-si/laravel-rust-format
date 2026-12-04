use std::borrow::Cow;

use std::collections::HashMap;

use super::{AsPhpValue, PhpKind, echo};
use crate::{
    PhpNumber,
    value::{numeric_prefix, php_numeric_whitespace},
};

/// PHP's `(bool) $value` or `boolval($value)`.
///
/// The only false strings are the empty string and `"0"`. NaN is true.
///
/// ```
/// use laravel_rust_format_core::php::boolval;
/// assert!(!boolval("0"));
/// assert!(boolval("00"));
/// assert!(boolval(&f64::NAN));
/// ```
pub fn boolval(value: &(impl AsPhpValue + ?Sized)) -> bool {
    truthy(value.kind())
}

fn truthy(kind: PhpKind<'_>) -> bool {
    match kind {
        PhpKind::Null => false,
        PhpKind::Bool(value) => value,
        PhpKind::Int(value) => value != 0,
        PhpKind::Float(value) => value != 0.0,
        PhpKind::String(value) => !matches!(value, "" | "0"),
        PhpKind::Array(len) => len != 0,
    }
}

/// PHP's `(int) $value` or `intval($value)` with its default base 10.
///
/// Leading-numeric strings use their decimal prefix. Finite string overflows saturate.
/// Floats truncate toward zero and wrap modulo 2⁶⁴. Nonfinite values convert to zero.
///
/// ```
/// use laravel_rust_format_core::php::intval;
/// assert_eq!(intval(" 12abc"), 12);
/// assert_eq!(intval("1e3"), 1000);
/// assert_eq!(intval(&1e20), 7766279631452241920);
/// ```
pub fn intval(value: &(impl AsPhpValue + ?Sized)) -> i64 {
    match value.kind() {
        PhpKind::Int(value) => value,
        PhpKind::Float(value) => float_to_int(value),
        PhpKind::String(value) => match numeric_prefix(value).and_then(PhpNumber::from_numeric_str) {
            Some(PhpNumber::Int(value)) => value,
            Some(PhpNumber::Float(value)) if value.is_finite() => value as i64,
            _ => 0,
        },
        kind => i64::from(truthy(kind)),
    }
}

fn float_to_int(value: f64) -> i64 {
    const LOWER: f64 = i64::MIN as f64;
    const UPPER: f64 = -LOWER;
    if !value.is_finite() {
        0
    } else if (LOWER..UPPER).contains(&value) {
        value as i64
    } else {
        let magnitude = value.abs() % (UPPER * 2.0);
        let bits = magnitude as u64;
        if value.is_sign_negative() {
            bits.wrapping_neg() as i64
        } else {
            bits as i64
        }
    }
}

/// PHP's `(float) $value` or `floatval($value)`.
///
/// Decimal prefixes include scientific notation and preserve signed zero.
///
/// ```
/// use laravel_rust_format_core::php::floatval;
/// assert_eq!(floatval(" 12.5xyz"), 12.5);
/// assert_eq!(floatval("-0").to_bits(), (-0.0_f64).to_bits());
/// ```
pub fn floatval(value: &(impl AsPhpValue + ?Sized)) -> f64 {
    match value.kind() {
        PhpKind::Int(value) => value as f64,
        PhpKind::Float(value) => value,
        PhpKind::String(value) => numeric_prefix(value)
            .and_then(|prefix| prefix.parse().ok())
            .unwrap_or(0.0),
        kind => u8::from(truthy(kind)).into(),
    }
}

/// PHP's `(string) $value` or `strval($value)`, with default `precision=14`.
///
/// Arrays give `"Array"`. PHP also emits a warning for that conversion.
///
/// ```
/// use laravel_rust_format_core::php::{PhpArray, strval};
/// assert_eq!(strval(&true), "1");
/// assert_eq!(strval(&PhpArray::default()), "Array");
/// ```
pub fn strval(value: &(impl AsPhpValue + ?Sized)) -> String {
    echo(value)
}

/// PHP 8's loose equality operator `$left == $right`.
///
/// A boolean operand triggers PHP truth conversion. Two arrays compare recursively by
/// normalized keys, regardless of iteration order. NaN compares unequal to numeric operands.
///
/// ```
/// use laravel_rust_format_core::php::{PhpValue, loose_eq};
/// assert!(loose_eq("01", "1"));
/// assert!(loose_eq(" 1 ", &1));
/// assert!(!loose_eq("abc", &0));
/// assert!(!loose_eq(&PhpValue::Null, "0"));
/// ```
pub fn loose_eq(left: &(impl AsPhpValue + ?Sized), right: &(impl AsPhpValue + ?Sized)) -> bool {
    try_loose_eq(left, right).unwrap_or(false)
}

/// PHP's loose equality with a fallible 512-array traversal limit.
///
/// ~~~
/// use laravel_rust_format_core::php::try_loose_eq;
/// assert!(try_loose_eq("01", &1).unwrap());
/// ~~~
pub fn try_loose_eq(left: &(impl AsPhpValue + ?Sized), right: &(impl AsPhpValue + ?Sized)) -> crate::Result<bool> {
    loose_eq_at(left, right, 0)
}

fn loose_eq_at(
    left: &(impl AsPhpValue + ?Sized),
    right: &(impl AsPhpValue + ?Sized),
    depth: usize,
) -> crate::Result<bool> {
    use PhpKind::{Array, Bool, Float, Int, Null, String};

    let (a, b) = (left.kind(), right.kind());
    Ok(match (a, b) {
        (Bool(_), _) | (_, Bool(_)) => truthy(a) == truthy(b),
        (Null, String(text)) | (String(text), Null) => text.is_empty(),
        (Null, _) | (_, Null) => !truthy(a) && !truthy(b),
        (Array(a_len), Array(b_len)) => {
            if a_len != b_len {
                return Ok(false);
            }
            if left
                .array_identity()
                .is_some_and(|id| right.array_identity() == Some(id))
            {
                return Ok(true);
            }
            crate::error::check_array_depth(depth)?;
            let right: HashMap<_, _> = right.entries().collect();
            for (key, a) in left.entries() {
                let Some(b) = right.get(&key) else {
                    return Ok(false);
                };
                if !loose_eq_at(a, *b, depth + 1)? {
                    return Ok(false);
                }
            }
            true
        }
        (Array(_), _) | (_, Array(_)) => false,
        (String(a), String(b)) => equal_strings(a, b),
        (Int(a), String(text)) | (String(text), Int(a)) => equal_number_string(PhpNumber::Int(a), text),
        (Float(a), String(text)) | (String(text), Float(a)) => equal_number_string(PhpNumber::Float(a), text),
        (Int(a), Int(b)) => a == b,
        (Int(a), Float(b)) | (Float(b), Int(a)) => a as f64 == b,
        (Float(a), Float(b)) => a == b,
    })
}

fn equal_numbers(a: PhpNumber, b: PhpNumber) -> bool {
    match (a, b) {
        (PhpNumber::Int(a), PhpNumber::Int(b)) => a == b,
        _ => a.as_f64() == b.as_f64(),
    }
}

fn equal_number_string(number: PhpNumber, text: &str) -> bool {
    if number.as_f64().is_nan() {
        return false;
    }
    PhpNumber::from_numeric_str(text).map_or_else(|| echo(number) == text, |other| equal_numbers(number, other))
}

fn equal_strings(a: &str, b: &str) -> bool {
    if a == b {
        return true;
    }
    match (PhpNumber::from_numeric_str(a), PhpNumber::from_numeric_str(b)) {
        (Some(PhpNumber::Float(x)), Some(PhpNumber::Float(y))) if x == y => {
            x.is_finite() && !(overflowed_integer(a) && overflowed_integer(b))
        }
        (Some(PhpNumber::Int(_)), Some(PhpNumber::Float(_))) if overflowed_integer(b) => false,
        (Some(PhpNumber::Float(_)), Some(PhpNumber::Int(_))) if overflowed_integer(a) => false,
        (Some(x), Some(y)) => equal_numbers(x, y),
        _ => false,
    }
}

// This is only used for strings already parsed as floats. PHP compares two overflowed integer
// strings as text when their float representations would compare equal.
fn overflowed_integer(text: &str) -> bool {
    !text.trim_matches(php_numeric_whitespace).contains(['.', 'e', 'E'])
}

pub(crate) fn strval_cow(item: &(impl AsPhpValue + ?Sized)) -> Cow<'_, str> {
    match item.kind() {
        PhpKind::String(text) => Cow::Borrowed(text),
        _ => Cow::Owned(strval(item)),
    }
}
