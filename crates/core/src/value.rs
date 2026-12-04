use std::fmt;

/// A PHP number: an `int` or a `float`.
///
/// PHP formats integers and floats differently, so functions that take a number accept
/// `impl Into<PhpNumber>`, and the distinction survives. For example, PHP's
/// `number_format(9007199254740993)` keeps every digit, while the same value as a float cannot.
///
/// ```
/// use laravel_rust_format_core::PhpNumber;
///
/// assert_eq!(PhpNumber::from(42), PhpNumber::Int(42));
/// assert_eq!(PhpNumber::from(4.25), PhpNumber::Float(4.25));
///
/// // Numeric strings follow PHP's rules: integer-looking strings stay integers.
/// assert_eq!(PhpNumber::from_numeric_str("9007199254740993"), Some(PhpNumber::Int(9007199254740993)));
/// assert_eq!(PhpNumber::from_numeric_str(" 1.5e3 "), Some(PhpNumber::Float(1500.0)));
/// assert_eq!(PhpNumber::from_numeric_str("12abc"), None);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PhpNumber {
    /// A PHP `int` (64-bit).
    Int(i64),
    /// A PHP `float` (IEEE 754 double).
    Float(f64),
}

impl PhpNumber {
    /// The value as a float, as PHP converts it.
    pub fn as_f64(self) -> f64 {
        match self {
            Self::Int(i) => i as f64,
            Self::Float(f) => f,
        }
    }

    /// Whether the number is an `int`.
    pub fn is_int(self) -> bool {
        matches!(self, Self::Int(_))
    }

    /// Parses a PHP numeric string (`is_numeric()` rules): optional surrounding whitespace, an
    /// optional sign, digits with an optional fraction and exponent.
    ///
    /// An integer-looking string that fits in an `i64` becomes [`PhpNumber::Int`]; anything else
    /// numeric (a fraction, an exponent, or an integer too large for `i64`) becomes
    /// [`PhpNumber::Float`]. PHP also treats the signed minimum with trailing whitespace as a float.
    /// Returns `None` for strings PHP does not consider numeric.
    pub fn from_numeric_str(input: &str) -> Option<Self> {
        let trimmed = input.trim_matches(php_numeric_whitespace);
        let prefix = numeric_prefix(trimmed)?;
        if prefix.len() != trimmed.len() {
            return None;
        }
        if !prefix.contains(['.', 'e', 'E'])
            && let Ok(value) = prefix.parse::<i64>()
            && (value != i64::MIN || !input.ends_with(php_numeric_whitespace))
        {
            return Some(Self::Int(value));
        }
        prefix.parse::<f64>().ok().map(Self::Float)
    }
}

pub(crate) fn php_numeric_whitespace(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r' | '\x0b' | '\x0c')
}

/// The longest PHP decimal numeric prefix, excluding leading whitespace and an incomplete exponent.
pub(crate) fn numeric_prefix(input: &str) -> Option<&str> {
    let input = input.trim_start_matches(php_numeric_whitespace);
    let bytes = input.as_bytes();
    let mut index = usize::from(matches!(bytes.first(), Some(b'+' | b'-')));
    let integer_end = scan_digits(bytes, index);
    let mut has_digits = index != integer_end;
    index = integer_end;
    if bytes.get(index) == Some(&b'.') {
        let start = index + 1;
        index = scan_digits(bytes, start);
        has_digits |= index != start;
    }
    if !has_digits {
        return None;
    }
    if matches!(bytes.get(index), Some(b'e' | b'E')) {
        let start = index + 1 + usize::from(matches!(bytes.get(index + 1), Some(b'+' | b'-')));
        let end = scan_digits(bytes, start);
        if end != start {
            index = end;
        }
    }
    Some(&input[..index])
}

fn scan_digits(bytes: &[u8], start: usize) -> usize {
    start + bytes[start..].iter().take_while(|byte| byte.is_ascii_digit()).count()
}

impl fmt::Display for PhpNumber {
    /// Formats the number the way PHP's `echo` prints it is **not** what this does; use
    /// [`crate::php::echo`] for that. This is Rust's own representation, for debugging.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Int(i) => write!(f, "{i}"),
            Self::Float(x) => write!(f, "{x:?}"),
        }
    }
}

macro_rules! from_lossless_int {
    ($($t:ty),*) => {$(
        impl From<$t> for PhpNumber {
            fn from(value: $t) -> Self {
                Self::Int(i64::from(value))
            }
        }
    )*};
}
from_lossless_int!(i8, i16, i32, i64, u8, u16, u32);

macro_rules! from_wide_int {
    ($($t:ty),*) => {$(
        impl From<$t> for PhpNumber {
            /// Values above `i64::MAX` become floats, as PHP's integer overflow does.
            fn from(value: $t) -> Self {
                match i64::try_from(value) {
                    Ok(int) => Self::Int(int),
                    Err(_) => Self::Float(value as f64),
                }
            }
        }
    )*};
}
from_wide_int!(u64, usize, isize, i128, u128);

impl From<f64> for PhpNumber {
    fn from(value: f64) -> Self {
        Self::Float(value)
    }
}

impl From<f32> for PhpNumber {
    fn from(value: f32) -> Self {
        Self::Float(f64::from(value))
    }
}

pub(crate) fn radix_prefix(bytes: &[u8], radix: u32) -> (usize, Option<u64>) {
    let mut length = 0;
    let mut magnitude = Some(0_u64);
    for &byte in bytes {
        let Some(digit) = char::from(byte).to_digit(radix) else {
            break;
        };
        length += 1;
        magnitude = magnitude.and_then(|number| number.checked_mul(u64::from(radix))?.checked_add(u64::from(digit)));
    }
    (length, magnitude)
}

pub(crate) fn signed_magnitude(magnitude: Option<u64>, negative: bool) -> i64 {
    let magnitude = magnitude.unwrap_or(u64::MAX);
    if negative {
        (-(i128::from(magnitude))).max(i128::from(i64::MIN)) as i64
    } else {
        magnitude.min(i64::MAX as u64) as i64
    }
}
