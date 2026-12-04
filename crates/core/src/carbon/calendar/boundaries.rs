use super::*;
use CalendarUnit::*;
use jiff::civil::Weekday;

pub(super) fn quarter_start_month(month: i8) -> i8 {
    (month - 1) / 3 * 3 + 1
}

fn boundary_day(date: &ZonedDateTime, unit: CalendarUnit, end: bool) -> Result<Date> {
    let year = i64::from(date.year());
    let month = i64::from(date.month());
    let (year, month) = match unit {
        Month => (year, month),
        Quarter => (
            year,
            i64::from(quarter_start_month(date.month())) + if end { 2 } else { 0 },
        ),
        Year => (year, if end { 12 } else { 1 }),
        Decade | Century | Millennium => {
            let width = match unit {
                Decade => 10,
                Century => 100,
                _ => 1_000,
            };
            let first = if unit == Decade {
                year - year % width
            } else {
                year - (year - 1) % width
            };
            if end { (first + width - 1, 12) } else { (first, 1) }
        }
        _ => return Ok(date.date()),
    };
    let first = normalize_date(year, month, 1)?;
    Ok(if end { first.last_of_month() } else { first })
}

fn week_boundary(date: &ZonedDateTime, weekday: Weekday, end: bool) -> Result<ZonedDateTime> {
    let difference = i64::from(weekday.to_monday_zero_offset() - date.weekday().to_monday_zero_offset());
    let step = if end {
        difference.rem_euclid(7)
    } else {
        -(-difference).rem_euclid(7)
    };
    let shifted = arithmetic::shift_days(date, step)?;
    boundary(&shifted, Day, end)
}

fn boundary(date: &ZonedDateTime, unit: CalendarUnit, end: bool) -> Result<ZonedDateTime> {
    if unit == Week {
        let weekday = if end { Weekday::Sunday } else { Weekday::Monday };
        return week_boundary(date, weekday, end);
    }
    if matches!(unit, Microsecond | Weekday | WeekendDay) {
        return Err(Error::invalid_argument("Carbon has no boundary for this unit"));
    }
    let clock = date.time();
    let nanos = if end { 999_999_000 } else { 0 };
    let time = match unit {
        Millisecond => Time::new(
            clock.hour(),
            clock.minute(),
            clock.second(),
            i32::from(clock.millisecond()) * 1_000_000 + if end { 999_000 } else { 0 },
        ),
        Second => Time::new(clock.hour(), clock.minute(), clock.second(), nanos),
        Minute => Time::new(clock.hour(), clock.minute(), if end { 59 } else { 0 }, nanos),
        Hour => Time::new(clock.hour(), if end { 59 } else { 0 }, if end { 59 } else { 0 }, nanos),
        _ if end => Time::new(23, 59, 59, nanos),
        _ => Ok(Time::MIN),
    }
    .map_err(jiff_error)?;
    let target = boundary_day(date, unit, end)?;
    let source = if target == date.date() {
        date.clone()
    } else {
        resolve_wall(date, on_date(target, clock))?
    };
    resolve_wall(&source, on_date(source.date(), time))
}

/// Carbon's `startOf($unit)`. Weeks start on Monday by default.
///
/// ```
/// use jiff::civil::date;
/// use laravel_rust_format_core::carbon::{CalendarUnit, start_of_unit};
/// assert_eq!(start_of_unit(date(2024, 5, 12), CalendarUnit::Quarter).unwrap().date(), date(2024, 4, 1));
/// ```
pub fn start_of_unit(date: impl CarbonInput, unit: CalendarUnit) -> Result<ZonedDateTime> {
    boundary(&date_input(date)?, unit, false)
}

/// Carbon's `endOf($unit)`. The end of a day or larger unit is at microsecond precision.
///
/// ```
/// use jiff::civil::date;
/// use laravel_rust_format_core::carbon::{CalendarUnit, end_of_unit};
/// assert_eq!(end_of_unit(date(2024, 5, 12), CalendarUnit::Quarter).unwrap().datetime().to_string(), "2024-06-30T23:59:59.999999");
/// ```
pub fn end_of_unit(date: impl CarbonInput, unit: CalendarUnit) -> Result<ZonedDateTime> {
    boundary(&date_input(date)?, unit, true)
}

/// Carbon's `startOfWeek($weekStartsAt)`, with an explicit first weekday.
///
/// ```
/// use jiff::civil::{Weekday, date};
/// use laravel_rust_format_core::carbon::start_of_week_on;
/// assert_eq!(start_of_week_on(date(2024, 5, 15), Weekday::Sunday).unwrap().date(), date(2024, 5, 12));
/// ```
pub fn start_of_week_on(date: impl CarbonInput, weekday: Weekday) -> Result<ZonedDateTime> {
    week_boundary(&date_input(date)?, weekday, false)
}

