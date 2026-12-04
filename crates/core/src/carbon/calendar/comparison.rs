use super::*;
use CalendarUnit::*;
use jiff::civil::Weekday;

macro_rules! instant_predicate {
    ($name:ident, $php:literal, $op:tt, $result:literal) => {
        #[doc = concat!("Carbon's `", $php, "()`. Compares instants at microsecond precision, regardless of zone.\n\n```\n",
            "use jiff::civil::date;\nuse laravel_rust_format_core::carbon::", stringify!($name), ";\n",
            "assert_eq!(", stringify!($name), "(date(2024, 1, 1), date(2024, 1, 2)).unwrap(), ", stringify!($result), ");\n```")]
        pub fn $name(a: impl CarbonInput, b: impl CarbonInput) -> Result<bool> {
            Ok(date_input(a)?.timestamp() $op date_input(b)?.timestamp())
        }
    };
}
instant_predicate!(eq, "eq", ==, false);
instant_predicate!(ne, "ne", !=, true);
instant_predicate!(gt, "gt", >, false);
instant_predicate!(gte, "gte", >=, false);
instant_predicate!(lt, "lt", <, true);
instant_predicate!(lte, "lte", <=, true);
instant_predicate!(is_past, "isPast", <, true);
instant_predicate!(is_future, "isFuture", >, false);
instant_predicate!(is_now_or_past, "isNowOrPast", <=, true);
instant_predicate!(is_now_or_future, "isNowOrFuture", >=, false);

/// Carbon's `between($a, $b, $equal)`. Bounds can be supplied in either order.
///
/// ```
/// use jiff::civil::date;
/// use laravel_rust_format_core::carbon::between;
/// assert!(between(date(2024, 1, 1), date(2024, 1, 3), date(2024, 1, 1), true).unwrap());
/// ```
pub fn between(date: impl CarbonInput, a: impl CarbonInput, b: impl CarbonInput, inclusive: bool) -> Result<bool> {
    let (date, a, b) = (
        date_input(date)?.timestamp(),
        date_input(a)?.timestamp(),
        date_input(b)?.timestamp(),
    );
    let (lower, upper) = if a <= b { (a, b) } else { (b, a) };
    Ok(if inclusive {
        lower <= date && date <= upper
    } else {
        lower < date && date < upper
    })
}

/// Carbon's `betweenIncluded($a, $b)`. Both endpoints are included.
///
/// ```
/// use jiff::civil::date;
/// use laravel_rust_format_core::carbon::between_included;
/// assert!(between_included(date(2024, 1, 1), date(2024, 1, 3), date(2024, 1, 1)).unwrap());
/// ```
pub fn between_included(date: impl CarbonInput, a: impl CarbonInput, b: impl CarbonInput) -> Result<bool> {
    between(date, a, b, true)
}

/// Carbon's `betweenExcluded($a, $b)`. Both endpoints are excluded.
///
/// ```
/// use jiff::civil::date;
/// use laravel_rust_format_core::carbon::between_excluded;
/// assert!(!between_excluded(date(2024, 1, 1), date(2024, 1, 3), date(2024, 1, 1)).unwrap());
/// ```
pub fn between_excluded(date: impl CarbonInput, a: impl CarbonInput, b: impl CarbonInput) -> Result<bool> {
    between(date, a, b, false)
}

pub(super) fn weekend(day: Weekday) -> bool {
    matches!(day, Weekday::Saturday | Weekday::Sunday)
}

fn same(a: &ZonedDateTime, b: &ZonedDateTime, unit: CalendarUnit) -> bool {
    let date = || a.date() == b.date();
    let month = || a.month() == b.month();
    let year = || a.year() == b.year();
    let hour = || date() && a.hour() == b.hour();
    let minute = || hour() && a.minute() == b.minute();
    let second = || minute() && a.second() == b.second();
    match unit {
        Microsecond => a.datetime() == b.datetime(),
        Millisecond => second() && a.millisecond() == b.millisecond(),
        Second => second(),
        Minute => minute(),
        Hour => hour(),
        Day => date(),
        Week => {
            let a = a.date().iso_week_date();
            let b = b.date().iso_week_date();
            a.week() == b.week() && a.year() == b.year()
        }
        Month => month() && year(),
        Quarter => properties::quarter_of(a.month()) == properties::quarter_of(b.month()) && year(),
        Year => year(),
        Decade => properties::ordinal(a.year(), 10, false) == properties::ordinal(b.year(), 10, false),
        Century => properties::ordinal(a.year(), 100, true) == properties::ordinal(b.year(), 100, true),
        Millennium => properties::ordinal(a.year(), 1000, true) == properties::ordinal(b.year(), 1000, true),
        Weekday | WeekendDay => unreachable!("Carbon does not compare these units"),
    }
}

