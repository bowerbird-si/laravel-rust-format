//! English [`Illuminate\Support\Number`](https://api.laravel.com/docs/13.x/Illuminate/Support/Number.html).
//!
//! | Rust | Laravel 13 |
//! | --- | --- |
//! | [`format()`], [`format_with`] | `Number::format()` |
//! | [`file_size`], [`file_size_with`] | `Number::fileSize()` |
//! | [`percentage`], [`percentage_with`] | `Number::percentage()` |
//! | [`currency`], [`currency_with`] | `Number::currency()` |
//! | [`abbreviate`], [`abbreviate_with`] | `Number::abbreviate()` |
//! | [`for_humans`], [`for_humans_with`] | `Number::forHumans()` |
//! | [`ordinal`] | `Number::ordinal()` |
//! | [`trim`], [`clamp`], [`pairs`], [`pairs_with`] | `Number::trim()`, `Number::clamp()`, `Number::pairs()` |
//!
//! ## Rounding
//!
//! ICU uses half-even. With zero fractional digits, `Number::format(2.5, 0)` gives
//! `"2"`, while PHP's `number_format(2.5)` uses half-up and gives `"3"`. With
//! precision omitted, Laravel's `Number::format(2.5)` gives `"2.5"`.
//!
//! ## ICU data
//!
//! These formats use locale `en`. Currency takes an explicit [`IcuData`] selection through
//! [`currency_with`]. The short form defaults to production's ICU **72.1**; ICU **76.1** is
//! also available. Tables capture the output of PHP's
//! `NumberFormatter`. Generate the table for another ICU major by running
//! `conformance/tools/number_currency_data.php` with that runtime's PHP and intl extension.
//! Supported majors are reported by [`IcuData::from_major`].
//!
//! `Number::spell()`, `Number::spellOrdinal()` and `Number::parse*()` are `spell`,
//! `spell_ordinal` and `parse`. Other locales go through a `Locale`: Laravel's mutable
//! locale and currency defaults (`useLocale`, `withCurrency`, …) become explicit values.
//!
//! File size and magnitude scaling follow Illuminate Support 13.39.0 (MIT).

mod decimal;
mod ranges;

use crate::PhpNumber;
use decimal::Decimal;

pub use ranges::{clamp, pairs, pairs_with, trim};
mod ext;
pub use ext::*;

/// Fractional digits for Laravel's `precision` or `maxPrecision` arguments.
///
/// `maxPrecision` takes precedence in PHP. Choose [`Precision::Max`] when both are supplied.
///
/// ```
/// use laravel_rust_format_core::number::{Precision, format_with};
/// assert_eq!(format_with(12.3, Precision::Exact(2)), "12.30");
/// assert_eq!(format_with(12.3, Precision::Max(2)), "12.3");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Precision {
    /// Laravel's `precision` argument, which pads with trailing zeros.
    ///
    /// ```
    /// # use laravel_rust_format_core::number::{Precision, format_with};
    /// assert_eq!(format_with(5, Precision::Exact(1)), "5.0");
    /// ```
    Exact(i64),
    /// Laravel's `maxPrecision` argument, which suppresses trailing zeros.
    ///
    /// ```
    /// # use laravel_rust_format_core::number::{Precision, format_with};
    /// assert_eq!(format_with(5.125, Precision::Max(2)), "5.12");
    /// ```
    Max(i64),
}

impl Precision {
    fn bounds(self, currency_digits: Option<i32>) -> (usize, i32) {
        // PHP forwards an int32 attribute. ICU's fixed decimal width uses narrower storage,
        // and setting a currency applies its own precision cap.
        match self {
            Self::Exact(n) => match (n as i32, currency_digits) {
                (-1, Some(digits)) => (digits as usize, digits),
                (1000.., Some(_)) => (999, 999),
                (-1, None) => (0, 6),
                (..=-2, _) => (0, i32::MAX),
                (n, _) => match n as i16 {
                    -1 => (0, i32::MAX),
                    ..=-2 => (0, 0),
                    n => (n as usize, i32::from(n)),
                },
            },
            Self::Max(n) => match n as i32 {
                -1 => (0, 6),
                ..=-2 | 32_768.. => (0, i32::MAX),
                n => (0, n),
            },
        }
    }
}

