//! The date types the `carbon` functions accept.

use jiff::civil::{Date, DateTime};
use jiff::tz::TimeZone;
use jiff::{Timestamp, ZonedDateTime};

/// A date or time that Carbon functions can format.
///
/// Implemented for Jiff's types, which the framework re-exports as `laravel::time`:
///
/// | Type | Treated as |
/// | --- | --- |
/// | [`ZonedDateTime`] | itself, in its own time zone (needed for PHP's `e`, `T` and `I` letters) |
/// | [`Timestamp`] | that instant in UTC |
/// | [`DateTime`] | that wall-clock time in UTC |
/// | [`Date`] | midnight UTC on that date |
///
/// References (`&T`) work too.
pub trait CarbonInput {
    /// The value as a zoned date-time, which is what Carbon itself always holds.
    fn to_zoned_datetime(&self) -> ZonedDateTime;
}

impl CarbonInput for ZonedDateTime {
    fn to_zoned_datetime(&self) -> ZonedDateTime {
        self.clone()
    }
}

impl CarbonInput for Timestamp {
    fn to_zoned_datetime(&self) -> ZonedDateTime {
        Timestamp::to_zoned_datetime(*self, TimeZone::UTC)
    }
}

impl CarbonInput for DateTime {
    fn to_zoned_datetime(&self) -> ZonedDateTime {
        DateTime::to_zoned_datetime(*self, TimeZone::UTC).expect("every civil time exists in UTC")
    }
}

impl CarbonInput for Date {
    fn to_zoned_datetime(&self) -> ZonedDateTime {
        Date::to_zoned_datetime(*self, TimeZone::UTC).expect("every date has a midnight in UTC")
    }
}

impl<T: CarbonInput + ?Sized> CarbonInput for &T {
    fn to_zoned_datetime(&self) -> ZonedDateTime {
        (**self).to_zoned_datetime()
    }
}
