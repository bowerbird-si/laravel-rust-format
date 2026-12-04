//! PHP core formatting at PHP 8.4 and 8.5 defaults.
//!
//! | Rust | PHP |
//! | --- | --- |
//! | [`number_format`], [`number_format_with`] | `number_format($num, $decimals, $decimal_separator, $thousands_separator)` |
//! | [`strtotime`], [`date_create`] | `strtotime($text, $baseTimestamp)`, `date_create($text, $tz)` |
//! | [`round`], [`round_with`] | `round($num, $precision)` with the specified mode (default: `RoundingMode::HalfAwayFromZero`) |
//! | [`printf`], [`vprintf`], [`fprintf`] | `printf()`, `vprintf()`, `fprintf()` |
//! | [`json_encode`], [`json_encode_with`], [`json_encode_bytes`] | `json_encode()` |
//! | [`preg_split`](fn@preg_split), [`preg_split_with`] | `preg_split($pattern, $subject, $limit, $flags)` |
//! | [`echo`] | `echo $num`, interpolation, and `(string) $num` with `precision=14` |
//! | [`ucfirst`], [`lcfirst`] | `ucfirst($string)`, `lcfirst($string)` |
//! | [`ucwords`], [`ucwords_with`] | `ucwords($string, $separators)` |
//! | [`strtolower`], [`strtoupper`] | `strtolower($string)`, `strtoupper($string)` |
//!
//! PHP's case functions work on ASCII bytes. Their Rust equivalents preserve the UTF-8 bytes
//! of non-ASCII characters.
//!
//! # Why not `format!`?
//!
//! Rust's fixed-precision formatting rounds the stored binary float, with ties to even.
//! PHP's `number_format()` first rounds in decimal with ties away from zero. The measured
//! results differ at common decimal midpoints:
//!
//! ```
//! use laravel_rust_format_core::php::{echo, number_format};
//!
//! assert_eq!(format!("{:.2}", 1.005), "1.00");
//! assert_eq!(number_format(1.005, 2).unwrap(), "1.01");
//! assert_eq!(format!("{:.2}", 0.285), "0.28");
//! assert_eq!(number_format(0.285, 2).unwrap(), "0.29");
//! assert_eq!(format!("{:.0}", 2.5), "2");
//! assert_eq!(number_format(2.5, 0).unwrap(), "3");
//! assert_eq!(format!("{}", 0.1 + 0.2), "0.30000000000000004");
//! assert_eq!(echo(0.1 + 0.2), "0.3");
//! ```

mod coerce;
mod dates;
mod decimal;
mod json;
mod preg_split;
mod sprintf;
mod value;

pub(crate) use coerce::strval_cow;
pub use coerce::{boolval, floatval, intval, loose_eq, strval, try_loose_eq};
pub use dates::{date_create, strtotime};
pub use json::{JsonFlags, json_encode, json_encode_bytes, json_encode_with};
pub use preg_split::{
    PREG_SPLIT_DELIM_CAPTURE, PREG_SPLIT_NO_EMPTY, PREG_SPLIT_OFFSET_CAPTURE, preg_split, preg_split_with,
    preg_split_with_limits,
};
pub use sprintf::{fprintf, printf, sprintf, sprintf_bytes, sprintf_bytes_with_limits, sprintf_with_limits, vprintf};
pub use value::{
    AsPhpValue, PhpArray, PhpKey, PhpKeyRef, PhpKind, PhpValue, array_filter, array_values, try_owned_value,
};
mod strings;
pub(crate) use strings::base64_decode_bytes;
pub use strings::*;

pub use crate::error::Limits;
use crate::{Error, PhpNumber, Result};

/// PHP's `number_format($num, $decimals)` with a decimal point and comma grouping.
///
/// Integers retain all their digits, including those outside the exact range of a float.
/// Negative precision rounds to tens, hundreds, and larger powers of ten. For those
/// precisions, integral floats in the signed 64-bit range also use integer rounding.
///
/// ```
/// use laravel_rust_format_core::php::number_format;
///
/// assert_eq!(number_format(9_007_199_254_740_993_i64, 0).unwrap(), "9,007,199,254,740,993");
/// assert_eq!(number_format(1234.5, -2).unwrap(), "1,200");
/// assert_eq!(number_format(-0.4, 0).unwrap(), "0");
/// ```
pub fn number_format(num: impl Into<PhpNumber>, decimals: i32) -> Result<String> {
    number_format_with(num, decimals, ".", ",")
}