/// Carbon's `isSameUnit($unit, $date)`. Each operand keeps its own wall clock.
/// An ISO week matches by week number and week year. Unsupported units return an error.
///
/// ```
/// use jiff::civil::date;
/// use laravel_rust_format_core::carbon::{CalendarUnit, is_same_unit};
/// assert!(is_same_unit(date(2020, 12, 31), date(2021, 1, 1), CalendarUnit::Week).unwrap());
/// ```
pub fn is_same_unit(a: impl CarbonInput, b: impl CarbonInput, unit: CalendarUnit) -> Result<bool> {
    if matches!(unit, Weekday | WeekendDay) {
        return Err(Error::invalid_argument("Carbon cannot compare this unit"));
    }
    Ok(same(&date_input(a)?, &date_input(b)?, unit))
}

macro_rules! same_unit {
    ($unit:ident, $name:ident, $php:literal, $result:literal) => {
        #[doc = concat!("Carbon's `isSame", $php, "()`. Compares the local fields in each operand's own zone.\n\n```\n",
            "use jiff::civil::date;\nuse laravel_rust_format_core::carbon::", stringify!($name), ";\n",
            "assert_eq!(", stringify!($name), "(date(2024, 5, 15), date(2024, 5, 16)).unwrap(), ", stringify!($result), ");\n```")]
        pub fn $name(a: impl CarbonInput, b: impl CarbonInput) -> Result<bool> {
            Ok(same(&date_input(a)?, &date_input(b)?, $unit))
        }
    };
}
same_unit!(Microsecond, is_same_microsecond, "Microsecond", false);
same_unit!(Millisecond, is_same_millisecond, "Millisecond", false);
same_unit!(Second, is_same_second, "Second", false);
same_unit!(Minute, is_same_minute, "Minute", false);
same_unit!(Hour, is_same_hour, "Hour", false);
same_unit!(Day, is_same_day, "Day", false);
same_unit!(Week, is_same_week, "Week", true);
same_unit!(Month, is_same_month, "Month", true);
same_unit!(Quarter, is_same_quarter, "Quarter", true);
same_unit!(Year, is_same_year, "Year", true);
same_unit!(Decade, is_same_decade, "Decade", true);
same_unit!(Century, is_same_century, "Century", true);
same_unit!(Millennium, is_same_millennium, "Millennium", true);

/// Carbon's `isSameMonth($date, $ofSameYear)`. Pass false to compare month numbers alone.
///
/// ```
/// use jiff::civil::date;
/// use laravel_rust_format_core::carbon::is_same_month_with_year;
/// assert!(is_same_month_with_year(date(2024, 5, 1), date(2020, 5, 2), false).unwrap());
/// ```
pub fn is_same_month_with_year(a: impl CarbonInput, b: impl CarbonInput, of_same_year: bool) -> Result<bool> {
    let (a, b) = (date_input(a)?, date_input(b)?);
    Ok(a.month() == b.month() && (!of_same_year || a.year() == b.year()))
}

/// Carbon's `isSameQuarter($date, $ofSameYear)`. Pass false to compare quarter numbers alone.
///
/// ```
/// use jiff::civil::date;
/// use laravel_rust_format_core::carbon::is_same_quarter_with_year;
/// assert!(is_same_quarter_with_year(date(2024, 5, 1), date(2020, 6, 2), false).unwrap());
/// ```
pub fn is_same_quarter_with_year(a: impl CarbonInput, b: impl CarbonInput, of_same_year: bool) -> Result<bool> {
    let (a, b) = (date_input(a)?, date_input(b)?);
    Ok(properties::quarter_of(a.month()) == properties::quarter_of(b.month())
        && (!of_same_year || a.year() == b.year()))
}

