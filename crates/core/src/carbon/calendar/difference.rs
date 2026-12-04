use super::*;
use CalendarUnit::*;

/// Optional arguments to Carbon's `diffIn*($date, $absolute, $utc)`.
///
/// The default preserves the sign. Carbon treats mismatched zone names as UTC for
/// days, weeks, months and quarters even when `utc` is false.
///
/// ```
/// use jiff::civil::date;
/// use laravel_rust_format_core::carbon::{DifferenceOptions, diff_in_days_with};
/// let options = DifferenceOptions::default().absolute(true);
/// assert_eq!(diff_in_days_with(date(2024, 1, 2), date(2024, 1, 1), options).unwrap(), 1.0);
/// ```
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct DifferenceOptions {
    absolute: bool,
    utc: bool,
}

impl DifferenceOptions {
    /// Sets Carbon's `$absolute` option. Signed differences are the default.
    ///
    /// ```
    /// use jiff::civil::date;
    /// use laravel_rust_format_core::carbon::{DifferenceOptions, diff_in_hours_with};
    /// let options = DifferenceOptions::default().absolute(true);
    /// assert_eq!(diff_in_hours_with(date(2024, 1, 2), date(2024, 1, 1), options).unwrap(), 24.0);
    /// ```
    pub const fn absolute(mut self, absolute: bool) -> Self {
        self.absolute = absolute;
        self
    }

    /// Sets Carbon's `$utc` option. Calendar differences use UTC wall time when enabled.
    ///
    /// ```
    /// use jiff::ZonedDateTime;
    /// use laravel_rust_format_core::carbon::{DifferenceOptions, diff_in_days_with};
    /// let a: ZonedDateTime = "2024-03-10T00:00-05:00[America/New_York]".parse().unwrap();
    /// let b: ZonedDateTime = "2024-03-11T00:00-04:00[America/New_York]".parse().unwrap();
    /// assert_eq!(diff_in_days_with(a, b, DifferenceOptions::default().utc(true)).unwrap(), 23.0 / 24.0);
    /// ```
    pub const fn utc(mut self, utc: bool) -> Self {
        self.utc = utc;
        self
    }
}

fn sign(negative: bool, options: DifferenceOptions) -> f64 {
    if negative && !options.absolute { -1.0 } else { 1.0 }
}

fn elapsed(a: &ZonedDateTime, b: &ZonedDateTime, unit: CalendarUnit, absolute: bool) -> f64 {
    // All Jiff timestamps fit in i64 microseconds. Carbon converts the exact integer
    // difference to float before performing any divisions.
    let delta = micros(b) - micros(a);
    let micros = if absolute { delta.abs() } else { delta } as f64;
    let millis = || micros / 1_000.0;
    let seconds = || millis() / 1_000.0;
    let minutes = || seconds() / 60.0;
    match unit {
        Microsecond => micros,
        Millisecond => millis(),
        Second => seconds(),
        Minute => minutes(),
        Hour => minutes() / 60.0,
        _ => unreachable!("only fixed-duration difference units"),
    }
}

fn days(start: &ZonedDateTime, end: &ZonedDateTime) -> Result<f64> {
    let count = date_distance(start.date(), end.date());
    if start == end {
        return Ok(0.0);
    }
    let lower = count - i64::from(start.time() > end.time() && count > 0);
    let first = arithmetic::shift_days(start, lower)?;
    let upper = lower + if first <= *end { 1 } else { -1 };
    let second = arithmetic::shift_days(start, upper)?;
    let width = elapsed(&first, &second, Microsecond, false);
    let fraction = elapsed(&first, end, Microsecond, false);
    Ok((lower as f64 * (width - fraction) + upper as f64 * fraction) / width)
}

fn month_difference_fields(date: &ZonedDateTime) -> (i64, i64, i64) {
    let year = i64::from(date.year());
    let month = i64::from(date.month());
    if year < 0 {
        // Carbon splits "Y-m-dHisu" on hyphens and takes the first three parts.
        // In a negative year the leading hyphen shifts those fields by one.
        return (0, -year, month);
    }
    let clock = i64::from(date.hour()) * 10_000 + i64::from(date.minute()) * 100 + i64::from(date.second());
    let day_time =
        (i64::from(date.day()) * 1_000_000 + clock) * MICROS_PER_SECOND + i64::from(date.subsec_nanosecond() / 1_000);
    (year, month, day_time)
}

