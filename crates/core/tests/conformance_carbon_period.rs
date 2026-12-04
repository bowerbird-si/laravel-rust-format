//! Carbon `CarbonPeriod` against the PHP fixtures.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use common::{V, run_group, unknown};
use laravel_rust_format_core::carbon::{
    Interval, Locale, Period, end_of_week_in, format, iso_week_of_year, shift_timezone, start_of_week_in,
    week_of_year_in,
};

#[test]
fn carbon_period_matches_php() {
    run_group("carbon_period", |case, _| {
        let (period, flags) = match case.func.as_str() {
            "shift_timezone" => {
                let zone = jiff::tz::TimeZone::get(case.arg(1).str()).unwrap();
                let shifted = shift_timezone(case.arg(0).zoned(), zone).unwrap();
                return Ok(V::Str(format(&shifted, "Y-m-d H:i:s.u P").unwrap()));
            }
            "week" => {
                let date = case.arg(0).zoned();
                let locale = Locale::new(case.arg(1).str());
                let start = start_of_week_in(locale, &date).unwrap();
                let end = end_of_week_in(locale, &date).unwrap();
                return Ok(V::List(vec![
                    V::Str(format(&start, "Y-m-d H:i:s.u P").unwrap()),
                    V::Str(format(&end, "Y-m-d H:i:s.u P").unwrap()),
                    V::Int(i64::from(week_of_year_in(locale, &date).unwrap())),
                    V::Int(i64::from(iso_week_of_year(&date).unwrap())),
                ]));
            }
            "iso" => (Period::from_spec(case.arg(0).str()).unwrap(), case.arg(1).int()),
            "bounds" => {
                let step = Interval::from_spec(case.arg(2).str())
                    .unwrap()
                    .invert(case.arg(3).bool());
                (
                    Period::new(case.arg(0).zoned())
                        .unwrap()
                        .interval(step)
                        .unwrap()
                        .end(case.arg(1).zoned())
                        .unwrap(),
                    case.arg(4).int(),
                )
            }
            _ => return unknown(case),
        };
        let period = period.exclude_start(flags & 1 != 0).exclude_end(flags & 2 != 0);
        let dates = period
            .to_array()
            .unwrap()
            .iter()
            .map(|date| V::Str(format(date, r"Y-m-d\TH:i:s.uP").unwrap()))
            .collect();
        Ok(V::List(vec![
            V::Str(period.spec()),
            V::Str(period.to_string()),
            V::List(dates),
        ]))
    });
}

#[test]
fn validates_period_bounds_and_allocation() {
    let open = Period::from_spec("2024-01-01").unwrap();
    assert!(open.iter().is_err());
    assert!(open.to_array().is_err());
    assert_eq!(open.iter_capped(3).unwrap().count(), 3);
    assert_eq!(open.iter_capped(0).unwrap().count(), 0);
    assert!(open.clone().interval(Interval::seconds(0)).is_err());
    assert!(open.recurrences(100_001).to_array().is_err());
    assert!(Period::from_spec("R5/now/P1D").is_err());
}

#[test]
fn round_trips_period_specs_with_explicit_bounds() {
    for spec in [
        "R5/2024-01-01T00:00:00Z/P1D",
        "2024-01-01/2024-01-03",
        "R4/2024-01-01T10:00:00+05:30/PT12H/2024-01-03T10:00:00+05:30",
    ] {
        let period = Period::from_spec(spec).unwrap();
        let rebuilt = Period::from_spec(&period.spec()).unwrap();
        assert_eq!(rebuilt.to_array().unwrap(), period.to_array().unwrap());
    }
}
