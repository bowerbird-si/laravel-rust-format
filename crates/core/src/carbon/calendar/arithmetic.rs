use super::*;
use crate::{PhpNumber, php};
use CalendarUnit::*;

fn months_from(date: Date, months: i64, days: i64) -> Result<Date> {
    let month = i64::from(date.month()).checked_add(months).ok_or_else(invalid_date)?;
    let day = i64::from(date.day()).checked_add(days).ok_or_else(invalid_date)?;
    normalize_date(i64::from(date.year()), month, day)
}

pub(super) fn shift_days(date: &ZonedDateTime, days: i64) -> Result<ZonedDateTime> {
    if days == 0 {
        return Ok(date.clone());
    }
    resolve_wall(date, on_date(add_date_days(date.date(), days)?, date.time()))
}

fn shift_months(date: &ZonedDateTime, months: i64, overflow: bool) -> Result<ZonedDateTime> {
    if months == 0 {
        return Ok(date.clone());
    }
    let shifted = months_from(date.date(), months, 0)?;
    let result = resolve_wall(date, on_date(shifted, date.time()))?;
    if overflow || date.day() == result.day() {
        return Ok(result);
    }
    let last = add_date_days(result.date().first_of_month(), -1)?;
    resolve_wall(&result, on_date(last, result.time()))
}

// CarbonInterval::fromString decomposes fractional units one field at a time. Its
// six-place carry/zero check applies at each step, even for fractional microseconds.
fn split(value: f64) -> (i64, f64) {
    let integer = value as i64;
    let fraction = value - integer as f64;
    match php::round(fraction, 6) {
        0.0 => (integer, 0.0),
        1.0 => (integer + 1, 0.0),
        _ => (integer, fraction),
    }
}

fn elapsed_micros(unit: CalendarUnit, integer: i64, fraction: f64) -> Result<i64> {
    let fraction_as = |unit, multiplier| {
        let (whole, rest) = split(fraction * multiplier);
        elapsed_micros(unit, whole, rest)
    };
    let multiply = |scale: i64, tail: i64| {
        integer
            .checked_mul(scale)
            .and_then(|i| i.checked_add(tail))
            .ok_or_else(invalid_date)
    };
    match unit {
        // Carbon stores this field as DateInterval.f in floating-point seconds.
        Microsecond => Ok(((integer as f64 / 1_000_000.0) * 1_000_000.0).round() as i64),
        Millisecond => multiply(1_000, php::round(fraction * 1_000.0, 0) as i64),
        Second => multiply(MICROS_PER_SECOND, fraction_as(Millisecond, 1_000.0)?),
        Minute => multiply(60 * MICROS_PER_SECOND, fraction_as(Second, 60.0)?),
        Hour => multiply(3_600 * MICROS_PER_SECOND, fraction_as(Minute, 60.0)?),
        _ => unreachable!("only elapsed units are converted to microseconds"),
    }
}

fn interval_number(value: f64) -> f64 {
    let decimal = php::echo(value);
    if decimal.contains(['e', 'E']) {
        if value > 1.0 {
            php::round(value, 0)
        } else {
            php::round(value, 14)
        }
    } else {
        decimal.parse().unwrap_or(value)
    }
}

fn shift_weekdays(date: &ZonedDateTime, value: f64) -> Result<ZonedDateTime> {
    let whole = value.trunc() as i64;
    if i32::try_from(whole).is_err() {
        return Err(invalid_date());
    }
    let rest = value - whole as f64;
    let sign = if value < 0.0 { -1 } else { 1 };
    let mut result = date.clone();
    if whole != 0 {
        // Use the nearest weekday on the opposite side as the base for a weekend start.
        let weekday = i64::from(date.weekday().to_monday_zero_offset());
        let adjustment = if weekday < 5 {
            0
        } else if sign > 0 {
            4 - weekday
        } else {
            7 - weekday
        };
        let weekday = (weekday + adjustment).rem_euclid(7);
        let weeks = (weekday + whole).div_euclid(5);
        let days = weeks * 7 + (weekday + whole).rem_euclid(5) - weekday + adjustment;
        let target = add_date_days(date.date(), days)?;
        let time = Time::new(date.hour(), date.minute(), date.second(), 0).map_err(jiff_error)?;
        result = resolve_wall(date, on_date(target, time))?;
        // Carbon restores the original wall-clock time after the business-day movement.
        // On a skipped date the normalized result's date must be used for that restoration.
        if result.date() != target {
            result = resolve_wall(&result, on_date(result.date(), time))?;
        }
    }
    if rest != 0.0 {
        result = shift_unit(&result, Day, rest.into(), true)?;
        while comparison::weekend(result.weekday()) {
            result = shift_days(&result, sign)?;
        }
    }
    Ok(result)
}

