use std::cmp::Ordering;

use crate::{Error, PhpNumber, Result, php::Limits};

use super::decimal::Decimal;

/// Removes the fractional part of a whole float as `Number::trim($number)`.
///
/// Laravel round-trips through JSON. An integer written in scientific notation
/// stays a float, and floating-point negative zero becomes integer zero.
///
/// ```
/// use laravel_rust_format_core::{PhpNumber, number::trim};
/// assert_eq!(trim(12.0), PhpNumber::Int(12));
/// assert_eq!(trim(1e17), PhpNumber::Float(1e17));
/// ```
pub fn trim(number: impl Into<PhpNumber>) -> PhpNumber {
    let number = number.into();
    if let PhpNumber::Float(n) = number
        && n.fract() == 0.0
        && n.abs() < 1e17
    {
        let magnitude = Decimal::from_float(n.abs()).write(0, false);
        let value = magnitude.parse::<i64>().expect("integral magnitude below 1e17");
        return PhpNumber::Int(if n < 0.0 { -value } else { value });
    }
    number
}

/// Limits a number as `Number::clamp($number, $min, $max)`.
///
/// Laravel applies PHP's `max` first and then `min`, preserving the selected
/// argument's integer or float type.
///
/// ```
/// use laravel_rust_format_core::{PhpNumber, number::clamp};
/// assert_eq!(clamp(25, 0, 10.0), PhpNumber::Float(10.0));
/// ```
pub fn clamp(number: impl Into<PhpNumber>, min: impl Into<PhpNumber>, max: impl Into<PhpNumber>) -> PhpNumber {
    let (number, min, max) = (number.into(), min.into(), max.into());
    // PHP's nested max selects the first operand for unordered comparisons.
    // Its mixed-number path selects the second if the integer loses precision.
    let choose_min = match compare(number, min) {
        Some(order) => order == Ordering::Less,
        None => matches!(
            (number, min),
            (PhpNumber::Int(int), PhpNumber::Float(_)) | (PhpNumber::Float(_), PhpNumber::Int(int))
                if !int_is_exact_float(int)
        ),
    };
    let lower_bounded = if choose_min { min } else { number };
    if compare(lower_bounded, max) == Some(Ordering::Less) {
        lower_bounded
    } else {
        max
    }
}

/// Splits a range as `Number::pairs($to, $by)`, starting at 0 with an offset of 1.
///
/// A negative step uses its magnitude. Zero is an invalid argument.
///
/// ```
/// use laravel_rust_format_core::{PhpNumber::Int, number::pairs};
/// assert_eq!(pairs(10, 5).unwrap(), [[Int(0), Int(4)], [Int(5), Int(9)], [Int(10), Int(10)]]);
/// ```
pub fn pairs(to: impl Into<PhpNumber>, by: impl Into<PhpNumber>) -> Result<Vec<[PhpNumber; 2]>> {
    pairs_with(to, by, 0, 1)
}

/// Splits a range as `Number::pairs($to, $by, $start, $offset)`.
///
/// If adding the step leaves the lower bound unchanged at floating-point precision,
/// returns an error because the range cannot advance.
///
/// ```
/// use laravel_rust_format_core::{PhpNumber::Int, number::pairs_with};
/// assert_eq!(pairs_with(9, -3, 5, 0).unwrap(), [[Int(5), Int(8)], [Int(8), Int(9)]]);
/// ```
pub fn pairs_with(
    to: impl Into<PhpNumber>,
    by: impl Into<PhpNumber>,
    start: impl Into<PhpNumber>,
    offset: impl Into<PhpNumber>,
) -> Result<Vec<[PhpNumber; 2]>> {
    Limits::UNLIMITED.pairs_with(to, by, start, offset)
}

