//! Carbon 3.15.1 calendar operations, based on the MIT-licensed Carbon package.
//!
//! | PHP | Rust |
//! | --- | --- |
//! | `addMonths()`, `subDays()`, `addUnit()`, `add(DateInterval)` | [`add_months`], [`sub_days`], [`add_unit`], [`add_span`] |
//! | `diffInDays()`, `diffInUnit()` | [`diff_in_days`], [`diff_in_unit`], [`DifferenceOptions`] |
//! | `startOfDay()`, `endOfWeek()`, `startOf()`, `endOf()` | [`start_of_day`], [`end_of_week`], [`start_of_unit`], [`end_of_unit`] |
//! | `eq()`, `between()`, `isSameUnit()`, `isToday()` | [`eq`], [`between`], [`is_same_unit`], [`is_today`] |
//! | `$date->year`, `$date->weekOfYear`, `$date->age` | [`year`], [`week_of_year`], [`age`] |
//! | `next()`, `firstOfMonth()`, `setDate()`, `average()` | [`next`], [`first_of_month`], [`set_date`], [`average`] |
//!
//! Every operation takes a [`CarbonInput`]. Carbon has microsecond precision, so calendar
//! operations discard the sub-microsecond portion of Jiff inputs. Functions that use a
//! reference instant require it explicitly.
//!
//! ```
//! use jiff::ZonedDateTime;
//! use laravel_rust_format_core::carbon::{
//!     DifferenceOptions, add_days, add_hours, diff_in_days, diff_in_days_with, is_tomorrow,
//! };
//!
//! let now: ZonedDateTime = "2024-03-10T00:00:00-05:00[America/New_York]".parse().unwrap();
//! let tomorrow = add_days(&now, 1)?;
//! assert_eq!(tomorrow.hour(), 0);
//! assert_eq!(add_hours(&now, 24)?.hour(), 1);
//! assert!(is_tomorrow(&tomorrow, &now)?);
//! assert_eq!(diff_in_days(&tomorrow, &now)?, -1.0);
//! assert_eq!(
//!     diff_in_days_with(&now, &tomorrow, DifferenceOptions::default().utc(true))?,
//!     23.0 / 24.0,
//! );
//! # Ok::<(), laravel_rust_format_core::Error>(())
//! ```

use jiff::civil::{Date, DateTime, Time};
use jiff::tz::{AmbiguousOffset, TimeZone};
use jiff::{Span, Timestamp, ToSpan, ZonedDateTime};

use super::CarbonInput;
use crate::{Error, Result};

mod arithmetic;
mod boundaries;
mod comparison;
mod difference;
mod properties;

pub use arithmetic::*;
pub use boundaries::*;
pub use comparison::*;
pub use difference::*;
pub use properties::*;

/// The unit argument to Carbon's `addUnit()`, `diffInUnit()`, `startOf()` and `isSameUnit()`.
///
/// Each operation accepts the units supported by its PHP equivalent.
///
/// ```
/// use jiff::civil::date;
/// use laravel_rust_format_core::carbon::{CalendarUnit, add_unit};
/// assert_eq!(add_unit(date(2024, 1, 31), CalendarUnit::Month, 1).unwrap().day(), 2);
/// ```
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum CalendarUnit {
    /// Carbon's `microsecond`.
    Microsecond,
    /// Carbon's `millisecond`.
    Millisecond,
    /// Carbon's `second`.
    Second,
    /// Carbon's `minute`.
    Minute,
    /// Carbon's `hour`.
    Hour,
    /// Carbon's `day`, a calendar day.
    Day,
    /// Carbon's `weekday`, Monday through Friday.
    Weekday,
    /// Carbon's `weekendDay`, Saturday or Sunday, for filtered differences.
    WeekendDay,
    /// Carbon's `week`, seven calendar days.
    Week,
    /// Carbon's `month`.
    Month,
    /// Carbon's `quarter`, three calendar months.
    Quarter,
    /// Carbon's `year`.
    Year,
    /// Carbon's `decade`, ten calendar years.
    Decade,
    /// Carbon's `century`, one hundred calendar years.
    Century,
    /// Carbon's `millennium`, one thousand calendar years.
    Millennium,
}

