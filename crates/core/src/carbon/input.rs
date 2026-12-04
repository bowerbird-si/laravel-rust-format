//! The date types the `carbon` functions accept.

use crate::{Error, Result};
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
/// References (`&T`) work too. A civil time outside Jiff's UTC timestamp range returns an error.
pub trait CarbonInput {
    /// The value as a zoned date-time, which is what Carbon itself always holds.
    fn to_zoned_datetime(&self) -> Result<ZonedDateTime>;
}

impl CarbonInput for ZonedDateTime {
    fn to_zoned_datetime(&self) -> Result<ZonedDateTime> {
        Ok(self.clone())
    }
}

impl CarbonInput for Timestamp {
    fn to_zoned_datetime(&self) -> Result<ZonedDateTime> {
        Ok(Timestamp::to_zoned_datetime(*self, TimeZone::UTC))
    }
}

impl CarbonInput for DateTime {
    fn to_zoned_datetime(&self) -> Result<ZonedDateTime> {
        DateTime::to_zoned_datetime(*self, TimeZone::UTC).map_err(|error| Error::invalid_argument(error.to_string()))
    }
}

impl CarbonInput for Date {
    fn to_zoned_datetime(&self) -> Result<ZonedDateTime> {
        Date::to_zoned_datetime(*self, TimeZone::UTC).map_err(|error| Error::invalid_argument(error.to_string()))
    }
}

impl<T: CarbonInput + ?Sized> CarbonInput for &T {
    fn to_zoned_datetime(&self) -> Result<ZonedDateTime> {
        (**self).to_zoned_datetime()
    }
}