macro_rules! register_icu_data {
    ($($(#[$attribute:meta])* $variant:ident, $major:literal, $table:ident;)+) => {
        $(mod $table;)+

        /// Version of the English currency data used to reproduce `Number::currency()`.
        ///
        /// ```
        /// use laravel_rust_format_core::number::IcuData;
        /// assert_eq!(IcuData::from_major(76), Some(IcuData::Icu76));
        /// ```
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
        #[non_exhaustive]
        pub enum IcuData {
            $($(#[$attribute])* $variant,)+
        }

        impl IcuData {
            /// Selects the available currency data for the PHP runtime's ICU major version.
            ///
            /// ```
            /// # use laravel_rust_format_core::number::IcuData;
            /// assert_eq!(IcuData::from_major(76).unwrap().version(), "76.1");
            /// ```
            pub const fn from_major(major: u32) -> Option<Self> {
                match major {
                    $($major => Some(Self::$variant),)+
                    _ => None,
                }
            }

            /// The ICU data version underlying `Number::currency()` for this selection.
            ///
            /// ```
            /// # use laravel_rust_format_core::number::IcuData;
            /// assert_eq!(IcuData::Icu76.version(), "76.1");
            /// ```
            pub const fn version(self) -> &'static str {
                match self {
                    $(Self::$variant => $table::VERSION,)+
                }
            }

            fn currency_data(self) -> CurrencyData {
                match self {
                    $(Self::$variant => CurrencyData {
                        valid_ascii: $table::VALID_ASCII,
                        unspaced_ascii: $table::UNSPACED_ASCII,
                        exceptions: $table::CURRENCIES,
                    },)+
                }
            }
        }
    };
}

include!("icu_registry.rs");

/// Formats an English decimal as `Number::format($number)`.
///
/// Uses grouping and up to three fractional digits. Rounded zero has no minus sign.
///
/// ```
/// use laravel_rust_format_core::number::format;
/// assert_eq!(format(1234.56789), "1,234.568");
/// assert_eq!(format(-0.0001), "0");
/// ```
pub fn format(number: impl Into<PhpNumber>) -> String {
    format_with(number, Precision::Max(3))
}

/// Formats an English decimal as `Number::format($number, $precision, $maxPrecision)`.
///
/// ```
/// use laravel_rust_format_core::number::{Precision, format_with};
/// assert_eq!(format_with(2.675, Precision::Exact(2)), "2.68");
/// ```
pub fn format_with(number: impl Into<PhpNumber>, precision: Precision) -> String {
    format_decimal(number.into(), precision, 0)
}

/// Formats bytes as `Number::fileSize($bytes)`, using zero fractional digits.
///
/// Laravel switches units once the magnitude divided by 1024 exceeds 0.9.
///
/// ```
/// use laravel_rust_format_core::number::file_size;
/// assert_eq!(file_size(1000), "1 KB");
/// assert_eq!(file_size(2560), "2 KB");
/// ```
pub fn file_size(bytes: impl Into<PhpNumber>) -> String {
    file_size_with(bytes, Precision::Exact(0))
}

/// Formats bytes as `Number::fileSize($bytes, $precision, $maxPrecision)`.
///
/// ```
/// use laravel_rust_format_core::number::{Precision, file_size_with};
/// assert_eq!(file_size_with(2560, Precision::Max(2)), "2.5 KB");
/// ```
pub fn file_size_with(bytes: impl Into<PhpNumber>, precision: Precision) -> String {
    format_file_size(bytes.into(), |value| format_with(value, precision))
}

fn format_file_size(mut bytes: PhpNumber, format: impl Fn(PhpNumber) -> String) -> String {
    const UNITS: [&str; 9] = ["B", "KB", "MB", "GB", "TB", "PB", "EB", "ZB", "YB"];
    let mut unit = 0;

    if bytes.as_f64().is_finite() {
        while unit < UNITS.len() - 1 && bytes.as_f64().abs() / 1024.0 > 0.9 {
            bytes = divide(bytes, 1024);
            unit += 1;
        }
    }
    format!("{} {}", format(bytes), UNITS[unit])
}

/// Formats a percent as `Number::percentage($number, $precision)`.
///
/// The input is already a percentage. Supply `50` for fifty percent.
///
/// ```
/// use laravel_rust_format_core::number::percentage;
/// assert_eq!(percentage(50, 1), "50.0%");
/// ```
pub fn percentage(number: impl Into<PhpNumber>, precision: i64) -> String {
    percentage_with(number, Precision::Exact(precision))
}

/// Formats a percent as `Number::percentage($number, $precision, $maxPrecision)`.
///
/// Laravel divides the input by 100 first. ICU then scales the decimal quantity by 100.
///
/// ```
/// use laravel_rust_format_core::number::{Precision, percentage_with};
/// assert_eq!(percentage_with(12.3, Precision::Max(2)), "12.3%");
/// ```
pub fn percentage_with(number: impl Into<PhpNumber>, precision: Precision) -> String {
    format!("{}%", format_decimal(divide(number.into(), 100), precision, 2))
}

/// Formats a currency as `Number::currency($number, $in)` with the default [`IcuData`].
///
/// An empty code selects Laravel's default, USD. A code ICU rejects returns `None`
/// (PHP returns `false`).
///
/// ```
/// use laravel_rust_format_core::number::currency;
/// assert_eq!(currency(1234.5, "").as_deref(), Some("$1,234.50"));
/// assert_eq!(currency(1234.5, "JPY").as_deref(), Some("¥1,234"));
/// ```
pub fn currency(number: impl Into<PhpNumber>, code: &str) -> Option<String> {
    currency_with(number, code, IcuData::default(), None)
}

/// Formats currency as `Number::currency($number, $in, 'en', $precision)` using the selected data.
///
/// PHP's `formatCurrency()` converts the amount to a double. An omitted precision uses the
/// selected currency's usual number of fractional digits.
///
/// ```
/// use laravel_rust_format_core::number::{IcuData, currency_with};
/// assert_eq!(
///     currency_with(-1234.5, "CHF", IcuData::Icu76, Some(1)).as_deref(),
///     Some("-CHF\u{a0}1,234.5"),
/// );
/// ```
pub fn currency_with(number: impl Into<PhpNumber>, code: &str, icu: IcuData, precision: Option<i64>) -> Option<String> {
    let code = if code.is_empty() || code == "0" { "USD" } else { code };
    let data = icu.currency_data();
    let code = code.as_bytes().get(..3)?;
    if !code.iter().all(|byte| data.valid_ascii.contains(byte)) {
        return None;
    }
    let code = std::str::from_utf8(code).ok()?.to_ascii_uppercase();

    let pattern = data
        .exceptions
        .binary_search_by_key(&code.as_str(), |&(key, _)| key)
        .ok()
        .map(|index| &data.exceptions[index].1);
    let digits = pattern.map_or(2, |pattern| pattern.digits);
    let (minimum, maximum) = precision.map_or((digits as usize, digits), |precision| {
        Precision::Exact(precision).bounds(Some(digits))
    });

    let number = number.into().as_f64();
    let (body, sign) = match special(number) {
        Some((body, sign)) => (body.to_owned(), sign),
        None => finite_decimal(PhpNumber::Float(number), minimum, maximum, 0),
    };

    let (prefix, suffix) = match pattern {
        Some(pattern) => match sign {
            Sign::Positive => pattern.positive,
            Sign::Negative => pattern.negative,
            Sign::Infinity => pattern.infinity,
            Sign::NegativeInfinity => pattern.negative_infinity,
            Sign::Nan => pattern.nan,
        },
        None => {
            let space = if number.is_finite() && !data.unspaced_ascii.contains(&code.as_bytes()[2]) {
                "\u{a0}"
            } else {
                ""
            };
            return Some(format!("{}{code}{space}{body}", sign.minus()));
        }
    };
    Some(format!("{prefix}{body}{suffix}"))
}

type Affixes = (&'static str, &'static str);

struct CurrencyPattern {
    digits: i32,
    positive: Affixes,
    negative: Affixes,
    infinity: Affixes,
    negative_infinity: Affixes,
    nan: Affixes,
}

struct CurrencyData {
    valid_ascii: &'static [u8],
    unspaced_ascii: &'static [u8],
    exceptions: &'static [(&'static str, CurrencyPattern)],
}

/// Formats a number as `Number::abbreviate($number, $precision)`.
///
/// The unit can advance after rounding, so 999.5 becomes 1K at zero precision.
///
/// ```
/// use laravel_rust_format_core::number::abbreviate;
/// assert_eq!(abbreviate(999.5, 0), "1K");
/// ```
pub fn abbreviate(number: impl Into<PhpNumber>, precision: i64) -> String {
    abbreviate_with(number, Precision::Exact(precision))
}

/// Formats a number as `Number::abbreviate($number, $precision, $maxPrecision)`.
///
/// ```
/// use laravel_rust_format_core::number::{Precision, abbreviate_with};
/// assert_eq!(abbreviate_with(1200, Precision::Max(2)), "1.2K");
/// ```
pub fn abbreviate_with(number: impl Into<PhpNumber>, precision: Precision) -> String {
    for_humans_with(number, precision, true)
}

/// Formats a number as `Number::forHumans($number, $precision)`, with full unit names.
///
/// Laravel recursively appends quadrillions for very large numbers.
///
/// ```
/// use laravel_rust_format_core::number::for_humans;
/// assert_eq!(for_humans(1e18, 0), "1 thousand quadrillion");
/// ```
pub fn for_humans(number: impl Into<PhpNumber>, precision: i64) -> String {
    for_humans_with(number, Precision::Exact(precision), false)
}

/// Formats a magnitude as `Number::forHumans($number, $precision, $maxPrecision, $abbreviate)`.
///
/// ```
/// use laravel_rust_format_core::number::{Precision, for_humans_with};
/// assert_eq!(for_humans_with(1200, Precision::Max(2), false), "1.2 thousand");
/// ```
pub fn for_humans_with(number: impl Into<PhpNumber>, precision: Precision, abbreviate: bool) -> String {
    let base_precision = match precision {
        Precision::Exact(digits) => digits,
        Precision::Max(_) => 0,
    };
    summarize(number.into(), base_precision, abbreviate, |value| {
        format_with(value, precision)
    })
}

fn summarize(number: PhpNumber, base_precision: i64, abbreviate: bool, format: impl Fn(PhpNumber) -> String) -> String {
    let units = if abbreviate {
        ["", "K", "M", "B", "T", "Q"]
    } else {
        ["", " thousand", " million", " billion", " trillion", " quadrillion"]
    };
    let n = number.as_f64();
    if !n.is_finite() {
        return format(number);
    }
    let zero_summary = || {
        if base_precision > 0 {
            format(0.into())
        } else {
            "0".to_owned()
        }
    };
    if n == 0.0 {
        return zero_summary();
    }

    let mut magnitude = n.abs();
    let mut quadrillions = 0;
    while magnitude >= 1e15 {
        magnitude /= 1e15;
        quadrillions += 1;
    }

    let exponent = magnitude.log10().floor() as i32;
    let mut unit = (exponent / 3).clamp(0, 5) as usize;
    let mut scaled = magnitude / 10_u64.pow((unit * 3) as u32) as f64;
    let mut rendered = format(scaled.into());

    // The scaled value is below 1000. Laravel promotes the unit if rounding reaches it.
    if unit + 1 < units.len() && rendered == format(1000.into()) {
        unit += 1;
        scaled /= 1000.0;
        rendered = format(scaled.into());
    }

    if n < 0.0 && rendered != zero_summary() {
        rendered.insert(0, '-');
    }
    rendered.push_str(units[unit]);
    rendered.push_str(&units[5].repeat(quadrillions));
    rendered
}

/// Formats an ordinal as `Number::ordinal($number)`.
///
/// ICU determines the suffix separately from the displayed rounded number. It also
/// uses U+2212 for ordinary negative ordinals. Floating-point negative zero yields `"-0th"`.
///
/// ```
/// use laravel_rust_format_core::number::ordinal;
/// assert_eq!(ordinal(-1), "−1st");
/// assert_eq!(ordinal(1.9), "2st");
/// ```
pub fn ordinal(number: impl Into<PhpNumber>) -> String {
    let number = number.into();
    match number {
        PhpNumber::Int(i64::MIN) => format(number),
        PhpNumber::Int(n) => integer_ordinal(n),
        PhpNumber::Float(n) if n.is_nan() => "NaN".to_owned(),
        PhpNumber::Float(n) if n == f64::INFINITY => "∞".to_owned(),
        PhpNumber::Float(n) if n == f64::NEG_INFINITY => "−∞".to_owned(),
        PhpNumber::Float(n) if n.is_sign_negative() && n == 0.0 => "-0th".to_owned(),
        PhpNumber::Float(n) if n < 0.0 && n.fract() == 0.0 => {
            // The negative rule uses the integer substitution for integral doubles.
            const LIMIT: f64 = (1_u64 << 54) as f64;
            integer_ordinal(n.max(-LIMIT) as i64)
        }
        PhpNumber::Float(n) => {
            let magnitude = n.abs();
            let indicator = if magnitude < 1.0 {
                ((magnitude + 0.5) as u32).min(1)
            } else if magnitude <= f64::from(i32::MAX) {
                magnitude as u32
            } else {
                0
            };
            let sign = if n < 0.0 { "−" } else { "" };
            let body = format_with(magnitude, Precision::Exact(0));
            format!("{sign}{body}{}", ordinal_suffix(indicator))
        }
    }
}

fn integer_ordinal(n: i64) -> String {
    let sign = if n < 0 { "−" } else { "" };
    let magnitude = n.unsigned_abs();
    let body = format_with(magnitude, Precision::Exact(0));
    // ICU's suffix rules use a signed 32-bit value even when the displayed integer is i64.
    format!("{sign}{body}{}", ordinal_suffix((magnitude as i32).unsigned_abs()))
}

fn ordinal_suffix(n: u32) -> &'static str {
    if matches!(n % 100, 11..=13) {
        return "th";
    }
    match n % 10 {
        1 => "st",
        2 => "nd",
        3 => "rd",
        _ => "th",
    }
}