/// PHP's `number_format($num, $decimals, $decimal_separator, $thousands_separator)`.
///
/// Separators are inserted literally, and either can be empty. PHP formats both infinities as
/// `"inf"` and NaN as `"nan"`.
///
/// ```
/// use laravel_rust_format_core::php::number_format_with;
///
/// assert_eq!(number_format_with(1234.5, 2, ",", "\u{202f}").unwrap(), "1\u{202f}234,50");
/// assert_eq!(number_format_with(1234.5, 2, "", "").unwrap(), "123450");
/// assert_eq!(number_format_with(f64::NEG_INFINITY, 2, ",", "").unwrap(), "inf");
/// ```
pub fn number_format_with(
    num: impl Into<PhpNumber>,
    decimals: i32,
    dec_point: &str,
    thousands_sep: &str,
) -> Result<String> {
    number_format_with_limits(num, decimals, dec_point, thousands_sep, Limits::UNLIMITED)
}

/// PHP's number_format with literal separators and an output byte ceiling.
///
/// ~~~
/// use laravel_rust_format_core::php::{Limits, number_format_with_limits};
/// assert!(number_format_with_limits(1234, 2, ".", ",", Limits::new(7, 0)).is_err());
/// ~~~
pub fn number_format_with_limits(
    num: impl Into<PhpNumber>,
    decimals: i32,
    dec_point: &str,
    thousands_sep: &str,
    limits: Limits,
) -> Result<String> {
    let places = decimals.max(0) as usize;
    let number = match num.into() {
        // For negative precision PHP also uses exact integer rounding for integral floats
        // inside the signed integer range. The upper endpoint would overflow a PHP int.
        PhpNumber::Float(value)
            if decimals < 0 && (i64::MIN as f64..-(i64::MIN as f64)).contains(&value) && value.trunc() == value =>
        {
            PhpNumber::Int(value as i64)
        }
        number => number,
    };
    let (negative, digits) = match number {
        PhpNumber::Int(value) => {
            let magnitude = rounded_magnitude(value.unsigned_abs(), decimals);
            (value < 0 && magnitude != 0, magnitude.to_string())
        }
        PhpNumber::Float(value) => {
            if value.is_nan() {
                limits.check_output(3)?;
                return Ok("nan".into());
            }
            if value.is_infinite() {
                limits.check_output(3)?;
                return Ok("inf".into());
            }
            limits.check_output(places)?;
            let magnitude = round(value.abs(), decimals);
            // PHP's fixed-point conversion computes at most 318 fractional digits.
            let fixed_places = places.min(318);
            (value < 0.0 && magnitude != 0.0, format!("{magnitude:.fixed_places$}"))
        }
    };

    let (whole, fraction) = digits.split_once('.').unwrap_or((&digits, ""));
    let groups = (whole.len() - 1) / 3;
    let too_large = || Error::invalid_argument("number_format(): output too large");
    let capacity = groups
        .checked_mul(thousands_sep.len())
        .and_then(|bytes| bytes.checked_add(whole.len() + usize::from(negative)))
        .and_then(|bytes| bytes.checked_add(if places != 0 { dec_point.len() } else { 0 }))
        .and_then(|bytes| bytes.checked_add(places))
        .ok_or_else(too_large)?;
    limits.check_output(capacity)?;
    let mut formatted = String::new();
    formatted.try_reserve_exact(capacity).map_err(|_| too_large())?;

    if negative {
        formatted.push('-');
    }
    let first_group_end = whole.len() - groups * 3;
    formatted.push_str(&whole[..first_group_end]);
    for start in (first_group_end..whole.len()).step_by(3) {
        formatted.push_str(thousands_sep);
        formatted.push_str(&whole[start..start + 3]);
    }
    if places != 0 {
        formatted.push_str(dec_point);
        formatted.push_str(fraction);
        formatted.extend(std::iter::repeat_n('0', places - fraction.len()));
    }

    Ok(formatted)
}