fn months_or_years(start: &ZonedDateTime, end: &ZonedDateTime, unit: CalendarUnit) -> Result<f64> {
    let whole = if unit == Year {
        // PHP computes the native interval in the earlier operand's time zone.
        let local_end = end.with_time_zone(start.time_zone().clone());
        let delta = i64::from(local_end.year()) - i64::from(start.year());
        let tail = |d: &ZonedDateTime| (d.month(), d.day(), d.time());
        delta - i64::from(delta > 0 && tail(start) > tail(&local_end))
    } else {
        let (start_year, start_month, start_day) = month_difference_fields(start);
        let (end_year, end_month, end_day) = month_difference_fields(end);
        let delta = (end_year - start_year) * 12 + end_month - start_month;
        let adjustment = i64::from(delta > 0 && start_day > end_day) - i64::from(delta < 0 && start_day < end_day);
        (delta - adjustment).abs()
    };

    let lower = arithmetic::shift_unit(start, unit, whole.into(), true)?;
    if lower >= *end {
        return Ok(whole as f64);
    }
    let upper = arithmetic::shift_unit(start, unit, (whole + 1).into(), true)?;
    let distance_to_lower = calendar_diff(lower, end.clone(), Day, DifferenceOptions::default())?;
    let distance_to_upper = calendar_diff(end.clone(), upper, Day, DifferenceOptions::default())?;
    Ok(whole as f64 + distance_to_lower / (distance_to_upper + distance_to_lower))
}

fn calendar_diff(
    mut a: ZonedDateTime,
    mut b: ZonedDateTime,
    unit: CalendarUnit,
    options: DifferenceOptions,
) -> Result<f64> {
    if options.utc || (unit != Year && timezone_name(&a) != timezone_name(&b)) {
        a = a.with_time_zone(TimeZone::UTC);
        b = b.with_time_zone(TimeZone::UTC);
    }
    let negative = b < a;
    let (a, b) = if negative { (b, a) } else { (a, b) };
    let magnitude = match unit {
        Day => days(&a, &b)?,
        Week => days(&a, &b)? / 7.0,
        Month | Year => months_or_years(&a, &b, unit)?,
        Quarter => months_or_years(&a, &b, Month)? / 3.0,
        _ => unreachable!("only variable-duration difference units"),
    };
    Ok(sign(negative, options) * magnitude)
}

fn filtered_days(date: ZonedDateTime, other: ZonedDateTime, weekend: bool, options: DifferenceOptions) -> Result<i64> {
    // Carbon copies the first operand's clock fields onto the second operand before it
    // sorts the interval. The date range is half open and steps in the earlier zone.
    let other = resolve_wall(&other, on_date(other.date(), date.time()))?;
    let negative = other < date;
    let (mut current, end) = if negative { (other, date) } else { (date, other) };
    // Offset-only zones and UTC never skip a local day or clock time.
    if current.time_zone().iana_name().is_none() || current.time_zone() == &TimeZone::UTC {
        let local_end = end.with_time_zone(current.time_zone().clone());
        let days = date_distance(current.date(), local_end.date()) + i64::from(current.time() < local_end.time());
        let weekday = i64::from(current.weekday().to_monday_zero_offset());
        let full_weeks = days / 7;
        let weekends = full_weeks * 2 + (0..days % 7).filter(|offset| (weekday + offset) % 7 >= 5).count() as i64;
        let count = if weekend { weekends } else { days - weekends };
        return Ok(if negative && !options.absolute { -count } else { count });
    }
    let mut count = 0;
    while current < end {
        count += i64::from(comparison::weekend(current.weekday()) == weekend);
        current = arithmetic::shift_days(&current, 1)?;
    }
    Ok(if negative && !options.absolute { -count } else { count })
}

/// Carbon's `diffInUnit($unit, $date, $absolute, $utc)`. This generic form returns a
/// float even for the weekday and weekend-day counters. Unsupported units return an error.
///
/// ```
/// use jiff::civil::date;
/// use laravel_rust_format_core::carbon::{CalendarUnit, DifferenceOptions, diff_in_unit};
/// let options = DifferenceOptions::default();
/// assert_eq!(diff_in_unit(date(2024, 1, 1), date(2024, 1, 8), CalendarUnit::Week, options).unwrap(), 1.0);
/// ```
pub fn diff_in_unit(
    a: impl CarbonInput,
    b: impl CarbonInput,
    unit: CalendarUnit,
    options: DifferenceOptions,
) -> Result<f64> {
    let a = date_input(a)?;
    let b = date_input(b)?;
    match unit {
        Microsecond | Millisecond | Second | Minute | Hour => Ok(elapsed(&a, &b, unit, options.absolute)),
        Day | Week | Month | Quarter | Year => calendar_diff(a, b, unit, options),
        Weekday | WeekendDay => Ok(filtered_days(a, b, unit == WeekendDay, options)? as f64),
        _ => Err(Error::invalid_argument("Carbon cannot diff in this unit")),
    }
}