macro_rules! predicate {
    ($name:ident, $php:literal, $note:literal, $test:expr, $value:literal) => {
        #[doc = concat!("Carbon's `", $php, "()`. ", $note, "\n\n```\n",
                            "use jiff::civil::date;\nuse laravel_rust_format_core::carbon::", stringify!($name), ";\n",
                            "assert_eq!(", stringify!($name), "(date(2020, 12, 31)).unwrap(), ", stringify!($value), ");\n```")]
        pub fn $name(date: impl CarbonInput) -> Result<bool> {
            Ok($test(date_input(date)?))
        }
    };
}

predicate!(
    is_weekday,
    "isWeekday",
    "Uses the Monday–Friday workweek.",
    |date: ZonedDateTime| !weekend(date.weekday()),
    true
);
predicate!(
    is_weekend,
    "isWeekend",
    "Uses Saturday and Sunday.",
    |date: ZonedDateTime| weekend(date.weekday()),
    false
);
predicate!(
    is_monday,
    "isMonday",
    "Checks the local day of week.",
    |date: ZonedDateTime| date.weekday() == Weekday::Monday,
    false
);
predicate!(
    is_tuesday,
    "isTuesday",
    "Checks the local day of week.",
    |date: ZonedDateTime| date.weekday() == Weekday::Tuesday,
    false
);
predicate!(
    is_wednesday,
    "isWednesday",
    "Checks the local day of week.",
    |date: ZonedDateTime| date.weekday() == Weekday::Wednesday,
    false
);
predicate!(
    is_thursday,
    "isThursday",
    "Checks the local day of week.",
    |date: ZonedDateTime| date.weekday() == Weekday::Thursday,
    true
);
predicate!(
    is_friday,
    "isFriday",
    "Checks the local day of week.",
    |date: ZonedDateTime| date.weekday() == Weekday::Friday,
    false
);
predicate!(
    is_saturday,
    "isSaturday",
    "Checks the local day of week.",
    |date: ZonedDateTime| date.weekday() == Weekday::Saturday,
    false
);
predicate!(
    is_sunday,
    "isSunday",
    "Checks the local day of week.",
    |date: ZonedDateTime| date.weekday() == Weekday::Sunday,
    false
);
predicate!(
    is_leap_year,
    "isLeapYear",
    "Uses Gregorian leap-year rules.",
    |date: ZonedDateTime| date.in_leap_year(),
    true
);
predicate!(
    is_long_year,
    "isLongYear",
    "Checks for 53 ISO weeks in the Gregorian year of the input.",
    |date: ZonedDateTime| Date::new(date.year(), 12, 28)
        .expect("December 28 of same year")
        .iso_week_date()
        .in_long_year(),
    true
);
predicate!(
    is_long_iso_year,
    "isLongIsoYear",
    "Checks for 53 weeks in the input's ISO week year.",
    |date: ZonedDateTime| date.date().iso_week_date().in_long_year(),
    true
);
predicate!(
    is_last_of_month,
    "isLastOfMonth",
    "Checks the local date regardless of its time.",
    |date: ZonedDateTime| date.day() == date.days_in_month(),
    true
);
predicate!(
    is_start_of_day,
    "isStartOfDay",
    "Accepts any microsecond in the first second.",
    |date: ZonedDateTime| start_of_day_matches(date.time(), false),
    true
);
predicate!(
    is_end_of_day,
    "isEndOfDay",
    "Accepts any microsecond in the final second.",
    |date: ZonedDateTime| end_of_day_matches(date.time(), false),
    false
);

/// Carbon's `isBirthday($date)`. Compares local month and day and ignores the years.
///
/// ```
/// use jiff::civil::date;
/// use laravel_rust_format_core::carbon::is_birthday;
/// assert!(is_birthday(date(2000, 2, 29), date(2024, 2, 29)).unwrap());
/// ```
pub fn is_birthday(a: impl CarbonInput, b: impl CarbonInput) -> Result<bool> {
    let (a, b) = (date_input(a)?, date_input(b)?);
    Ok((a.month(), a.day()) == (b.month(), b.day()))
}

/// Carbon's `isStartOfDay($checkMicroseconds)`. True at precisely midnight when strict.
///
/// ```
/// use jiff::civil::datetime;
/// use laravel_rust_format_core::carbon::is_start_of_day_with_precision;
/// assert!(!is_start_of_day_with_precision(datetime(2024, 1, 1, 0, 0, 0, 1_000), true).unwrap());
/// ```
pub fn is_start_of_day_with_precision(date: impl CarbonInput, check_microseconds: bool) -> Result<bool> {
    let time = date_input(date)?.time();
    Ok(start_of_day_matches(time, check_microseconds))
}