fn rounded_magnitude(value: u64, decimals: i32) -> u128 {
    let value = u128::from(value);
    match decimals {
        0.. => value,
        -19..=-1 => {
            let scale = 10_u128.pow(decimals.unsigned_abs());
            ((value + scale / 2) / scale) * scale
        }
        _ => 0,
    }
}

/// PHP's `round($num, $precision)` with its default half-away-from-zero mode.
///
/// PHP always returns a float, even for an integer argument. At ordinary precisions, a
/// negative value rounded to zero keeps its sign. At precision ±23 and beyond, rounding
/// a nonzero value to zero produces positive zero. PHP 8.4 tests midpoints at the requested
/// scale, so the float immediately below a decimal tie can round down.
///
/// ```
/// use laravel_rust_format_core::php::round;
///
/// assert_eq!(round(1.005, 2), 1.01);
/// assert_eq!(round(1.005_f64.next_down(), 2), 1.0);
/// assert_eq!(round(-1.5, 0), -2.0);
/// assert_eq!(round(-0.4, 0).to_bits(), (-0.0_f64).to_bits());
/// assert_eq!(round(1234.5678, -3), 1000.0);
/// ```
pub fn round(num: impl Into<PhpNumber>, precision: i32) -> f64 {
    round_with(num, precision, RoundingMode::HalfAwayFromZero)
}

/// PHP 8.4's `RoundingMode` enum. The four `Half*` modes differ only at midpoints.
///
/// ```
/// use laravel_rust_format_core::php::{RoundingMode, round_with};
/// assert_eq!(round_with(2.5, 0, RoundingMode::HalfEven), 2.0);
/// assert_eq!(round_with(-2.1, 0, RoundingMode::NegativeInfinity), -3.0);
/// ```
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum RoundingMode {
    /// PHP's default. At a tie, increase the magnitude.
    #[default]
    HalfAwayFromZero,
    /// At a tie, decrease the magnitude.
    HalfTowardsZero,
    /// At a tie, use the even multiple of the requested unit.
    HalfEven,
    /// At a tie, use the odd multiple of the requested unit.
    HalfOdd,
    /// Discard the fractional part at the requested precision.
    TowardsZero,
    /// Increase the magnitude whenever the value lies between two multiples.
    AwayFromZero,
    /// Round down toward negative infinity.
    NegativeInfinity,
    /// Round up toward positive infinity.
    PositiveInfinity,
}

/// PHP's legacy integer mode for [`RoundingMode::HalfAwayFromZero`].
/// ```
/// use laravel_rust_format_core::php::{PHP_ROUND_HALF_UP, RoundingMode};
/// assert_eq!(RoundingMode::try_from(PHP_ROUND_HALF_UP).unwrap(), RoundingMode::HalfAwayFromZero);
/// ```
pub const PHP_ROUND_HALF_UP: i64 = 1;
/// PHP's legacy integer mode for [`RoundingMode::HalfTowardsZero`].
/// ```
/// use laravel_rust_format_core::php::{PHP_ROUND_HALF_DOWN, RoundingMode};
/// assert_eq!(RoundingMode::try_from(PHP_ROUND_HALF_DOWN).unwrap(), RoundingMode::HalfTowardsZero);
/// ```
pub const PHP_ROUND_HALF_DOWN: i64 = 2;
/// PHP's legacy integer mode for [`RoundingMode::HalfEven`].
/// ```
/// use laravel_rust_format_core::php::{PHP_ROUND_HALF_EVEN, RoundingMode};
/// assert_eq!(RoundingMode::try_from(PHP_ROUND_HALF_EVEN).unwrap(), RoundingMode::HalfEven);
/// ```
pub const PHP_ROUND_HALF_EVEN: i64 = 3;
/// PHP's legacy integer mode for [`RoundingMode::HalfOdd`].
/// ```
/// use laravel_rust_format_core::php::{PHP_ROUND_HALF_ODD, RoundingMode};
/// assert_eq!(RoundingMode::try_from(PHP_ROUND_HALF_ODD).unwrap(), RoundingMode::HalfOdd);
/// ```
pub const PHP_ROUND_HALF_ODD: i64 = 4;

impl TryFrom<i64> for RoundingMode {
    type Error = Error;