#[derive(Clone, Copy)]
enum Sign {
    Positive,
    Negative,
    Infinity,
    NegativeInfinity,
    Nan,
}

impl Sign {
    fn minus(self) -> &'static str {
        match self {
            Self::Negative | Self::NegativeInfinity => "-",
            _ => "",
        }
    }
}

fn special(n: f64) -> Option<(&'static str, Sign)> {
    if n.is_nan() {
        Some(("NaN", Sign::Nan))
    } else if n == f64::INFINITY {
        Some(("∞", Sign::Infinity))
    } else if n == f64::NEG_INFINITY {
        Some(("∞", Sign::NegativeInfinity))
    } else {
        None
    }
}

fn format_decimal(number: PhpNumber, precision: Precision, multiplier: i32) -> String {
    if let Some((body, sign)) = special(number.as_f64()) {
        return format!("{}{body}", sign.minus());
    }
    let (minimum, maximum) = precision.bounds(None);
    let (body, sign) = finite_decimal(number, minimum, maximum, multiplier);
    format!("{}{body}", sign.minus())
}

fn finite_decimal(number: PhpNumber, minimum: usize, maximum: i32, multiplier: i32) -> (String, Sign) {
    let mut decimal = Decimal::from_number(number);
    decimal.scale(multiplier);
    decimal.round(maximum);
    let sign = if number.as_f64() < 0.0 && !decimal.is_zero() {
        Sign::Negative
    } else {
        Sign::Positive
    };
    (decimal.write(minimum, true), sign)
}

fn divide(number: PhpNumber, divisor: i64) -> PhpNumber {
    match number {
        PhpNumber::Int(n) if n % divisor == 0 => PhpNumber::Int(n / divisor),
        _ => PhpNumber::Float(number.as_f64() / divisor as f64),
    }
}