const MICROS_PER_SECOND: i64 = 1_000_000;
const MICROS_PER_DAY: i64 = 86_400 * MICROS_PER_SECOND;

pub(super) fn date_input(input: impl CarbonInput) -> Result<ZonedDateTime> {
    let zoned = input.to_zoned_datetime()?;
    let nanos = zoned.timestamp().as_nanosecond();
    if nanos % 1_000 == 0 {
        return Ok(zoned);
    }
    // Floor on the timestamp scale, including dates before the epoch.
    Ok(match Timestamp::from_nanosecond(nanos.div_euclid(1_000) * 1_000) {
        Ok(timestamp) => timestamp.to_zoned_datetime(zoned.time_zone().clone()),
        Err(_) => zoned,
    })
}

fn jiff_error(error: jiff::Error) -> Error {
    Error::invalid_argument(error.to_string())
}

fn invalid_date() -> Error {
    Error::invalid_argument("the resulting date is outside Jiff's supported range")
}

fn micros(date: &ZonedDateTime) -> i64 {
    date.timestamp().as_nanosecond().div_euclid(1_000) as i64
}

fn shift_micros(date: &ZonedDateTime, delta: i64) -> Result<ZonedDateTime> {
    let nanos = (i128::from(micros(date)) + i128::from(delta)) * 1_000;
    Ok(Timestamp::from_nanosecond(nanos)
        .map_err(jiff_error)?
        .to_zoned_datetime(date.time_zone().clone()))
}

fn add_date_days(date: Date, days: i64) -> Result<Date> {
    let span = Span::new().try_days(days).map_err(jiff_error)?;
    date.checked_add(span).map_err(jiff_error)
}

fn date_distance(a: Date, b: Date) -> i64 {
    b.duration_since(a).as_secs() / 86_400
}

fn on_date(date: Date, time: Time) -> DateTime {
    DateTime::from_parts(date, time)
}

fn resolve_wall(source: &ZonedDateTime, datetime: DateTime) -> Result<ZonedDateTime> {
    let target = source.time_zone().to_ambiguous_zoned_datetime(datetime);
    match target.offset() {
        AmbiguousOffset::Fold { after, .. } if source.offset() == after => target.later(),
        _ => target.compatible(),
    }
    .map_err(jiff_error)
}

fn normalize_date(year: i64, month: i64, day: i64) -> Result<Date> {
    let month_index = i128::from(year) * 12 + i128::from(month) - 1;
    let year = i16::try_from(month_index.div_euclid(12)).map_err(|_| invalid_date())?;
    let month = (month_index.rem_euclid(12) + 1) as i8;
    let first = Date::new(year, month, 1).map_err(jiff_error)?;
    add_date_days(first, day.checked_sub(1).ok_or_else(invalid_date)?)
}

/// Carbon's `setDate($year, $month, $day)`. Overflow rolls into neighboring months or years.
/// The original time and time zone are retained.
///
/// ```
/// use jiff::civil::date;
/// use laravel_rust_format_core::carbon::set_date;
/// assert_eq!(set_date(date(2024, 1, 1), 2024, 2, 30).unwrap().date(), date(2024, 3, 1));
/// ```
pub fn set_date(date: impl CarbonInput, year: i64, month: i64, day: i64) -> Result<ZonedDateTime> {
    let date = date_input(date)?;
    resolve_wall(&date, on_date(normalize_date(year, month, day)?, date.time()))
}

