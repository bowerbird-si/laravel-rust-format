//! PHP core formatting at PHP 8.4 and 8.5 defaults.
//!
//! | Rust | PHP |
//! | --- | --- |
//! | [`number_format`], [`number_format_with`] | `number_format($num, $decimals, $decimal_separator, $thousands_separator)` |
//! | [`round`] | `round($num, $precision)` with `RoundingMode::HalfAwayFromZero` |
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
//! assert_eq!(number_format(1.005, 2), "1.01");
//! assert_eq!(format!("{:.2}", 0.285), "0.28");
//! assert_eq!(number_format(0.285, 2), "0.29");
//! assert_eq!(format!("{:.0}", 2.5), "2");
//! assert_eq!(number_format(2.5, 0), "3");
//! assert_eq!(format!("{}", 0.1 + 0.2), "0.30000000000000004");
//! assert_eq!(echo(0.1 + 0.2), "0.3");
//! ```

use crate::PhpNumber;

/// PHP's `number_format($num, $decimals)` with a decimal point and comma grouping.
///
/// Integers retain all their digits, including those outside the exact range of a float.
/// Negative precision rounds to tens, hundreds, and larger powers of ten. For those
/// precisions, integral floats in the signed 64-bit range also use integer rounding.
///
/// ```
/// use laravel_rust_format_core::php::number_format;
///
/// assert_eq!(number_format(9_007_199_254_740_993_i64, 0), "9,007,199,254,740,993");
/// assert_eq!(number_format(1234.5, -2), "1,200");
/// assert_eq!(number_format(-0.4, 0), "0");
/// ```
pub fn number_format(num: impl Into<PhpNumber>, decimals: i32) -> String {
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
/// assert_eq!(number_format_with(1234.5, 2, ",", "\u{202f}"), "1\u{202f}234,50");
/// assert_eq!(number_format_with(1234.5, 2, "", ""), "123450");
/// assert_eq!(number_format_with(f64::NEG_INFINITY, 2, ",", ""), "inf");
/// ```
pub fn number_format_with(num: impl Into<PhpNumber>, decimals: i32, dec_point: &str, thousands_sep: &str) -> String {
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
                return "nan".into();
            }
            if value.is_infinite() {
                return "inf".into();
            }
            let magnitude = round(value.abs(), decimals);
            // PHP's fixed-point conversion computes at most 318 fractional digits.
            let fixed_places = places.min(318);
            (value < 0.0 && magnitude != 0.0, format!("{magnitude:.fixed_places$}"))
        }
    };

    let (whole, fraction) = digits.split_once('.').unwrap_or((&digits, ""));
    let groups = (whole.len() - 1) / 3;
    let mut formatted = String::with_capacity(
        usize::from(negative)
            + whole.len()
            + groups * thousands_sep.len()
            + usize::from(places != 0) * dec_point.len()
            + places,
    );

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

    formatted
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
    let number = num.into();
    let value = number.as_f64();
    if number.is_int() && precision >= 0 {
        return value;
    }
    if !value.is_finite() || value == 0.0 || precision > 308 {
        return value;
    }
    if precision == 0 {
        return value.round();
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
    if magnitude >= unscale(units + 0.5) {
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
            .expect("decimal coefficient and exponent")
            .copysign(value)
    };

    if rounded.is_finite() { rounded } else { value }
}

/// PHP's `echo $num` and `(string) $num` with the default `precision=14`.
///
/// Floats use up to 14 significant digits. Scientific notation uses an uppercase `E`, an
/// explicit exponent sign, and at least one fractional digit. Integers print exactly.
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
pub fn echo(num: impl Into<PhpNumber>) -> String {
    let value = match num.into() {
        PhpNumber::Int(value) => return value.to_string(),
        PhpNumber::Float(value) => value,
    };
    if value.is_nan() {
        return "NAN".into();
    }
    if value.is_infinite() {
        return if value.is_sign_negative() { "-INF" } else { "INF" }.into();
    }

    let scientific = format!("{:.13e}", value.abs());
    let (mantissa, exponent) = scientific.split_once('e').expect("scientific format");
    let exponent: i32 = exponent.parse().expect("scientific exponent");
    let (leading, fraction) = mantissa.split_once('.').expect("scientific mantissa");
    let fraction = fraction.trim_end_matches('0');

    let mut output = String::new();
    if value.is_sign_negative() {
        output.push('-');
    }
    match exponent {
        0..=13 => {
            output.push_str(leading);
            let whole_digits = (exponent as usize).min(fraction.len());
            output.push_str(&fraction[..whole_digits]);
            output.extend(std::iter::repeat_n('0', exponent as usize - whole_digits));
            if whole_digits < fraction.len() {
                output.push('.');
                output.push_str(&fraction[whole_digits..]);
            }
        }
        -4..=-1 => {
            output.push_str("0.");
            output.extend(std::iter::repeat_n('0', (-exponent - 1) as usize));
            output.push_str(leading);
            output.push_str(fraction);
        }
        _ => {
            output.push_str(leading);
            output.push('.');
            output.push_str(if fraction.is_empty() { "0" } else { fraction });
            output.push('E');
            if exponent >= 0 {
                output.push('+');
            }
            output.push_str(&exponent.to_string());
        }
    }
    output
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
    String::from_utf8(result).expect("ASCII case changes preserve UTF-8")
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
