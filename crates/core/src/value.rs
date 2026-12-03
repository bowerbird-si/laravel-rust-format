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
    /// [`PhpNumber::Float`]. Returns `None` for strings PHP does not consider numeric.
    pub fn from_numeric_str(input: &str) -> Option<Self> {
        let trimmed = input.trim_matches(|c| matches!(c, ' ' | '\t' | '\n' | '\r' | '\x0b' | '\x0c'));
        if trimmed.is_empty() {
            return None;
        }
        let bytes = trimmed.as_bytes();
        let mut index = 0;
        if matches!(bytes[0], b'+' | b'-') {
            index += 1;
        }
        let integer_start = index;
        while index < bytes.len() && bytes[index].is_ascii_digit() {
            index += 1;
        }
        let integer_digits = index - integer_start;
        let mut fraction_digits = 0;
        let mut is_float = false;
        if index < bytes.len() && bytes[index] == b'.' {
            is_float = true;
            index += 1;
            let fraction_start = index;
            while index < bytes.len() && bytes[index].is_ascii_digit() {
                index += 1;
            }
            fraction_digits = index - fraction_start;
        }
        if integer_digits == 0 && fraction_digits == 0 {
            return None;
        }
        if index < bytes.len() && matches!(bytes[index], b'e' | b'E') {
            let mut exponent = index + 1;
            if exponent < bytes.len() && matches!(bytes[exponent], b'+' | b'-') {
                exponent += 1;
            }
            let exponent_start = exponent;
            while exponent < bytes.len() && bytes[exponent].is_ascii_digit() {
                exponent += 1;
            }
            if exponent == exponent_start {
                return None;
            }
            is_float = true;
            index = exponent;
        }
        if index != bytes.len() {
            return None;
        }
        if !is_float && let Ok(value) = trimmed.parse::<i64>() {
            return Some(Self::Int(value));
        }
        trimmed.parse::<f64>().ok().map(Self::Float)
    }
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