pub(super) fn shift_unit(
    date: &ZonedDateTime,
    unit: CalendarUnit,
    value: PhpNumber,
    overflow: bool,
) -> Result<ZonedDateTime> {
    let numeric = value.as_f64();
    if !numeric.is_finite() {
        return Err(invalid_date());
    }
    if numeric == 0.0 {
        return Ok(date.clone());
    }
    let (unit, scale) = match unit {
        Millennium => (Year, 1_000),
        Century => (Year, 100),
        Decade => (Year, 10),
        Quarter => (Month, 3),
        Millisecond => (Microsecond, 1_000),
        _ => (unit, 1),
    };
    if unit == Weekday {
        return shift_weekdays(date, numeric);
    }
    let (whole, fraction) = match value {
        PhpNumber::Int(value) => (
            value
                .checked_abs()
                .and_then(|x| x.checked_mul(scale))
                .ok_or_else(invalid_date)?,
            0.0,
        ),
        PhpNumber::Float(value) => {
            let magnitude = interval_number(value.abs() * scale as f64);
            if magnitude >= i64::MAX as f64 {
                return Err(invalid_date());
            }
            split(magnitude)
        }
    };
    let sign = if numeric < 0.0 { -1 } else { 1 };
    match unit {
        Year | Month => {
            let factor = if unit == Year { 12 } else { 1 };
            let months = whole.checked_mul(factor).ok_or_else(invalid_date)?;
            shift_months(date, sign * months, overflow)
        }
        Week | Day => {
            let (days, partial) = if unit == Week {
                let (extra, rest) = split(fraction * 7.0);
                let days = whole
                    .checked_mul(7)
                    .and_then(|x| x.checked_add(extra))
                    .ok_or_else(invalid_date)?;
                (days, rest)
            } else {
                (whole, fraction)
            };
            let date = shift_days(date, sign * days)?;
            let (hours, rest) = split(partial * 24.0);
            shift_micros(&date, sign * elapsed_micros(Hour, hours, rest)?)
        }
        Hour | Minute | Second | Microsecond => shift_micros(date, sign * elapsed_micros(unit, whole, fraction)?),
        _ => Err(Error::invalid_argument("Carbon cannot add this unit")),
    }
}

/// Carbon's `addUnit($unit, $value)`, with default month overflow.
///
/// ```
/// use jiff::civil::date;
/// use laravel_rust_format_core::carbon::{CalendarUnit, add_unit};
/// assert_eq!(add_unit(date(2024, 1, 31), CalendarUnit::Month, 1).unwrap().date(), date(2024, 3, 2));
/// ```
pub fn add_unit(date: impl CarbonInput, unit: CalendarUnit, amount: impl Into<PhpNumber>) -> Result<ZonedDateTime> {
    add_unit_with_overflow(date, unit, amount, true)
}

/// Carbon's `addUnit($unit, $value, $overflow)`. `false` clamps year/month-family
/// operations at the last day of the target month.
///
/// ```
/// use jiff::civil::date;
/// use laravel_rust_format_core::carbon::{CalendarUnit, add_unit_with_overflow};
/// assert_eq!(add_unit_with_overflow(date(2024, 1, 31), CalendarUnit::Month, 1, false).unwrap().day(), 29);
/// ```
pub fn add_unit_with_overflow(
    date: impl CarbonInput,
    unit: CalendarUnit,
    amount: impl Into<PhpNumber>,
    overflow: bool,
) -> Result<ZonedDateTime> {
    shift_unit(&date_input(date)?, unit, amount.into(), overflow)
}

/// Carbon's `subUnit($unit, $value)`, with default month overflow.
///
/// ```
/// use jiff::civil::date;
/// use laravel_rust_format_core::carbon::{CalendarUnit, sub_unit};
/// assert_eq!(sub_unit(date(2024, 3, 31), CalendarUnit::Month, 1).unwrap().date(), date(2024, 3, 2));
/// ```
pub fn sub_unit(date: impl CarbonInput, unit: CalendarUnit, amount: impl Into<PhpNumber>) -> Result<ZonedDateTime> {
    sub_unit_with_overflow(date, unit, amount, true)
}

