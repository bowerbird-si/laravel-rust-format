//! PHP `strtotime`, `date_create` and Carbon `modify` against the PHP fixtures.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use common::{V, run_group, unknown};
use jiff::tz::TimeZone;
use laravel_rust_format_core::{carbon, php};

#[test]
fn php_strtotime_matches_php() {
    run_group("php_strtotime", |case, _runtime| {
        let text = case.arg(0).str();
        let zone = TimeZone::get(case.arg(1).str()).unwrap();
        let now = case.now_zoned();
        let result = match case.func.as_str() {
            "strtotime" => return Ok(php::strtotime(text, &now, &zone).map_or(V::Bool(false), V::Int)),
            "date_create" => php::date_create(text, &zone, &now),
            "carbon_parse" => carbon::parse(text, &zone, &now).ok(),
            "carbon_modify" => carbon::modify(now.with_time_zone(zone), text).ok(),
            _ => return unknown(case),
        };
        Ok(result.map_or(V::Bool(false), |date| {
            V::Str(carbon::format(date, "Y-m-d H:i:s.u P U").unwrap())
        }))
    });
}

#[test]
fn rejects_dates_and_relative_amounts_outside_jiff_range() {
    use jiff::Timestamp;

    for text in [
        "+12345-01-01",
        "@9223372036854775807",
        "9223372036854775807 months",
        "9223372036854775807 hours",
        "-9223372036854775808 days ago",
    ] {
        assert_eq!(
            php::strtotime(text, Timestamp::UNIX_EPOCH, &TimeZone::UTC),
            None,
            "{text}"
        );
    }
}

#[test]
fn carbon_parse_preserves_bracketed_zone_overflow_and_precision() {
    use jiff::Timestamp;

    let date = carbon::parse(
        "2024-02-30T23:59:60.123456789012+00:00[UTC]",
        &TimeZone::UTC,
        Timestamp::UNIX_EPOCH,
    )
    .unwrap();
    assert_eq!(
        carbon::format(date, "Y-m-d H:i:s.u e").unwrap(),
        "2024-03-02 00:00:00.123456 UTC"
    );
}