    fn try_from(mode: i64) -> Result<Self> {
        match mode {
            PHP_ROUND_HALF_UP => Ok(Self::HalfAwayFromZero),
            PHP_ROUND_HALF_DOWN => Ok(Self::HalfTowardsZero),
            PHP_ROUND_HALF_EVEN => Ok(Self::HalfEven),
            PHP_ROUND_HALF_ODD => Ok(Self::HalfOdd),
            5 => Ok(Self::PositiveInfinity),
            6 => Ok(Self::NegativeInfinity),
            7 => Ok(Self::TowardsZero),
            8 => Ok(Self::AwayFromZero),
            _ => Err(Error::invalid_argument(
                "round(): Argument #3 ($mode) must be a valid rounding mode (RoundingMode::*)",
            )),
        }
    }
}

/// PHP's `round($num, $precision, $mode)` with an explicit rounding mode.
///
/// Accepts the same precision and special float values as [`round`]. Use
/// `RoundingMode::try_from(integer)` to validate PHP integer modes.
///
/// ```
/// use laravel_rust_format_core::php::{RoundingMode, round_with};
/// assert_eq!(round_with(1250, -2, RoundingMode::HalfOdd), 1300.0);
/// assert_eq!(round_with(1.005, 2, RoundingMode::TowardsZero), 1.0);
/// ```
pub fn round_with(num: impl Into<PhpNumber>, precision: i32, mode: RoundingMode) -> f64 {
    let number = num.into();
    let value = number.as_f64();
    if number.is_int() && precision >= 0 {
        return value;
    }
    if !value.is_finite() || value == 0.0 || precision > 308 {
        return value;
    }
    if precision == 0 && value.trunc() == value {
        return value;
    }
    if precision < -308 {
        return 0.0;
    }

    let scale = 10.0_f64.powf(f64::from(precision.abs()));
    let magnitude = value.abs();
    let scaled = if precision >= 0 {
        magnitude * scale
    } else {
        magnitude / scale
    };
    let unscale = |units| {
        if precision >= 0 { units / scale } else { units * scale }
    };
    if scaled >= 1e16 {
        return value;
    }

    // Undo a lost unit when scaling a value already on a decimal boundary. Compare the
    // midpoint in the original range so scaling noise cannot move a neighbor onto the tie.
    let mut units = scaled.floor();
    if unscale(units + 1.0) == magnitude {
        units += 1.0;
    }
    let increase = match mode {
        RoundingMode::TowardsZero => false,
        RoundingMode::AwayFromZero => magnitude > unscale(units),
        RoundingMode::NegativeInfinity => value < 0.0 && magnitude > unscale(units),
        RoundingMode::PositiveInfinity => value > 0.0 && magnitude > unscale(units),
        _ => {
            let midpoint = unscale(units + 0.5);
            magnitude > midpoint
                || (magnitude == midpoint
                    && match mode {
                        RoundingMode::HalfAwayFromZero => true,
                        RoundingMode::HalfEven => units % 2.0 != 0.0,
                        RoundingMode::HalfOdd => units % 2.0 == 0.0,
                        _ => false,
                    })
        }
    };
    if increase {
        units += 1.0;
    }

    let rounded = if precision.abs() <= 22 {
        unscale(units).copysign(value)
    } else if units == 0.0 {
        0.0
    } else {
        // At these exponents, restoring through the binary scale can add another rounding
        // error. The decimal coefficient and exponent yield the float in one conversion.
        format!("{units:.0}e{}", -precision)
            .parse::<f64>()
            .map_or(value, |rounded| rounded.copysign(value))
    };

    if rounded.is_finite() { rounded } else { value }
}

/// PHP's `echo $value` with the default `precision=14`.
///
/// Floats use up to 14 significant digits. Scientific notation uses an uppercase `E`, an
/// explicit exponent sign, and at least one fractional digit. Integers print exactly.
/// Null and false print as an empty string, true as `"1"`, and arrays as `"Array"`
/// (PHP additionally emits a warning). Pass custom host values by reference.
///
/// ```
/// use laravel_rust_format_core::php::echo;
///
/// assert_eq!(echo(0.1 + 0.2), "0.3");
/// assert_eq!(echo(4.0), "4");
/// assert_eq!(echo(-0.0), "-0");
/// assert_eq!(echo(1e14), "1.0E+14");
/// assert_eq!(echo(1e-5), "1.0E-5");
/// assert_eq!(echo(f64::NEG_INFINITY), "-INF");
/// ```
pub fn echo(value: impl AsPhpValue) -> String {
    match value.kind() {
        PhpKind::Null | PhpKind::Bool(false) => String::new(),
        PhpKind::Bool(true) => "1".into(),
        PhpKind::Int(value) => value.to_string(),
        PhpKind::Float(value) => echo_float(value),
        PhpKind::String(value) => value.into(),
        PhpKind::Array(_) => "Array".into(),
    }
}