/// Carbon's `setTime($hour, $minute, $second, $microseconds)`. Values outside the clock's
/// normal ranges carry into adjacent units and can change the date.
///
/// ```
/// use jiff::civil::date;
/// use laravel_rust_format_core::carbon::set_time;
/// assert_eq!(set_time(date(2024, 1, 1), 23, 60, 0, 0).unwrap().date(), date(2024, 1, 2));
/// ```
pub fn set_time(
    date: impl CarbonInput,
    hour: i64,
    minute: i64,
    second: i64,
    microsecond: i64,
) -> Result<ZonedDateTime> {
    let date = date_input(date)?;
    let micros = ((i128::from(hour) * 60 + i128::from(minute)) * 60 + i128::from(second))
        * i128::from(MICROS_PER_SECOND)
        + i128::from(microsecond);
    let micros = i64::try_from(micros).map_err(|_| invalid_date())?;
    let time = Time::MIN.wrapping_add(micros.rem_euclid(MICROS_PER_DAY).microseconds());
    let day = add_date_days(date.date(), micros.div_euclid(MICROS_PER_DAY))?;
    resolve_wall(&date, on_date(day, time))
}

/// Carbon's `setISODate($year, $week, $day)`. ISO weeks start on Monday (day 1) and week
/// 1 contains January 4. Values outside the ISO week or day ranges carry into other weeks.
///
/// ```
/// use jiff::civil::date;
/// use laravel_rust_format_core::carbon::set_iso_date;
/// assert_eq!(set_iso_date(date(2024, 6, 1), 2020, 53, 5).unwrap().date(), date(2021, 1, 1));
/// ```
pub fn set_iso_date(date: impl CarbonInput, year: i64, week: i64, day: i64) -> Result<ZonedDateTime> {
    let date = date_input(date)?;
    let jan4 = normalize_date(year, 1, 4)?;
    let offset = (i128::from(week) - 1) * 7 + i128::from(day) - i128::from(jan4.weekday().to_monday_one_offset());
    let offset = i64::try_from(offset).map_err(|_| invalid_date())?;
    resolve_wall(&date, on_date(add_date_days(jan4, offset)?, date.time()))
}

/// Carbon's `setTimezone()`. Changes the local representation while keeping the same instant.
///
/// ```
/// use jiff::{civil::date, tz::TimeZone};
/// use laravel_rust_format_core::carbon::set_timezone;
/// let ny = TimeZone::get("America/New_York").unwrap();
/// assert_eq!(set_timezone(date(2024, 1, 1), ny).unwrap().date(), date(2023, 12, 31));
/// ```
pub fn set_timezone(date: impl CarbonInput, zone: TimeZone) -> Result<ZonedDateTime> {
    Ok(date_input(date)?.with_time_zone(zone))
}

/// Carbon's `shiftTimezone($zone)`. Reinterpret the local date and clock in the new
/// zone. A nonexistent local time moves forward by the offset change.
///
/// ```
/// use jiff::{civil::date, tz::TimeZone};
/// use laravel_rust_format_core::carbon::shift_timezone;
/// let ny = TimeZone::get("America/New_York").unwrap();
/// let shifted = shift_timezone(date(2024, 1, 1), ny).unwrap();
/// assert_eq!(shifted.to_string(), "2024-01-01T00:00:00-05:00[America/New_York]");
/// ```
pub fn shift_timezone(date: impl CarbonInput, zone: TimeZone) -> Result<ZonedDateTime> {
    let source = date_input(date)?;
    let target = source.with_time_zone(zone);
    resolve_wall(&target, source.datetime())
}

/// Carbon's `copy()`. Returns an owned Jiff value. Calendar functions leave their inputs unchanged.
///
/// ```
/// use jiff::civil::date;
/// use laravel_rust_format_core::carbon::copy;
/// let input = date(2024, 1, 1);
/// assert_eq!(copy(&input).unwrap().date(), input);
/// ```
pub fn copy(date: impl CarbonInput) -> Result<ZonedDateTime> {
    date_input(date)
}