/// Carbon's `subUnit($unit, $value, $overflow)`. A negative amount moves forward.
///
/// ```
/// use jiff::civil::date;
/// use laravel_rust_format_core::carbon::{CalendarUnit, sub_unit_with_overflow};
/// assert_eq!(sub_unit_with_overflow(date(2024, 3, 31), CalendarUnit::Month, 1, false).unwrap().day(), 29);
/// ```
pub fn sub_unit_with_overflow(
    date: impl CarbonInput,
    unit: CalendarUnit,
    amount: impl Into<PhpNumber>,
    overflow: bool,
) -> Result<ZonedDateTime> {
    let amount = match amount.into() {
        PhpNumber::Int(value) if value != i64::MIN => PhpNumber::Int(-value),
        number => PhpNumber::Float(-number.as_f64()),
    };
    shift_unit(&date_input(date)?, unit, amount, overflow)
}

macro_rules! add_sub {
    ($unit:ident, $add:ident, $sub:ident, $php:literal, $note:literal, $forward:literal, $backward:literal) => {
        #[doc = concat!("Carbon's `add", $php, "()`. ", $note, "\n\n```\n",
            "use jiff::civil::date;\nuse laravel_rust_format_core::carbon::", stringify!($add), ";\n",
            "assert_eq!(", stringify!($add), "(date(2024, 1, 31), 1).unwrap().datetime().to_string(), \"", $forward, "\");\n```")]
        pub fn $add(date: impl CarbonInput, amount: impl Into<PhpNumber>) -> Result<ZonedDateTime> {
            add_unit(date, $unit, amount)
        }
        #[doc = concat!("Carbon's `sub", $php, "()`. ", $note, "\n\n```\n",
            "use jiff::civil::date;\nuse laravel_rust_format_core::carbon::", stringify!($sub), ";\n",
            "assert_eq!(", stringify!($sub), "(date(2024, 1, 31), 1).unwrap().datetime().to_string(), \"", $backward, "\");\n```")]
        pub fn $sub(date: impl CarbonInput, amount: impl Into<PhpNumber>) -> Result<ZonedDateTime> {
            sub_unit(date, $unit, amount)
        }
    };
}

add_sub!(
    Microsecond,
    add_microseconds,
    sub_microseconds,
    "Microseconds",
    "Uses elapsed time at microsecond precision.",
    "2024-01-31T00:00:00.000001",
    "2024-01-30T23:59:59.999999"
);
add_sub!(
    Millisecond,
    add_milliseconds,
    sub_milliseconds,
    "Milliseconds",
    "Uses elapsed time at microsecond precision.",
    "2024-01-31T00:00:00.001",
    "2024-01-30T23:59:59.999"
);
add_sub!(
    Second,
    add_seconds,
    sub_seconds,
    "Seconds",
    "Uses elapsed time across offset transitions.",
    "2024-01-31T00:00:01",
    "2024-01-30T23:59:59"
);
add_sub!(
    Minute,
    add_minutes,
    sub_minutes,
    "Minutes",
    "Uses elapsed time across offset transitions.",
    "2024-01-31T00:01:00",
    "2024-01-30T23:59:00"
);
add_sub!(
    Hour,
    add_hours,
    sub_hours,
    "Hours",
    "Uses elapsed time across offset transitions.",
    "2024-01-31T01:00:00",
    "2024-01-30T23:00:00"
);
add_sub!(
    Day,
    add_days,
    sub_days,
    "Days",
    "Whole days use calendar time.",
    "2024-02-01T00:00:00",
    "2024-01-30T00:00:00"
);
add_sub!(
    Weekday,
    add_weekdays,
    sub_weekdays,
    "Weekdays",
    "Integral movements skip Saturday and Sunday and clear microseconds.",
    "2024-02-01T00:00:00",
    "2024-01-30T00:00:00"
);
add_sub!(
    Week,
    add_weeks,
    sub_weeks,
    "Weeks",
    "Whole weeks move in calendar days.",
    "2024-02-07T00:00:00",
    "2024-01-24T00:00:00"
);
add_sub!(
    Month,
    add_months,
    sub_months,
    "Months",
    "The day can overflow the target month.",
    "2024-03-02T00:00:00",
    "2023-12-31T00:00:00"
);
add_sub!(
    Quarter,
    add_quarters,
    sub_quarters,
    "Quarters",
    "Each quarter moves three months with overflow.",
    "2024-05-01T00:00:00",
    "2023-10-31T00:00:00"
);
add_sub!(
    Year,
    add_years,
    sub_years,
    "Years",
    "Leap day can overflow into March.",
    "2025-01-31T00:00:00",
    "2023-01-31T00:00:00"
);
add_sub!(
    Decade,
    add_decades,
    sub_decades,
    "Decades",
    "Each decade moves ten years with overflow.",
    "2034-01-31T00:00:00",
    "2014-01-31T00:00:00"
);
add_sub!(
    Century,
    add_centuries,
    sub_centuries,
    "Centuries",
    "Each century moves one hundred years with overflow.",
    "2124-01-31T00:00:00",
    "1924-01-31T00:00:00"
);
add_sub!(
    Millennium,
    add_millennia,
    sub_millennia,
    "Millennia",
    "Each millennium moves one thousand years with overflow.",
    "3024-01-31T00:00:00",
    "1024-01-31T00:00:00"
);