/// Carbon's `endOfWeek($weekEndsAt)`, with an explicit last weekday.
///
/// ```
/// use jiff::civil::{Weekday, date};
/// use laravel_rust_format_core::carbon::end_of_week_on;
/// assert_eq!(end_of_week_on(date(2024, 5, 15), Weekday::Saturday).unwrap().date(), date(2024, 5, 18));
/// ```
pub fn end_of_week_on(date: impl CarbonInput, weekday: Weekday) -> Result<ZonedDateTime> {
    week_boundary(&date_input(date)?, weekday, true)
}

macro_rules! boundaries {
    ($unit:ident, $php:literal, $start:ident, $end:ident, $note:literal, $first:literal, $last:literal) => {
        #[doc = concat!("Carbon's `startOf", $php, "()`. ", $note, "\n\n```\n",
            "use jiff::civil::date;\nuse laravel_rust_format_core::carbon::", stringify!($start), ";\n",
            "assert_eq!(", stringify!($start), "(date(2024, 5, 15)).unwrap().datetime().to_string(), \"", $first, "\");\n```")]
        pub fn $start(date: impl CarbonInput) -> Result<ZonedDateTime> { start_of_unit(date, $unit) }
        #[doc = concat!("Carbon's `endOf", $php, "()`. ", $note, "\n\n```\n",
            "use jiff::civil::date;\nuse laravel_rust_format_core::carbon::", stringify!($end), ";\n",
            "assert_eq!(", stringify!($end), "(date(2024, 5, 15)).unwrap().datetime().to_string(), \"", $last, "\");\n```")]
        pub fn $end(date: impl CarbonInput) -> Result<ZonedDateTime> { end_of_unit(date, $unit) }
    };
}
boundaries!(
    Millisecond,
    "Millisecond",
    start_of_millisecond,
    end_of_millisecond,
    "Uses the local clock.",
    "2024-05-15T00:00:00",
    "2024-05-15T00:00:00.000999"
);
boundaries!(
    Second,
    "Second",
    start_of_second,
    end_of_second,
    "Uses the local clock.",
    "2024-05-15T00:00:00",
    "2024-05-15T00:00:00.999999"
);
boundaries!(
    Minute,
    "Minute",
    start_of_minute,
    end_of_minute,
    "Uses the local clock.",
    "2024-05-15T00:00:00",
    "2024-05-15T00:00:59.999999"
);
boundaries!(
    Hour,
    "Hour",
    start_of_hour,
    end_of_hour,
    "Uses the local clock.",
    "2024-05-15T00:00:00",
    "2024-05-15T00:59:59.999999"
);
boundaries!(
    Day,
    "Day",
    start_of_day,
    end_of_day,
    "Uses the local clock.",
    "2024-05-15T00:00:00",
    "2024-05-15T23:59:59.999999"
);
boundaries!(
    Week,
    "Week",
    start_of_week,
    end_of_week,
    "Weeks run Monday through Sunday.",
    "2024-05-13T00:00:00",
    "2024-05-19T23:59:59.999999"
);
boundaries!(
    Month,
    "Month",
    start_of_month,
    end_of_month,
    "Uses the Gregorian calendar.",
    "2024-05-01T00:00:00",
    "2024-05-31T23:59:59.999999"
);
boundaries!(
    Quarter,
    "Quarter",
    start_of_quarter,
    end_of_quarter,
    "Quarters start in January, April, July and October.",
    "2024-04-01T00:00:00",
    "2024-06-30T23:59:59.999999"
);
boundaries!(
    Year,
    "Year",
    start_of_year,
    end_of_year,
    "Uses the Gregorian calendar year.",
    "2024-01-01T00:00:00",
    "2024-12-31T23:59:59.999999"
);
boundaries!(
    Decade,
    "Decade",
    start_of_decade,
    end_of_decade,
    "The 2020s begin in 2020.",
    "2020-01-01T00:00:00",
    "2029-12-31T23:59:59.999999"
);
boundaries!(
    Century,
    "Century",
    start_of_century,
    end_of_century,
    "The 21st century begins in 2001.",
    "2001-01-01T00:00:00",
    "2100-12-31T23:59:59.999999"
);
boundaries!(
    Millennium,
    "Millennium",
    start_of_millennium,
    end_of_millennium,
    "The third millennium begins in 2001.",
    "2001-01-01T00:00:00",
    "3000-12-31T23:59:59.999999"
);

fn weekday_delta(date: Date, weekday: Weekday, end: bool) -> i64 {
    let step = i64::from(weekday.to_monday_zero_offset() - date.weekday().to_monday_zero_offset());
    if end {
        -(-step).rem_euclid(7)
    } else {
        step.rem_euclid(7)
    }
}

fn move_to_weekday(date: &ZonedDateTime, weekday: Weekday, previous: bool) -> Result<ZonedDateTime> {
    let step = weekday_delta(date.date(), weekday, previous);
    let step = if step != 0 {
        step
    } else if previous {
        -7
    } else {
        7
    };
    resolve_wall(date, on_date(add_date_days(date.date(), step)?, Time::MIN))
}