fn echo_float(value: f64) -> String {
    if value.is_nan() {
        return "NAN".into();
    }
    if value.is_infinite() {
        return if value.is_sign_negative() { "-INF" } else { "INF" }.into();
    }

    decimal::general(value, Some(14), 'E')
}

/// PHP's `ucfirst($string)` uppercases an ASCII letter at the start of the string.
///
/// ```
/// use laravel_rust_format_core::php::ucfirst;
///
/// assert_eq!(ucfirst("café"), "Café");
/// assert_eq!(ucfirst("élan"), "élan");
/// ```
pub fn ucfirst(input: &str) -> String {
    let mut result = input.to_owned();
    if let Some(first) = result.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    result
}

/// PHP's `lcfirst($string)` lowercases an ASCII letter at the start of the string.
///
/// ```
/// use laravel_rust_format_core::php::lcfirst;
///
/// assert_eq!(lcfirst("HELLO"), "hELLO");
/// assert_eq!(lcfirst("Élan"), "Élan");
/// ```
pub fn lcfirst(input: &str) -> String {
    let mut result = input.to_owned();
    if let Some(first) = result.get_mut(..1) {
        first.make_ascii_lowercase();
    }
    result
}

/// PHP's `ucwords($string)` uppercases ASCII word initials after a space, tab, carriage return,
/// newline, form feed, or vertical tab.
///
/// ```
/// use laravel_rust_format_core::php::ucwords;
///
/// assert_eq!(ucwords("one-two\tthree\u{000b}four"), "One-two\tThree\u{000b}Four");
/// assert_eq!(ucwords("élan café"), "élan Café");
/// ```
pub fn ucwords(input: &str) -> String {
    ucwords_with(input, " \t\r\n\x0c\x0b")
}

/// PHP's `ucwords($string, $separators)` recognizes individual delimiter bytes and inclusive
/// byte ranges such as `"0..9"`. An empty delimiter string still permits capitalization of
/// the initial ASCII letter.
///
/// ```
/// use laravel_rust_format_core::php::ucwords_with;
///
/// assert_eq!(ucwords_with("one-two three", "-"), "One-Two three");
/// assert_eq!(ucwords_with("one two", ""), "One two");
/// ```
pub fn ucwords_with(input: &str, separators: &str) -> String {
    let mut result = ucfirst(input).into_bytes();
    let mut delimiter = [false; 256];
    let mut list = separators.as_bytes();
    while let Some((&byte, rest)) = list.split_first() {
        if let [b'.', b'.', end, tail @ ..] = rest
            && byte <= *end
        {
            delimiter[usize::from(byte)..=usize::from(*end)].fill(true);
            list = tail;
        } else {
            delimiter[usize::from(byte)] = true;
            list = rest;
        }
    }
    for index in 1..result.len() {
        if delimiter[usize::from(result[index - 1])] {
            result[index].make_ascii_uppercase();
        }
    }
    // The byte loop edits only ASCII bytes, preserving every UTF-8 sequence.
    #[expect(clippy::expect_used)]
    let result = String::from_utf8(result).expect("ASCII case changes preserve UTF-8");
    result
}

/// PHP's `strtolower($string)` converts ASCII letters to lowercase.
///
/// ```
/// use laravel_rust_format_core::php::strtolower;
///
/// assert_eq!(strtolower("CAFÉ"), "cafÉ");
/// ```
pub fn strtolower(input: &str) -> String {
    input.to_ascii_lowercase()
}

/// PHP's `strtoupper($string)` converts ASCII letters to uppercase.
///
/// ```
/// use laravel_rust_format_core::php::strtoupper;
///
/// assert_eq!(strtoupper("café"), "CAFé");
/// ```
pub fn strtoupper(input: &str) -> String {
    input.to_ascii_uppercase()
}
