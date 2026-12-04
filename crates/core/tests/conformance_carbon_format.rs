//! Carbon date formatting against PHP-generated fixtures.

mod common;

use common::{V, run_group, unknown};
use jiff::{
    Timestamp, ZonedDateTime,
    tz::{Offset, TimeZone},
};
use laravel_rust_format_core::carbon;

#[test]
fn carbon_format_matches_php() {
    run_group("carbon_format", |case, _runtime| {
        let date = zoned(case.arg(0));
        let value = match case.func.as_str() {
            "format" => carbon::format(date, case.arg(1).str()),
            "to_iso8601_string" => carbon::to_iso8601_string(date),
            "to_iso_string" => {
                return Ok(carbon::to_iso_string(date)
                    .map_err(|error| error.to_string())?
                    .map_or(V::Null, V::Str));
            }
            "to_date_string" => carbon::to_date_string(date),
            "to_time_string" => carbon::to_time_string(date),
            "to_date_time_string" => carbon::to_date_time_string(date),
            "to_atom_string" => carbon::to_atom_string(date),
            "to_rfc2822_string" => carbon::to_rfc2822_string(date),
            "to_formatted_date_string" => carbon::to_formatted_date_string(date),
            "to_day_date_time_string" => carbon::to_day_date_time_string(date),
            "to_cookie_string" => carbon::to_cookie_string(date),
            "to_rss_string" => carbon::to_rss_string(date),
            "to_w3c_string" => carbon::to_w3c_string(date),
            _ => return unknown(case),
        };
        value.map(V::Str).map_err(|error| error.to_string())
    });
}

// Temporal's fixed-offset annotation is minute-precision. PHP also accepts offset seconds.
fn zoned(value: &V) -> ZonedDateTime {
    if let V::Date(text) = value
        && let Some((instant, annotation)) = text.strip_suffix(']').and_then(|text| text.rsplit_once('['))
        && annotation.len() == 9
        && annotation.starts_with(['+', '-'])
    {
        let sign = if annotation.starts_with('-') { -1 } else { 1 };
        let mut seconds = 0;
        for component in annotation[1..].split(':') {
            seconds = seconds * 60 + component.parse::<i32>().expect("offset component");
        }
        let offset = Offset::from_seconds(sign * seconds).expect("fixed offset with seconds");
        let timestamp: Timestamp = instant.parse().expect("timestamp for fixed offset");
        return timestamp.to_zoned_datetime(TimeZone::fixed(offset));
    }
    value.zoned()
}

#[test]
fn carbon_format_accepts_jiff_inputs_and_truncates_nanoseconds() {
    let date = jiff::civil::date(2026, 12, 3);
    assert_eq!(
        carbon::format(date, "Y-m-d H:i:s e").unwrap(),
        "2026-12-03 00:00:00 UTC"
    );

    let datetime = jiff::civil::datetime(2026, 12, 3, 0, 0, 0, 123_999_999);
    assert_eq!(carbon::format(datetime, "u v").unwrap(), "123999 123");

    let timestamp: Timestamp = "1969-12-31T23:59:59.999999999Z".parse().unwrap();
    assert_eq!(carbon::format(timestamp, "U u v B").unwrap(), "-1 999999 999 041");
}
