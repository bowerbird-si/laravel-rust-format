//! Carbon `CarbonInterval` against the PHP fixtures.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use common::{V, run_group, unknown};
use laravel_rust_format_core::carbon::{
    CalendarUnit, CascadeFactors, DiffForHumans, DiffSyntax, Interval, IntervalParts, Locale, diff_as_carbon_interval,
};

fn unit(name: &str) -> CalendarUnit {
    use CalendarUnit::*;
    match name {
        "years" => Year,
        "months" => Month,
        "weeks" => Week,
        "days" => Day,
        "hours" => Hour,
        "minutes" => Minute,
        "seconds" => Second,
        "milliseconds" => Millisecond,
        "microseconds" => Microsecond,
        _ => panic!("unknown interval unit {name}"),
    }
}

fn describe(interval: &Interval) -> V {
    V::List(vec![
        V::Str(interval.format("%R|%r|%y|%m|%d|%h|%i|%s|%f|%a")),
        V::Str(interval.spec()),
        V::Str(interval.spec_with(true, true)),
    ])
}

fn with_cascade(interval: Interval) -> V {
    V::List(vec![describe(&interval), describe(&interval.cascade().unwrap())])
}

fn from_fields(fields: &V) -> Interval {
    let v = fields.list();
    let mut parts = IntervalParts::default();
    parts.years = v[0].int();
    parts.months = v[1].int();
    parts.days = v[2].int();
    parts.hours = v[3].int();
    parts.minutes = v[4].int();
    parts.seconds = v[5].int();
    // Mirror assignment to DateInterval's float seconds property.
    parts.microseconds = Interval::microseconds(v[6].int()).parts().microseconds;
    parts.invert = v[7].bool();
    Interval::from_parts(parts)
}

fn human_options<'a>(options: &'a V, skip: &'a [&'a str]) -> DiffForHumans<'a> {
    let mut builder = DiffForHumans::for_interval().skip(skip);
    if let Some(locale) = options.get("locale") {
        builder = builder.locale(Locale::new(locale.str()));
    }
    if let Some(parts) = options.get("parts") {
        builder = builder.parts(parts.int() as i32);
    }
    if let Some(minimum) = options.get("minimumUnit") {
        builder = builder.minimum_unit(minimum.str());
    }
    if let Some(V::Str(glue)) = options.get("join") {
        builder = builder.join_with(glue);
    } else if options.get("join").is_some_and(V::bool) {
        builder = builder.join();
    }
    if options.get("short").is_some_and(V::bool) {
        builder = builder.short();
    }
    if options.get("aUnit").is_some_and(V::bool) {
        builder = builder.a_unit();
    }
    if let Some(syntax) = options.get("syntax") {
        builder = builder.syntax(match syntax.int() {
            2 => DiffSyntax::RelativeToNow,
            3 => DiffSyntax::RelativeToOther,
            _ => DiffSyntax::Absolute,
        });
    }
    if let Some(flags) = options.get("options") {
        builder = builder.options(flags.int() as u32);
    }
    builder
}

#[test]
fn carbon_interval_matches_php() {
    run_group("carbon_interval", |case, _| {
        let arg = |i| case.arg(i);
        let spec = || Interval::from_spec(arg(0).str()).unwrap();
        Ok(match case.func.as_str() {
            "spec" => describe(&spec()),
            "format" => V::Str(spec().format(arg(1).str())),
            "from_string" => describe(&Interval::from_string(arg(0).str()).unwrap()),
            "constructor" => {
                let count = arg(1).int();
                with_cascade(match unit(arg(0).str()) {
                    CalendarUnit::Year => Interval::years(count),
                    CalendarUnit::Month => Interval::months(count),
                    CalendarUnit::Week => Interval::weeks(count).unwrap(),
                    CalendarUnit::Day => Interval::days(count),
                    CalendarUnit::Hour => Interval::hours(count),
                    CalendarUnit::Minute => Interval::minutes(count),
                    CalendarUnit::Second => Interval::seconds(count),
                    CalendarUnit::Millisecond => Interval::milliseconds(count).unwrap(),
                    CalendarUnit::Microsecond => Interval::microseconds(count),
                    _ => unreachable!(),
                })
            }
            "parts" => with_cascade(from_fields(arg(0))),
            "total" => V::Float(from_fields(arg(0)).total(unit(arg(1).str())).unwrap()),
            "custom" => {
                let factors = CascadeFactors::default()
                    .with_ratio(CalendarUnit::Hour, arg(1).int() as u32)
                    .unwrap()
                    .with_ratio(CalendarUnit::Day, arg(2).int() as u32)
                    .unwrap();
                let interval = from_fields(arg(0));
                V::List(vec![
                    V::Float(interval.total_with(CalendarUnit::Hour, factors).unwrap()),
                    describe(&interval.cascade_with(factors).unwrap()),
                ])
            }
            "humans" => {
                let options = arg(1);
                let skip: Vec<_> = options
                    .get("skip")
                    .map_or(&[][..], V::list)
                    .iter()
                    .map(V::str)
                    .collect();
                V::Str(spec().for_humans(&human_options(options, &skip)).unwrap())
            }
            "diff" => {
                let interval = diff_as_carbon_interval(arg(0).zoned(), arg(1).zoned(), arg(2).bool()).unwrap();
                V::List(vec![
                    describe(&interval),
                    V::Float(interval.total(CalendarUnit::Hour).unwrap()),
                ])
            }
            _ => return unknown(case),
        })
    });
}

#[test]
fn validates_iso_and_span_conversions() {
    for invalid in ["", "T1S", "P1H", "P1D2Y", "PT1S2S", "P-+1D", "P9999999999999999999999Y"] {
        assert!(Interval::from_spec(invalid).is_err(), "{invalid}");
    }
    let input = jiff::Span::new()
        .weeks(-1)
        .hours(-4)
        .milliseconds(-2)
        .nanoseconds(-1500);
    let output = jiff::Span::try_from(Interval::from(input)).unwrap();
    assert_eq!(output.get_days(), -7);
    assert_eq!(output.get_hours(), -4);
    assert_eq!(output.get_microseconds(), -2001);
    let mixed = Interval::from_spec("P1DT-1H").unwrap();
    assert!(jiff::Span::try_from(mixed).is_err());
    assert!(Interval::weeks(i64::MAX).is_err());
    assert!(CascadeFactors::default().with_ratio(CalendarUnit::Day, 0).is_err());
}

#[test]
fn round_trips_unambiguous_interval_specs() {
    for spec in ["P1Y2M3DT4H", "P1W2D", "-PT90M", "PT1.002003S", "PT0S"] {
        let interval = Interval::from_spec(spec).unwrap();
        let serialized = interval.spec_with(true, true);
        let parsed = Interval::from_spec(&serialized).unwrap();
        assert_eq!(parsed.parts(), interval.parts(), "{spec} -> {serialized}");
    }
}
