use jiff::{ZonedDateTime, tz::TimeZone};

use crate::carbon::{CarbonInput, parse_date_create, parse_strtotime};

/// PHP's `strtotime($text, $baseTimestamp)` with `tz` as the default zone.
///
/// The explicit clock supplies the base timestamp at second precision. The result is a
/// Unix timestamp in seconds. Invalid input or a date outside Jiff's range returns `None`.
///
/// ```
/// use jiff::{Timestamp, tz::TimeZone};
/// use laravel_rust_format_core::php::strtotime;
/// assert_eq!(strtotime("+1 week 2 days", Timestamp::UNIX_EPOCH, &TimeZone::UTC), Some(777600));
/// assert_eq!(strtotime("no such date", Timestamp::UNIX_EPOCH, &TimeZone::UTC), None);
/// ```
pub fn strtotime(text: &str, now: impl CarbonInput, tz: &TimeZone) -> Option<i64> {
    parse_strtotime(text, tz, now)
}

/// PHP's `date_create($text, new DateTimeZone($tz))` with an explicit clock.
///
/// Embedded time zones override `tz`. Invalid input or a date outside Jiff's range
/// returns `None`. Jiff represents zone abbreviations as fixed offsets.
///
/// ```
/// use jiff::{Timestamp, tz::TimeZone};
/// use laravel_rust_format_core::php::date_create;
/// let date = date_create("2024-02-30 24:00 GMT+2", &TimeZone::UTC, Timestamp::UNIX_EPOCH).unwrap();
/// assert_eq!(date.datetime().to_string(), "2024-03-02T00:00:00");
/// assert_eq!(date.offset().seconds(), 7200);
/// ```
pub fn date_create(text: &str, tz: &TimeZone, now: impl CarbonInput) -> Option<ZonedDateTime> {
    parse_date_create(text, tz, now)
}