/// Carbon's `isEndOfDay($checkMicroseconds)`. Strict mode requires `23:59:59.999999`.
///
/// ```
/// use jiff::civil::datetime;
/// use laravel_rust_format_core::carbon::is_end_of_day_with_precision;
/// assert!(is_end_of_day_with_precision(datetime(2024, 1, 1, 23, 59, 59, 999_999_000), true).unwrap());
/// ```
pub fn is_end_of_day_with_precision(date: impl CarbonInput, check_microseconds: bool) -> Result<bool> {
    let time = date_input(date)?.time();
    Ok(end_of_day_matches(time, check_microseconds))
}

fn start_of_day_matches(time: Time, check_microseconds: bool) -> bool {
    (time.hour(), time.minute(), time.second()) == (0, 0, 0) && (!check_microseconds || time.subsec_nanosecond() == 0)
}

fn end_of_day_matches(time: Time, check_microseconds: bool) -> bool {
    (time.hour(), time.minute(), time.second()) == (23, 59, 59)
        && (!check_microseconds || time.subsec_nanosecond() == 999_999_000)
}

/// Carbon's `isStartOfDay(interval: ...)`. The upper edge of the interval is excluded.
///
/// ```
/// use jiff::{Span, civil::datetime};
/// use laravel_rust_format_core::carbon::is_start_of_day_with_interval;
/// assert!(is_start_of_day_with_interval(datetime(2024, 1, 1, 0, 14, 59, 0), Span::new().minutes(15)).unwrap());
/// ```
pub fn is_start_of_day_with_interval(date: impl CarbonInput, interval: Span) -> Result<bool> {
    let date = date_input(date)?;
    let maximum = add_span(start_of_day(&date)?, interval)?;
    Ok(date.datetime() < maximum.datetime())
}

/// Carbon's `isEndOfDay(interval: ...)`. The lower edge of the interval is excluded.
///
/// ```
/// use jiff::{Span, civil::datetime};
/// use laravel_rust_format_core::carbon::is_end_of_day_with_interval;
/// assert!(is_end_of_day_with_interval(datetime(2024, 1, 1, 23, 45, 0, 0), Span::new().minutes(15)).unwrap());
/// ```
pub fn is_end_of_day_with_interval(date: impl CarbonInput, interval: Span) -> Result<bool> {
    let date = date_input(date)?;
    let minimum = sub_span(end_of_day(&date)?, interval)?;
    Ok(date.datetime() > minimum.datetime())
}

fn relative(date: ZonedDateTime, now: ZonedDateTime, unit: CalendarUnit, shift: i64) -> Result<bool> {
    let now = now.with_time_zone(date.time_zone().clone());
    let shifted = arithmetic::shift_unit(&date, unit, shift.into(), false)?;
    is_same_unit(shifted, now, unit)
}

/// Carbon's `isCurrentUnit($unit)`. Interprets `now` in the receiver's zone.
///
/// ```
/// use jiff::civil::date;
/// use laravel_rust_format_core::carbon::{CalendarUnit, is_current_unit};
/// assert!(is_current_unit(date(2024, 1, 1), date(2024, 1, 30), CalendarUnit::Month).unwrap());
/// ```
pub fn is_current_unit(date: impl CarbonInput, now: impl CarbonInput, unit: CalendarUnit) -> Result<bool> {
    relative(date_input(date)?, date_input(now)?, unit, 0)
}

/// Carbon's `isNextYear()` and other `isNext*` calls. Carbon subtracts one unit
/// from the input, without month overflow, before comparing it with `now`.
///
/// ```
/// use jiff::civil::date;
/// use laravel_rust_format_core::carbon::{CalendarUnit, is_next_unit};
/// assert!(is_next_unit(date(2024, 3, 31), date(2024, 2, 15), CalendarUnit::Month).unwrap());
/// ```
pub fn is_next_unit(date: impl CarbonInput, now: impl CarbonInput, unit: CalendarUnit) -> Result<bool> {
    relative(date_input(date)?, date_input(now)?, unit, -1)
}