/// Carbon's `next($weekday)`. The result is at local midnight, strictly after the input day.
///
/// ```
/// use jiff::civil::{Weekday, date};
/// use laravel_rust_format_core::carbon::next;
/// assert_eq!(next(date(2024, 5, 13), Weekday::Monday).unwrap().date(), date(2024, 5, 20));
/// ```
pub fn next(date: impl CarbonInput, weekday: Weekday) -> Result<ZonedDateTime> {
    move_to_weekday(&date_input(date)?, weekday, false)
}

/// Carbon's `previous($weekday)`. The result is at local midnight, strictly before the input day.
///
/// ```
/// use jiff::civil::{Weekday, date};
/// use laravel_rust_format_core::carbon::previous;
/// assert_eq!(previous(date(2024, 5, 13), Weekday::Monday).unwrap().date(), date(2024, 5, 6));
/// ```
pub fn previous(date: impl CarbonInput, weekday: Weekday) -> Result<ZonedDateTime> {
    move_to_weekday(&date_input(date)?, weekday, true)
}

fn occurrence(date: &ZonedDateTime, unit: CalendarUnit, day: Option<Weekday>, end: bool) -> Result<ZonedDateTime> {
    let target = boundary_day(date, unit, end)?;
    let target = if let Some(day) = day {
        add_date_days(target, weekday_delta(target, day, end))?
    } else {
        target
    };
    resolve_wall(date, on_date(target, Time::MIN))
}

fn nth_occurrence(
    date: &ZonedDateTime,
    unit: CalendarUnit,
    nth: i64,
    weekday: Weekday,
) -> Result<Option<ZonedDateTime>> {
    if !(-53..=53).contains(&nth) {
        return Ok(None);
    }
    let first = boundary_day(date, unit, false)?;
    let last = boundary_day(date, unit, true)?;
    let offset = if nth < 0 {
        let back = weekday_delta(first, weekday, true);
        let back = if back == 0 { -7 } else { back };
        back + (nth + 1) * 7
    } else {
        weekday_delta(first, weekday, false) + (nth.max(1) - 1) * 7
    };
    if offset > date_distance(first, last) {
        return Ok(None);
    }
    let target = add_date_days(first, offset)?;
    // Carbon checks the upper month and the year for quarters, so a negative
    // occurrence can land before the quarter as long as it stays in the year.
    if target.year() != first.year() || (unit == Month && target.month() != first.month()) {
        return Ok(None);
    }
    let local = on_date(target, Time::MIN);
    Ok(Some(resolve_wall(date, local)?))
}

macro_rules! occurrences {
    ($unit:ident, $php:literal, $first:ident, $last:ident, $nth:ident, $a:literal, $b:literal, $n:literal) => {
        #[doc = concat!("Carbon's `firstOf", $php, "($weekday)`. `None` selects the first calendar day. The result is at midnight.\n\n```\n",
            "use jiff::civil::date;\nuse laravel_rust_format_core::carbon::", stringify!($first), ";\n",
            "assert_eq!(", stringify!($first), "(date(2024, 5, 15), None).unwrap().date().to_string(), \"", $a, "\");\n```")]
        pub fn $first(date: impl CarbonInput, weekday: Option<Weekday>) -> Result<ZonedDateTime> {
            occurrence(&date_input(date)?, $unit, weekday, false)
        }
        #[doc = concat!("Carbon's `lastOf", $php, "($weekday)`. `None` selects the last calendar day. The result is at midnight.\n\n```\n",
            "use jiff::civil::date;\nuse laravel_rust_format_core::carbon::", stringify!($last), ";\n",
            "assert_eq!(", stringify!($last), "(date(2024, 5, 15), None).unwrap().date().to_string(), \"", $b, "\");\n```")]
        pub fn $last(date: impl CarbonInput, weekday: Option<Weekday>) -> Result<ZonedDateTime> {
            occurrence(&date_input(date)?, $unit, weekday, true)
        }
        #[doc = concat!("Carbon's `nthOf", $php, "($nth, $weekday)`. Returns `None` where Carbon returns false. Both 0 and 1 select the first occurrence.\n\n```\n",
            "use jiff::civil::{Weekday, date};\nuse laravel_rust_format_core::carbon::", stringify!($nth), ";\n",
            "assert_eq!(", stringify!($nth), "(date(2024, 5, 15), 2, Weekday::Monday).unwrap().unwrap().date().to_string(), \"", $n, "\");\n```")]
        pub fn $nth(date: impl CarbonInput, nth: i64, weekday: Weekday) -> Result<Option<ZonedDateTime>> {
            nth_occurrence(&date_input(date)?, $unit, nth, weekday)
        }
    };
}
occurrences!(
    Month,
    "Month",
    first_of_month,
    last_of_month,
    nth_of_month,
    "2024-05-01",
    "2024-05-31",
    "2024-05-13"
);
occurrences!(
    Quarter,
    "Quarter",
    first_of_quarter,
    last_of_quarter,
    nth_of_quarter,
    "2024-04-01",
    "2024-06-30",
    "2024-04-08"
);
occurrences!(
    Year,
    "Year",
    first_of_year,
    last_of_year,
    nth_of_year,
    "2024-01-01",
    "2024-12-31",
    "2024-01-08"
);
