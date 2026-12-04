//! Carbon calendar and relative dates at the limits of Jiff.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use jiff::{
    Timestamp,
    civil::{Date, DateTime},
    tz::{Offset, TimeZone},
};
use laravel_rust_format_core::carbon::*;

fn verify_formats(input: &impl CarbonInput, in_range: bool) {
    for convert in [
        to_iso8601_string,
        to_date_string,
        to_time_string,
        to_date_time_string,
        to_atom_string,
        to_rfc2822_string,
        to_formatted_date_string,
        to_day_date_time_string,
        to_cookie_string,
        to_rss_string,
        to_w3c_string,
    ] {
        let result = convert(input);
        assert_eq!(result.is_ok(), in_range, "{result:?}");
        if let Ok(formatted) = result {
            assert!(!formatted.is_empty());
        }
    }
    assert_eq!(to_iso_string(input).is_ok_and(|value| value.is_some()), in_range);
}

#[test]
fn civil_endpoints_return_range_errors() {
    fn verify(input: &impl CarbonInput) {
        let epoch = Timestamp::UNIX_EPOCH.to_zoned_datetime(TimeZone::UTC);
        let relative = Relative::To(&epoch);
        assert!(input.to_zoned_datetime().is_err());
        assert!(format(input, "Y-m-d").is_err());
        verify_formats(input, false);
        assert!(to_iso_string(input).is_err());
        assert!(iso_format(input, "YYYY-MM-DD").is_err());
        assert!(translated_format(input, "Y-m-d").is_err());
        assert!(calendar(input, &epoch).is_err());
        assert!(calendar(&epoch, input).is_err());
        assert!(diff_for_humans(input, relative.clone()).is_err());
        assert!(diff_for_humans_in(Locale::new("fr"), input, relative).is_err());
        assert!(start_of_day(input).is_err());
        assert!(add_days(input, 0).is_err());
        assert!(is_same_unit(input, &epoch, CalendarUnit::Day).is_err());
        assert!(diff_in_unit(input, &epoch, CalendarUnit::Second, DifferenceOptions::default()).is_err());
    }
    for input in [Date::MIN, Date::MAX] {
        verify(&input);
    }
    for input in [DateTime::MIN, DateTime::MAX] {
        verify(&input);
    }
}

#[test]
fn timestamp_and_zoned_endpoints_are_usable() {
    fn verify(input: &impl CarbonInput) {
        let date = input.to_zoned_datetime().unwrap();
        let same_day = format(input, "Y-m-d").unwrap();
        assert_eq!(iso_format(input, "YYYY-MM-DD").unwrap(), same_day);
        assert_eq!(translated_format(input, "Y-m-d").unwrap(), same_day);
        verify_formats(input, true);
        assert!(calendar(input, &date).unwrap().starts_with("Today"));
        assert_eq!(diff_for_humans(input, Relative::To(&date)).unwrap(), "0 seconds before");
        assert!(diff_for_humans_in(Locale::new("fr"), input, Relative::To(&date)).is_ok());
        assert!(eq(input, &date).unwrap());
        assert!(is_same_week(input, &date).unwrap());
        assert_eq!(add_days(input, 0).unwrap().date(), date.date());
    }
    verify(&Timestamp::MIN);
    verify(&Timestamp::MAX);
    let min = Timestamp::MIN.to_zoned_datetime(TimeZone::fixed(Offset::MIN));
    let max = Timestamp::MAX.to_zoned_datetime(TimeZone::fixed(Offset::MAX));
    verify(&min);
    verify(&max);
    assert!(sub_microseconds(&min, 1).is_err());
    assert!(add_microseconds(&max, 1).is_err());
    assert!(diff_for_humans(&min, Relative::To(&max)).is_ok());
    assert!(DiffForHumans::new().round().apply(&max, Relative::To(&min)).is_ok());
}

#[test]
fn rounding_across_a_fold_that_reverses_the_civil_month() {
    let before: jiff::ZonedDateTime = "2009-11-01T00:00:45-03:00[America/Goose_Bay]".parse().unwrap();
    let after: jiff::ZonedDateTime = "2009-10-31T23:02:15-04:00[America/Goose_Bay]".parse().unwrap();
    let relative = Relative::To(&after);
    assert_eq!(
        DiffForHumans::new().parts(-1).apply(&before, relative.clone()).unwrap(),
        "1 day 1 hour 1 minute 30 seconds before"
    );
    assert_eq!(
        DiffForHumans::new().round().apply(&before, relative.clone()).unwrap(),
        "1 day before"
    );
    assert_eq!(
        DiffForHumans::new().ceil().apply(&before, relative).unwrap(),
        "2 days before"
    );
}