/// Carbon's `isLastYear()` and other `isLast*` calls. Carbon adds one unit
/// to the input, without month overflow, before comparing it with `now`.
///
/// ```
/// use jiff::civil::date;
/// use laravel_rust_format_core::carbon::{CalendarUnit, is_last_unit};
/// assert!(is_last_unit(date(2024, 2, 29), date(2024, 3, 15), CalendarUnit::Month).unwrap());
/// ```
pub fn is_last_unit(date: impl CarbonInput, now: impl CarbonInput, unit: CalendarUnit) -> Result<bool> {
    relative(date_input(date)?, date_input(now)?, unit, 1)
}

macro_rules! relative_unit {
    ($unit:ident, $php:literal, $current:ident, $next:ident, $last:ident) => {
        #[doc = concat!("Carbon's `isCurrent", $php, "()`. Takes an explicit reference instant.\n\n```\n",
            "use jiff::civil::date;\nuse laravel_rust_format_core::carbon::", stringify!($current), ";\n",
            "assert!(", stringify!($current), "(date(2024, 1, 1), date(2024, 1, 1)).unwrap());\n```")]
        pub fn $current(date: impl CarbonInput, now: impl CarbonInput) -> Result<bool> {
            let date = date_input(date)?;
            let now = date_input(now)?.with_time_zone(date.time_zone().clone());
            Ok(same(&date, &now, $unit))
        }
        #[doc = concat!("Carbon's `isNext", $php, "()`. Takes an explicit reference instant.\n\n```\n",
            "use jiff::civil::date;\nuse laravel_rust_format_core::carbon::{", stringify!($next), ", CalendarUnit, add_unit};\n",
            "let now = date(2024, 1, 1);\nlet next = add_unit(now, CalendarUnit::", stringify!($unit), ", 1).unwrap();\n",
            "assert!(", stringify!($next), "(next, now).unwrap());\n```")]
        pub fn $next(date: impl CarbonInput, now: impl CarbonInput) -> Result<bool> {
            is_next_unit(date, now, $unit)
        }
        #[doc = concat!("Carbon's `isLast", $php, "()`. Takes an explicit reference instant.\n\n```\n",
            "use jiff::civil::date;\nuse laravel_rust_format_core::carbon::{", stringify!($last), ", CalendarUnit, sub_unit};\n",
            "let now = date(2024, 1, 1);\nlet last = sub_unit(now, CalendarUnit::", stringify!($unit), ", 1).unwrap();\n",
            "assert!(", stringify!($last), "(last, now).unwrap());\n```")]
        pub fn $last(date: impl CarbonInput, now: impl CarbonInput) -> Result<bool> {
            is_last_unit(date, now, $unit)
        }
    };
}
relative_unit!(
    Microsecond,
    "Microsecond",
    is_current_microsecond,
    is_next_microsecond,
    is_last_microsecond
);
relative_unit!(
    Millisecond,
    "Millisecond",
    is_current_millisecond,
    is_next_millisecond,
    is_last_millisecond
);
relative_unit!(Second, "Second", is_current_second, is_next_second, is_last_second);
relative_unit!(Minute, "Minute", is_current_minute, is_next_minute, is_last_minute);
relative_unit!(Hour, "Hour", is_current_hour, is_next_hour, is_last_hour);
relative_unit!(Day, "Day", is_current_day, is_next_day, is_last_day);
relative_unit!(Week, "Week", is_current_week, is_next_week, is_last_week);
relative_unit!(Month, "Month", is_current_month, is_next_month, is_last_month);
relative_unit!(Quarter, "Quarter", is_current_quarter, is_next_quarter, is_last_quarter);
relative_unit!(Year, "Year", is_current_year, is_next_year, is_last_year);
relative_unit!(Decade, "Decade", is_current_decade, is_next_decade, is_last_decade);
relative_unit!(Century, "Century", is_current_century, is_next_century, is_last_century);
relative_unit!(
    Millennium,
    "Millennium",
    is_current_millennium,
    is_next_millennium,
    is_last_millennium
);

/// Carbon's `isToday()`. Uses the local date of the explicit reference instant.
///
/// ```
/// use jiff::civil::date;
/// use laravel_rust_format_core::carbon::is_today;
/// assert!(is_today(date(2024, 1, 1), date(2024, 1, 1)).unwrap());
/// ```
pub fn is_today(date: impl CarbonInput, now: impl CarbonInput) -> Result<bool> {
    is_current_day(date, now)
}