macro_rules! overflow_variant {
    ($name:ident, $dispatch:ident, $unit:ident, $overflow:literal, $php:literal, $note:literal, $day:literal) => {
        #[doc = concat!("Carbon's `", $php, "()`. ", $note, "\n\n```\n",
            "use jiff::civil::date;\nuse laravel_rust_format_core::carbon::", stringify!($name), ";\n",
            "assert_eq!(", stringify!($name), "(date(2024, 2, 29), 1).unwrap().day(), ", stringify!($day), ");\n```")]
        pub fn $name(date: impl CarbonInput, amount: impl Into<PhpNumber>) -> Result<ZonedDateTime> {
            $dispatch(date, $unit, amount, $overflow)
        }
    };
}
overflow_variant!(
    add_months_no_overflow,
    add_unit_with_overflow,
    Month,
    false,
    "addMonthsNoOverflow",
    "Clamps the day to the end of the target month.",
    29
);
overflow_variant!(
    add_months_with_overflow,
    add_unit_with_overflow,
    Month,
    true,
    "addMonthsWithOverflow",
    "Carries the extra days into the following month.",
    29
);
overflow_variant!(
    sub_months_no_overflow,
    sub_unit_with_overflow,
    Month,
    false,
    "subMonthsNoOverflow",
    "Clamps the day to the end of the target month.",
    29
);
overflow_variant!(
    sub_months_with_overflow,
    sub_unit_with_overflow,
    Month,
    true,
    "subMonthsWithOverflow",
    "Carries the extra days into the following month.",
    29
);
overflow_variant!(
    add_quarters_no_overflow,
    add_unit_with_overflow,
    Quarter,
    false,
    "addQuartersNoOverflow",
    "Clamps the day to the end of the target month.",
    29
);
overflow_variant!(
    add_quarters_with_overflow,
    add_unit_with_overflow,
    Quarter,
    true,
    "addQuartersWithOverflow",
    "Carries the extra days into the following month.",
    29
);
overflow_variant!(
    sub_quarters_no_overflow,
    sub_unit_with_overflow,
    Quarter,
    false,
    "subQuartersNoOverflow",
    "Clamps the day to the end of the target month.",
    29
);
overflow_variant!(
    sub_quarters_with_overflow,
    sub_unit_with_overflow,
    Quarter,
    true,
    "subQuartersWithOverflow",
    "Carries the extra days into the following month.",
    29
);
overflow_variant!(
    add_years_no_overflow,
    add_unit_with_overflow,
    Year,
    false,
    "addYearsNoOverflow",
    "Clamps the day to the end of the target month.",
    28
);
overflow_variant!(
    add_years_with_overflow,
    add_unit_with_overflow,
    Year,
    true,
    "addYearsWithOverflow",
    "Carries the extra days into the following month.",
    1
);
overflow_variant!(
    sub_years_no_overflow,
    sub_unit_with_overflow,
    Year,
    false,
    "subYearsNoOverflow",
    "Clamps the day to the end of the target month.",
    28
);
overflow_variant!(
    sub_years_with_overflow,
    sub_unit_with_overflow,
    Year,
    true,
    "subYearsWithOverflow",
    "Carries the extra days into the following month.",
    1
);
overflow_variant!(
    add_decades_no_overflow,
    add_unit_with_overflow,
    Decade,
    false,
    "addDecadesNoOverflow",
    "Clamps the day to the end of the target month.",
    28
);
overflow_variant!(
    add_decades_with_overflow,
    add_unit_with_overflow,
    Decade,
    true,
    "addDecadesWithOverflow",
    "Carries the extra days into the following month.",
    1
);
overflow_variant!(
    sub_decades_no_overflow,
    sub_unit_with_overflow,
    Decade,
    false,
    "subDecadesNoOverflow",
    "Clamps the day to the end of the target month.",
    28
);
overflow_variant!(
    sub_decades_with_overflow,
    sub_unit_with_overflow,
    Decade,
    true,
    "subDecadesWithOverflow",
    "Carries the extra days into the following month.",
    1
);
overflow_variant!(
    add_centuries_no_overflow,
    add_unit_with_overflow,
    Century,
    false,
    "addCenturiesNoOverflow",
    "Clamps the day to the end of the target month.",
    29
);
overflow_variant!(
    add_centuries_with_overflow,
    add_unit_with_overflow,
    Century,
    true,
    "addCenturiesWithOverflow",
    "Carries the extra days into the following month.",
    29
);
overflow_variant!(
    sub_centuries_no_overflow,
    sub_unit_with_overflow,
    Century,
    false,
    "subCenturiesNoOverflow",
    "Clamps the day to the end of the target month.",
    29
);
overflow_variant!(
    sub_centuries_with_overflow,
    sub_unit_with_overflow,
    Century,
    true,
    "subCenturiesWithOverflow",
    "Carries the extra days into the following month.",
    29
);
overflow_variant!(
    add_millennia_no_overflow,
    add_unit_with_overflow,
    Millennium,
    false,
    "addMillenniaNoOverflow",
    "Clamps the day to the end of the target month.",
    29
);
overflow_variant!(
    add_millennia_with_overflow,
    add_unit_with_overflow,
    Millennium,
    true,
    "addMillenniaWithOverflow",
    "Carries the extra days into the following month.",
    29
);
overflow_variant!(
    sub_millennia_no_overflow,
    sub_unit_with_overflow,
    Millennium,
    false,
    "subMillenniaNoOverflow",
    "Clamps the day to the end of the target month.",
    29
);
overflow_variant!(
    sub_millennia_with_overflow,
    sub_unit_with_overflow,
    Millennium,
    true,
    "subMillenniaWithOverflow",
    "Carries the extra days into the following month.",
    29
);

