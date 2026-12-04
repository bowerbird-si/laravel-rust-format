use super::*;

macro_rules! property {
    ($name:ident, $php:literal, $note:literal, $type:ty, $value:expr, $example:literal) => {
        #[doc = concat!("Carbon's `", $php, "`. ", $note, "\n\n```\n",
            "use jiff::civil::datetime;\nuse laravel_rust_format_core::carbon::", stringify!($name), ";\n",
            "assert_eq!(", stringify!($name), "(datetime(2021, 1, 1, 5, 6, 7, 123_456_000)).unwrap(), ", stringify!($example), ");\n```")]
        pub fn $name(date: impl CarbonInput) -> Result<$type> {
            Ok($value(date_input(date)?))
        }
    };
}

property!(
    year,
    "$date->year",
    "Returns the Gregorian calendar year.",
    i16,
    |date: ZonedDateTime| date.year(),
    2021
);
property!(
    month,
    "$date->month",
    "January is 1.",
    i8,
    |date: ZonedDateTime| date.month(),
    1
);
property!(
    day,
    "$date->day",
    "The first day of a month is 1.",
    i8,
    |date: ZonedDateTime| date.day(),
    1
);
property!(
    hour,
    "$date->hour",
    "Local clock hour on a 24-hour clock.",
    i8,
    |date: ZonedDateTime| date.hour(),
    5
);
property!(
    minute,
    "$date->minute",
    "Local clock minute, 0 through 59.",
    i8,
    |date: ZonedDateTime| date.minute(),
    6
);
property!(
    second,
    "$date->second",
    "Local clock second, 0 through 59.",
    i8,
    |date: ZonedDateTime| date.second(),
    7
);
property!(
    micro,
    "$date->micro",
    "Returns the entire microsecond fraction of the second, including its millisecond part.",
    i32,
    |date: ZonedDateTime| date.subsec_nanosecond() / 1_000,
    123456
);
property!(
    milli,
    "$date->milli",
    "Truncates the fraction of a second to whole milliseconds.",
    i16,
    |date: ZonedDateTime| date.millisecond(),
    123
);
property!(
    day_of_week,
    "$date->dayOfWeek",
    "Sunday is 0 and Saturday is 6.",
    i8,
    |date: ZonedDateTime| date.weekday().to_sunday_zero_offset(),
    5
);
property!(
    day_of_week_iso,
    "$date->dayOfWeekIso",
    "Monday is 1 and Sunday is 7.",
    i8,
    |date: ZonedDateTime| date.weekday().to_monday_one_offset(),
    5
);
property!(
    day_of_year,
    "$date->dayOfYear",
    "January 1 is 1.",
    i16,
    |date: ZonedDateTime| date.day_of_year(),
    1
);
property!(
    week_of_year,
    "$date->weekOfYear",
    "Uses the ISO week, which can belong to a different calendar year.",
    i8,
    |date: ZonedDateTime| date.date().iso_week_date().week(),
    53
);
property!(
    iso_week,
    "$date->isoWeek",
    "Weeks start on Monday and January 4 belongs to week 1.",
    i8,
    |date: ZonedDateTime| date.date().iso_week_date().week(),
    53
);
property!(
    iso_week_year,
    "$date->isoWeekYear",
    "Returns the year associated with the ISO week.",
    i16,
    |date: ZonedDateTime| date.date().iso_week_date().year(),
    2020
);
property!(
    week_of_month,
    "$date->weekOfMonth",
    "Days 1 to 7 form week 1 independent of the weekday.",
    i8,
    |date: ZonedDateTime| (date.day() + 6) / 7,
    1
);
property!(
    week_number_in_month,
    "$date->weekNumberInMonth",
    "Week 1 ends on the first Sunday of the month.",
    i8,
    |date: ZonedDateTime| (date.day() + date.date().first_of_month().weekday().to_monday_zero_offset() + 6) / 7,
    1
);
property!(
    quarter,
    "$date->quarter",
    "January through March are quarter 1.",
    i8,
    |date: ZonedDateTime| quarter_of(date.month()),
    1
);
property!(
    days_in_month,
    "$date->daysInMonth",
    "Accounts for leap February.",
    i8,
    |date: ZonedDateTime| date.days_in_month(),
    31
);
property!(
    days_in_year,
    "$date->daysInYear",
    "Returns 365 or 366.",
    i16,
    |date: ZonedDateTime| date.days_in_year(),
    365
);
property!(
    days_in_quarter,
    "$date->daysInQuarter",
    "Counts the days in all three months, including leap day.",
    i16,
    |date: ZonedDateTime| {
        let first = boundaries::quarter_start_month(date.month());
        (first..first + 3)
            .map(|month| {
                i16::from(
                    Date::new(date.year(), month, 1)
                        .expect("same year, month in range")
                        .days_in_month(),
                )
            })
            .sum()
    },
    90
);
property!(
    timestamp,
    "$date->timestamp",
    "Whole Unix seconds rounded down, including before 1970.",
    i64,
    |date: ZonedDateTime| micros(&date).div_euclid(MICROS_PER_SECOND),
    1609477567
);
property!(
    timestamp_ms,
    "getTimestampMs()",
    "Rounds Unix milliseconds to the nearest integer, with ties away from zero.",
    i64,
    |date: ZonedDateTime| crate::php::round(timestamp_micros_f64(&date) / 1_000.0, 0) as i64,
    1609477567123
);
property!(
    timestamp_float,
    "getPreciseTimestamp() / 1_000_000",
    "Fractional Unix seconds at Carbon's floating-point precision.",
    f64,
    |date: ZonedDateTime| timestamp_micros_f64(&date) / 1_000_000.0,
    1609477567.123456
);
property!(
    offset,
    "$date->offset",
    "Seconds east of UTC at the input instant.",
    i32,
    |date: ZonedDateTime| date.offset().seconds(),
    0
);
property!(
    offset_hours,
    "$date->offsetHours",
    "Hours east of UTC, including fractional offsets.",
    f64,
    |date: ZonedDateTime| f64::from(date.offset().seconds()) / 60.0 / 60.0,
    0.0
);
property!(
    dst,
    "$date->dst",
    "Reports the daylight-saving flag at the input instant.",
    bool,
    |date: ZonedDateTime| crate::carbon::dst::php_is_dst(date.time_zone(), date.timestamp()),
    false
);
property!(
    utc,
    "$date->utc",
    "True for any zone whose offset at the input instant is zero.",
    bool,
    |date: ZonedDateTime| date.offset().seconds() == 0,
    true
);
property!(
    timezone_name,
    "$date->timezoneName",
    "Returns the IANA name for named zones.",
    String,
    |date: ZonedDateTime| super::super::format::format_zoned(&date, "e"),
    "UTC"
);
property!(
    tz_abbreviation,
    "format('T')",
    "The abbreviation depends on the offset history of the input zone.",
    String,
    |date: ZonedDateTime| super::super::format::format_zoned(&date, "T"),
    "UTC"
);
property!(
    decade,
    "$date->decade",
    "Rounds the Gregorian year divided by ten up, so 2020 is decade 202.",
    i16,
    |date: ZonedDateTime| ordinal(date.year(), 10, false),
    203
);
property!(
    century,
    "$date->century",
    "The 21st century starts in 2001.",
    i16,
    |date: ZonedDateTime| ordinal(date.year(), 100, true),
    21
);
property!(
    millennium,
    "$date->millennium",
    "The third millennium starts in 2001.",
    i16,
    |date: ZonedDateTime| ordinal(date.year(), 1_000, true),
    3
);