fn is_relative_day(date: impl CarbonInput, now: impl CarbonInput, step: i64) -> Result<bool> {
    let date = date_input(date)?;
    let now = date_input(now)?.with_time_zone(date.time_zone().clone());
    let day = add_date_days(now.date(), step)?;
    let relative = resolve_wall(&now, on_date(day, Time::MIN))?;
    Ok(date.date() == relative.date())
}

/// Carbon's `isTomorrow()`. Uses the local date of the explicit reference instant.
///
/// ```
/// use jiff::civil::date;
/// use laravel_rust_format_core::carbon::is_tomorrow;
/// assert!(is_tomorrow(date(2024, 1, 2), date(2024, 1, 1)).unwrap());
/// ```
pub fn is_tomorrow(date: impl CarbonInput, now: impl CarbonInput) -> Result<bool> {
    is_relative_day(date, now, 1)
}

/// Carbon's `isYesterday()`. Uses the local date of the explicit reference instant.
///
/// ```
/// use jiff::civil::date;
/// use laravel_rust_format_core::carbon::is_yesterday;
/// assert!(is_yesterday(date(2024, 1, 1), date(2024, 1, 2)).unwrap());
/// ```
pub fn is_yesterday(date: impl CarbonInput, now: impl CarbonInput) -> Result<bool> {
    is_relative_day(date, now, -1)
}

macro_rules! select {
    ($name:ident, $op:tt, $sample:literal) => {
        #[doc = concat!("Carbon's `", stringify!($name), "($date)`. Ties return the second operand, preserving its zone.\n\n```\n",
            "use jiff::civil::date;\nuse laravel_rust_format_core::carbon::", stringify!($name), ";\n",
            "assert_eq!(", stringify!($name), "(date(2024, 1, 1), date(2024, 1, 2)).unwrap().day(), ", stringify!($sample), ");\n```")]
        pub fn $name(a: impl CarbonInput, b: impl CarbonInput) -> Result<ZonedDateTime> {
            let (a, b) = (date_input(a)?, date_input(b)?);
            Ok(if a $op b { a } else { b })
        }
    };
}
select!(min, <, 1);
select!(max, >, 2);

macro_rules! select_distance {
    ($name:ident, $op:tt, $sample:literal) => {
        #[doc = concat!("Carbon's `", stringify!($name), "($a, $b)`. Compares elapsed microseconds and returns the second candidate on a tie.\n\n```\n",
            "use jiff::civil::date;\nuse laravel_rust_format_core::carbon::", stringify!($name), ";\n",
            "assert_eq!(", stringify!($name), "(date(2024, 1, 1), date(2024, 1, 2), date(2024, 1, 5)).unwrap().day(), ", stringify!($sample), ");\n```")]
        pub fn $name(date: impl CarbonInput, a: impl CarbonInput, b: impl CarbonInput) -> Result<ZonedDateTime> {
            let (date, a, b) = (date_input(date)?, date_input(a)?, date_input(b)?);
            let options = DifferenceOptions::default().absolute(true);
            Ok(if diff_in_microseconds_with(&date, &a, options)? $op diff_in_microseconds_with(&date, &b, options)? { a } else { b })
        }
    };
}
select_distance!(closest, <, 2);
select_distance!(farthest, >, 5);

/// Carbon's `average($date)`. The halfway elapsed time rounds towards the receiver
/// at microsecond precision. The receiver's zone is retained. Before 1970, PHP
/// applies the fractional part with the negative Unix second's sign.
///
/// ```
/// use jiff::civil::date;
/// use laravel_rust_format_core::carbon::average;
/// assert_eq!(average(date(2024, 1, 1), date(2024, 1, 2)).unwrap().hour(), 12);
/// ```
pub fn average(a: impl CarbonInput, b: impl CarbonInput) -> Result<ZonedDateTime> {
    let a = date_input(a)?;
    let delta = (diff_in_microseconds(&a, b)? / 2.0) as i64;
    let halfway = micros(&a) + delta;
    let fraction = halfway.rem_euclid(MICROS_PER_SECOND);
    // Carbon constructs a PHP "@seconds.fraction" string using the floored seconds.
    let adjustment = if halfway < 0 { -2 * fraction } else { 0 };
    shift_micros(&a, delta + adjustment)
}