impl Limits {
    /// Laravel's Number::pairs with ceilings on pair count and collection bytes.
    ///
    /// ~~~
    /// use laravel_rust_format_core::php::Limits;
    /// assert!(Limits::new(1024, 2).pairs_with(10, 5, 0, 1).is_err());
    /// ~~~
    pub fn pairs_with(
        self,
        to: impl Into<PhpNumber>,
        by: impl Into<PhpNumber>,
        start: impl Into<PhpNumber>,
        offset: impl Into<PhpNumber>,
    ) -> Result<Vec<[PhpNumber; 2]>> {
        pairs_with_limits(to, by, start, offset, self)
    }
}

fn pairs_with_limits(
    to: impl Into<PhpNumber>,
    by: impl Into<PhpNumber>,
    start: impl Into<PhpNumber>,
    offset: impl Into<PhpNumber>,
    limits: Limits,
) -> Result<Vec<[PhpNumber; 2]>> {
    let (to, by, mut lower, offset) = (to.into(), by.into(), start.into(), offset.into());
    if by.as_f64() == 0.0 {
        return Err(Error::invalid_argument("The $by argument must not be zero."));
    }

    let step = match by {
        PhpNumber::Int(n) => PhpNumber::from(n.unsigned_abs()),
        PhpNumber::Float(n) => PhpNumber::Float(n.abs()),
    };
    let too_large = || Error::invalid_argument("Number::pairs() output too large");
    let max_pairs = limits.collection_limit::<[PhpNumber; 2]>();
    let limit_error = || {
        Error::new(
            crate::ErrorKind::LimitExceeded,
            "Number::pairs() collection limit exceeded",
        )
    };
    if let (PhpNumber::Int(lower), PhpNumber::Int(to), PhpNumber::Int(step)) = (lower, to, step) {
        let span = i128::from(to) - i128::from(lower);
        let step = i128::from(step);
        let count = (span + step - 1) / step;
        if count > (isize::MAX as usize / std::mem::size_of::<[PhpNumber; 2]>()) as i128 {
            return Err(too_large());
        }
        if count > max_pairs as i128 {
            return Err(limit_error());
        }
    }
    let mut output = Vec::new();
    while compare(lower, to) == Some(Ordering::Less) {
        let next = add(lower, step);
        if next == lower {
            return Err(Error::unsupported("The step is too small to advance the lower bound."));
        }
        let upper = subtract(next, offset);
        let upper = if compare(upper, to) == Some(Ordering::Greater) {
            to
        } else {
            upper
        };
        if output.len() == max_pairs {
            return Err(limit_error());
        }
        output.try_reserve(1).map_err(|_| too_large())?;
        output.push([lower, upper]);
        lower = next;
    }

    if let Some(last) = output.last()
        && compare(lower, to) == Some(Ordering::Equal)
        && compare(last[1], to) == Some(Ordering::Less)
    {
        if output.len() == max_pairs {
            return Err(limit_error());
        }
        output.try_reserve(1).map_err(|_| too_large())?;
        output.push([lower, to]);
    }
    Ok(output)
}

fn int_is_exact_float(int: i64) -> bool {
    let float = int as f64;
    float < -(i64::MIN as f64) && float as i64 == int
}

fn compare(a: PhpNumber, b: PhpNumber) -> Option<Ordering> {
    match (a, b) {
        (PhpNumber::Int(a), PhpNumber::Int(b)) => Some(a.cmp(&b)),
        _ => a.as_f64().partial_cmp(&b.as_f64()),
    }
}

fn add(a: PhpNumber, b: PhpNumber) -> PhpNumber {
    if let (PhpNumber::Int(a), PhpNumber::Int(b)) = (a, b)
        && let Some(n) = a.checked_add(b)
    {
        return PhpNumber::Int(n);
    }
    PhpNumber::Float(a.as_f64() + b.as_f64())
}

fn subtract(a: PhpNumber, b: PhpNumber) -> PhpNumber {
    if let (PhpNumber::Int(a), PhpNumber::Int(b)) = (a, b)
        && let Some(n) = a.checked_sub(b)
    {
        return PhpNumber::Int(n);
    }
    PhpNumber::Float(a.as_f64() - b.as_f64())
}