fn shift_span(date: &ZonedDateTime, span: Span) -> Result<ZonedDateTime> {
    let months = i64::from(span.get_years()) * 12 + i64::from(span.get_months());
    let days = i64::from(span.get_weeks()) * 7 + i64::from(span.get_days());
    let date = if months == 0 && days == 0 {
        date.clone()
    } else {
        resolve_wall(date, on_date(months_from(date.date(), months, days)?, date.time()))?
    };
    let seconds =
        (i128::from(span.get_hours()) * 60 + i128::from(span.get_minutes())) * 60 + i128::from(span.get_seconds());
    let micros = seconds * i128::from(MICROS_PER_SECOND)
        + i128::from(span.get_milliseconds()) * 1_000
        + i128::from(span.get_microseconds())
        + i128::from(span.get_nanoseconds()) / 1_000;
    shift_micros(&date, i64::try_from(micros).map_err(|_| invalid_date())?)
}

/// Carbon's `add(DateInterval)`, taking a Jiff span. Applies calendar fields with overflow,
/// then clock fields as elapsed time. Nanoseconds below one microsecond are discarded.
///
/// ```
/// use jiff::{Span, civil::date};
/// use laravel_rust_format_core::carbon::add_span;
/// let span = Span::new().months(1).hours(2);
/// assert_eq!(add_span(date(2024, 1, 31), span).unwrap().datetime().to_string(), "2024-03-02T02:00:00");
/// ```
pub fn add_span(date: impl CarbonInput, span: Span) -> Result<ZonedDateTime> {
    shift_span(&date_input(date)?, span)
}

/// Carbon's `sub(DateInterval)`, taking a Jiff span. A negative span moves forward.
///
/// ```
/// use jiff::{Span, civil::date};
/// use laravel_rust_format_core::carbon::sub_span;
/// let span = Span::new().days(1).minutes(1);
/// assert_eq!(sub_span(date(2024, 1, 31), span).unwrap().datetime().to_string(), "2024-01-29T23:59:00");
/// ```
pub fn sub_span(date: impl CarbonInput, span: Span) -> Result<ZonedDateTime> {
    shift_span(&date_input(date)?, -span)
}