fn timestamp_micros_f64(date: &ZonedDateTime) -> f64 {
    let seconds = micros(date).div_euclid(MICROS_PER_SECOND);
    seconds as f64 * 1_000_000.0 + f64::from(date.subsec_nanosecond() / 1_000)
}

pub(super) fn quarter_of(month: i8) -> i8 {
    (month - 1) / 3 + 1
}

pub(super) fn ordinal(year: i16, size: i16, symmetric: bool) -> i16 {
    if symmetric {
        year.signum() * ((year.abs() + size - 1) / size)
    } else {
        -(-year).div_euclid(size)
    }
}

/// Carbon's `$date->local`, using an explicit stand-in for PHP's default zone.
/// Carbon compares the two offsets at the input instant.
///
/// ```
/// use jiff::{civil::date, tz::TimeZone};
/// use laravel_rust_format_core::carbon::local;
/// assert!(local(date(2024, 1, 1), &TimeZone::get("Europe/London").unwrap()).unwrap());
/// ```
pub fn local(date: impl CarbonInput, default_zone: &TimeZone) -> Result<bool> {
    let date = date_input(date)?;
    Ok(date.offset() == default_zone.to_offset(date.timestamp()))
}

/// Carbon's `$date->age`. Truncates the signed year difference towards zero.
/// Pass the reference instant in any zone; the receiver's zone is used for `now`.
///
/// ```
/// use jiff::civil::date;
/// use laravel_rust_format_core::carbon::age;
/// assert_eq!(age(date(2000, 6, 1), date(2024, 5, 31)).unwrap(), 23);
/// ```
pub fn age(date: impl CarbonInput, now: impl CarbonInput) -> Result<i64> {
    let date = date_input(date)?;
    let now = date_input(now)?.with_time_zone(date.time_zone().clone());
    Ok(diff_in_years(&date, now)? as i64)
}