macro_rules! diff {
    ($name:ident, $with:ident, $php:literal, $note:literal, $result:literal, $ty:ty, $inner:expr, $unwrap:literal) => {
        #[doc = concat!("Carbon's `diffIn", $php, "($date)`. ", $note, "\n\n```\n",
            "use jiff::civil::date;\nuse laravel_rust_format_core::carbon::", stringify!($name), ";\n",
            "assert_eq!(", stringify!($name), "(date(2024, 1, 8), date(2024, 1, 1))", $unwrap, ", -", stringify!($result), ");\n```")]
        pub fn $name(a: impl CarbonInput, b: impl CarbonInput) -> $ty {
            $with(a, b, DifferenceOptions::default())
        }

        #[doc = concat!("Carbon's `diffIn", $php, "($date, $absolute)`, with the optional UTC mode for calendar units. ",
            $note, "\n\n```\n",
            "use jiff::civil::date;\nuse laravel_rust_format_core::carbon::{DifferenceOptions, ", stringify!($with), "};\n",
            "let options = DifferenceOptions::default().absolute(true);\n",
            "assert_eq!(", stringify!($with), "(date(2024, 1, 8), date(2024, 1, 1), options)", $unwrap, ", ", stringify!($result), ");\n```")]
        pub fn $with(a: impl CarbonInput, b: impl CarbonInput, options: DifferenceOptions) -> $ty {
            $inner(date_input(a)?, date_input(b)?, options)
        }
    };
}

macro_rules! elapsed_diff {
    ($unit:ident, $name:ident, $with:ident, $php:literal, $sample:literal) => {
        diff!(
            $name,
            $with,
            $php,
            "Uses elapsed time, including over DST transitions.",
            $sample,
            Result<f64>,
            |a, b, options: DifferenceOptions| Ok(elapsed(&a, &b, $unit, options.absolute)),
            ".unwrap()"
        );
    };
}
macro_rules! calendar_difference {
    ($unit:ident, $name:ident, $with:ident, $php:literal, $sample:literal) => {
        diff!(
            $name,
            $with,
            $php,
            "Interpolates fractional calendar units.",
            $sample,
            Result<f64>,
            |a, b, options| calendar_diff(a, b, $unit, options),
            ".unwrap()"
        );
    };
}

elapsed_diff!(
    Microsecond,
    diff_in_microseconds,
    diff_in_microseconds_with,
    "Microseconds",
    604800000000.0
);
elapsed_diff!(
    Millisecond,
    diff_in_milliseconds,
    diff_in_milliseconds_with,
    "Milliseconds",
    604800000.0
);
elapsed_diff!(Second, diff_in_seconds, diff_in_seconds_with, "Seconds", 604800.0);
elapsed_diff!(Minute, diff_in_minutes, diff_in_minutes_with, "Minutes", 10080.0);
elapsed_diff!(Hour, diff_in_hours, diff_in_hours_with, "Hours", 168.0);
calendar_difference!(Day, diff_in_days, diff_in_days_with, "Days", 7.0);
calendar_difference!(Week, diff_in_weeks, diff_in_weeks_with, "Weeks", 1.0);
calendar_difference!(
    Month,
    diff_in_months,
    diff_in_months_with,
    "Months",
    0.22580645161290322
);
calendar_difference!(
    Quarter,
    diff_in_quarters,
    diff_in_quarters_with,
    "Quarters",
    0.07526881720430108
);
calendar_difference!(Year, diff_in_years, diff_in_years_with, "Years", 0.01912568306010929);

diff!(
    diff_in_weekdays,
    diff_in_weekdays_with,
    "Weekdays",
    "Counts weekdays from the earlier endpoint, excluding the later endpoint.",
    5,
    Result<i64>,
    |a, b, opt| filtered_days(a, b, false, opt),
    ".unwrap()"
);
diff!(
    diff_in_weekend_days,
    diff_in_weekend_days_with,
    "WeekendDays",
    "Counts weekend days from the earlier endpoint, excluding the later endpoint.",
    2,
    Result<i64>,
    |a, b, opt| filtered_days(a, b, true, opt),
    ".unwrap()"
);
