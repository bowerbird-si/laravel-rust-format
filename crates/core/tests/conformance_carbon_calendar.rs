//! Carbon calendar arithmetic, boundaries and comparisons against PHP.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use common::{Case, V, run_group, unknown};
use jiff::{Span, ZonedDateTime, civil::Weekday, tz::TimeZone};
use laravel_rust_format_core::{Result, carbon::*};

fn unit(value: &V) -> CalendarUnit {
    use CalendarUnit::*;
    match value.str() {
        "microsecond" => Microsecond,
        "millisecond" => Millisecond,
        "second" => Second,
        "minute" => Minute,
        "hour" => Hour,
        "day" => Day,
        "weekday" => Weekday,
        "weekendDay" => WeekendDay,
        "week" => Week,
        "month" => Month,
        "quarter" => Quarter,
        "year" => Year,
        "decade" => Decade,
        "century" => Century,
        "millennium" => Millennium,
        other => panic!("unrecognized test unit: {other}"),
    }
}

fn weekday(value: &V) -> Weekday {
    Weekday::from_sunday_zero_offset(value.int().try_into().unwrap()).unwrap()
}

fn zone(value: &V) -> TimeZone {
    let name = value.str();
    if name.starts_with(['+', '-']) {
        common::parse_zoned(&format!("2024-01-01T00:00:00{name}"))
            .time_zone()
            .clone()
    } else {
        TimeZone::get(name).unwrap()
    }
}

fn encoded_date(date: ZonedDateTime) -> V {
    assert_eq!(date.subsec_nanosecond() % 1_000, 0);
    V::Date(format(&date, r"Y-m-d\TH:i:s.uP[e]").unwrap())
}

fn php_unit_error(error: laravel_rust_format_core::Error) -> V {
    V::Error {
        class: r"Carbon\Exceptions\UnknownUnitException".to_owned(),
        message: error.to_string(),
    }
}

fn date_or_unit_error(value: Result<ZonedDateTime>) -> V {
    match value {
        Ok(date) => encoded_date(date),
        Err(error) => php_unit_error(error),
    }
}

fn expected_float(value: Result<f64>) -> V {
    let value = value.unwrap();
    V::Float(value)
}

macro_rules! dispatch {
    ($fn_name:expr, $args:tt, $convert:expr; $($f:ident),+ $(,)?) => {
        match $fn_name {
            $(stringify!($f) => Some($convert($f$args)),)+
            _ => None,
        }
    };
}

fn differences(case: &Case, a: &ZonedDateTime) -> Option<V> {
    let name = case.func.as_str();
    if !name.starts_with("diff_in_") {
        return None;
    }
    let b = case.arg(1).zoned();
    let options = |absolute, utc| {
        DifferenceOptions::default()
            .absolute(case.opt(absolute).is_some_and(V::bool))
            .utc(case.opt(utc).is_some_and(V::bool))
    };
    if name == "diff_in_unit" {
        return Some(match diff_in_unit(a, &b, unit(case.arg(2)), options(3, 4)) {
            Ok(value) => V::Float(value),
            Err(error) => php_unit_error(error),
        });
    }
    if case.opt(2).is_none() {
        return dispatch!(name, (a, &b), expected_float;
            diff_in_microseconds, diff_in_milliseconds, diff_in_seconds, diff_in_minutes, diff_in_hours
        )
        .or_else(|| {
            dispatch!(name, (a, &b), |x: Result<f64>| V::Float(x.unwrap());
                diff_in_days, diff_in_weeks, diff_in_months, diff_in_quarters, diff_in_years
            )
        })
        .or_else(|| {
            dispatch!(name, (a, &b), |x: Result<i64>| V::Int(x.unwrap());
                diff_in_weekdays, diff_in_weekend_days
            )
        });
    }
    let options = options(2, 3);
    Some(match name {
        "diff_in_microseconds" => V::Float(diff_in_microseconds_with(a, &b, options).unwrap()),
        "diff_in_milliseconds" => V::Float(diff_in_milliseconds_with(a, &b, options).unwrap()),
        "diff_in_seconds" => V::Float(diff_in_seconds_with(a, &b, options).unwrap()),
        "diff_in_minutes" => V::Float(diff_in_minutes_with(a, &b, options).unwrap()),
        "diff_in_hours" => V::Float(diff_in_hours_with(a, &b, options).unwrap()),
        "diff_in_days" => V::Float(diff_in_days_with(a, &b, options).unwrap()),
        "diff_in_weeks" => V::Float(diff_in_weeks_with(a, &b, options).unwrap()),
        "diff_in_months" => V::Float(diff_in_months_with(a, &b, options).unwrap()),
        "diff_in_quarters" => V::Float(diff_in_quarters_with(a, &b, options).unwrap()),
        "diff_in_years" => V::Float(diff_in_years_with(a, &b, options).unwrap()),
        "diff_in_weekdays" => V::Int(diff_in_weekdays_with(a, &b, options).unwrap()),
        "diff_in_weekend_days" => V::Int(diff_in_weekend_days_with(a, &b, options).unwrap()),
        _ => return None,
    })
}

fn arithmetic(case: &Case, a: &ZonedDateTime) -> Option<V> {
    let name = case.func.as_str();
    if !name.starts_with("add_") && !name.starts_with("sub_") {
        return None;
    }
    match name {
        "add_span" | "sub_span" => {
            let span: Span = case.arg(1).str().parse().unwrap();
            let value = if name == "add_span" {
                add_span(a, span)
            } else {
                sub_span(a, span)
            };
            return Some(encoded_date(value.unwrap()));
        }
        "add_unit" | "sub_unit" => {
            let unit = unit(case.arg(1));
            let amount = case.arg(2).number();
            let overflow = case.opt(3).is_none_or(V::bool);
            let value = match (name, overflow) {
                ("add_unit", true) => add_unit(a, unit, amount),
                ("sub_unit", true) => sub_unit(a, unit, amount),
                ("add_unit", false) => add_unit_with_overflow(a, unit, amount, false),
                _ => sub_unit_with_overflow(a, unit, amount, false),
            };
            return Some(encoded_date(value.unwrap()));
        }
        _ => {}
    }
    let amount = case.arg(1).number();
    dispatch!(name, (a, amount), |x: Result<ZonedDateTime>| encoded_date(x.unwrap());
        add_microseconds, add_milliseconds, add_seconds, add_minutes, add_hours,
        add_days, add_weekdays, add_weeks, add_months, add_quarters, add_years,
        add_decades, add_centuries, add_millennia,
        sub_microseconds, sub_milliseconds, sub_seconds, sub_minutes, sub_hours,
        sub_days, sub_weekdays, sub_weeks, sub_months, sub_quarters, sub_years,
        sub_decades, sub_centuries, sub_millennia,
        add_months_no_overflow, add_months_with_overflow, sub_months_no_overflow, sub_months_with_overflow,
        add_quarters_no_overflow, add_quarters_with_overflow, sub_quarters_no_overflow, sub_quarters_with_overflow,
        add_years_no_overflow, add_years_with_overflow, sub_years_no_overflow, sub_years_with_overflow,
        add_decades_no_overflow, add_decades_with_overflow, sub_decades_no_overflow, sub_decades_with_overflow,
        add_centuries_no_overflow, add_centuries_with_overflow, sub_centuries_no_overflow, sub_centuries_with_overflow,
        add_millennia_no_overflow, add_millennia_with_overflow, sub_millennia_no_overflow, sub_millennia_with_overflow
    )
}

fn boundaries(case: &Case, a: &ZonedDateTime) -> Option<V> {
    let name = case.func.as_str();
    match name {
        "start_of_unit" => return Some(date_or_unit_error(start_of_unit(a, unit(case.arg(1))))),
        "end_of_unit" => return Some(date_or_unit_error(end_of_unit(a, unit(case.arg(1))))),
        "start_of_week_on" => return Some(encoded_date(start_of_week_on(a, weekday(case.arg(1))).unwrap())),
        "end_of_week_on" => return Some(encoded_date(end_of_week_on(a, weekday(case.arg(1))).unwrap())),
        _ => {}
    }
    dispatch!(name, (a), |x: Result<ZonedDateTime>| encoded_date(x.unwrap());
        start_of_millisecond, start_of_second, start_of_minute, start_of_hour,
        start_of_day, start_of_week, start_of_month, start_of_quarter, start_of_year,
        start_of_decade, start_of_century, start_of_millennium,
        end_of_millisecond, end_of_second, end_of_minute, end_of_hour, end_of_day,
        end_of_week, end_of_month, end_of_quarter, end_of_year, end_of_decade,
        end_of_century, end_of_millennium
    )
}

fn properties(case: &Case, a: &ZonedDateTime) -> Option<V> {
    let name = case.func.as_str();
    match name {
        "age" => return Some(V::Int(age(a, case.now_zoned()).unwrap())),
        "local" => return Some(V::Bool(local(a, &zone(case.arg(1))).unwrap())),
        "offset_hours" => {
            let value = offset_hours(a).unwrap();
            return Some(if value.fract() == 0.0 {
                V::Int(value as i64)
            } else {
                V::Float(value)
            });
        }
        "timestamp_float" => return Some(V::Float(timestamp_float(a).unwrap())),
        _ => {}
    }
    dispatch!(name, (a), |x: Result<_>| V::Int(i64::from(x.unwrap()));
        year, month, day, hour, minute, second, micro, milli, day_of_week, day_of_week_iso,
        day_of_year, week_of_year, iso_week, iso_week_year, week_of_month, week_number_in_month,
        quarter, days_in_month, days_in_year, days_in_quarter,
        offset, decade, century, millennium
    )
    .or_else(|| dispatch!(name, (a), |x: Result<_>| V::Int(x.unwrap()); timestamp, timestamp_ms))
    .or_else(|| dispatch!(name, (a), |x: Result<_>| V::Bool(x.unwrap()); dst, utc))
    .or_else(|| dispatch!(name, (a), |x: Result<_>| V::Str(x.unwrap()); timezone_name, tz_abbreviation))
}

fn relative(case: &Case, a: &ZonedDateTime) -> Option<V> {
    let now = case.now.as_ref().map(|_| case.now_zoned())?;
    let name = case.func.as_str();
    let result_bool = |x: Result<bool>| V::Bool(x.unwrap());
    match name {
        "is_current_unit" => return Some(result_bool(is_current_unit(a, &now, unit(case.arg(1))))),
        "is_next_unit" => return Some(result_bool(is_next_unit(a, &now, unit(case.arg(1))))),
        "is_last_unit" => return Some(result_bool(is_last_unit(a, &now, unit(case.arg(1))))),
        _ => {}
    }
    dispatch!(name, (a, &now), result_bool;
        is_today, is_past, is_future, is_now_or_future, is_now_or_past, is_current_microsecond,
        is_current_millisecond, is_current_second, is_current_minute, is_current_hour, is_current_day,
        is_current_week, is_current_month, is_current_quarter, is_current_year,
        is_current_decade, is_current_century, is_current_millennium
    )
    .or_else(|| {
        dispatch!(name, (a, &now), result_bool;
            is_tomorrow, is_yesterday, is_next_microsecond, is_next_millisecond, is_next_second,
            is_next_minute, is_next_hour, is_next_day, is_next_week, is_next_month, is_next_quarter,
            is_next_year, is_next_decade, is_next_century, is_next_millennium,
            is_last_microsecond, is_last_millisecond, is_last_second, is_last_minute, is_last_hour,
            is_last_day, is_last_week, is_last_month, is_last_quarter, is_last_year, is_last_decade,
            is_last_century, is_last_millennium
        )
    })
}

fn comparison(case: &Case, a: &ZonedDateTime) -> Option<V> {
    let name = case.func.as_str();
    let unary = dispatch!(name, (a), |x: Result<_>| V::Bool(x.unwrap());
        is_monday, is_tuesday, is_wednesday, is_thursday, is_friday, is_saturday, is_sunday,
        is_weekday, is_weekend, is_leap_year, is_long_year, is_long_iso_year, is_last_of_month,
        is_start_of_day, is_end_of_day
    );
    if unary.is_some() {
        return unary;
    }
    match name {
        "is_start_of_day_with_precision" => {
            return Some(V::Bool(is_start_of_day_with_precision(a, case.arg(1).bool()).unwrap()));
        }
        "is_end_of_day_with_precision" => {
            return Some(V::Bool(is_end_of_day_with_precision(a, case.arg(1).bool()).unwrap()));
        }
        "is_start_of_day_with_interval" => {
            return Some(V::Bool(
                is_start_of_day_with_interval(a, case.arg(1).str().parse().unwrap()).unwrap(),
            ));
        }
        "is_end_of_day_with_interval" => {
            return Some(V::Bool(
                is_end_of_day_with_interval(a, case.arg(1).str().parse().unwrap()).unwrap(),
            ));
        }
        _ => {}
    }
    let b = match case.opt(1) {
        Some(V::Date(_)) => case.arg(1).zoned(),
        _ => return None,
    };
    let value = match name {
        "is_same_unit" => match is_same_unit(a, &b, unit(case.arg(2))) {
            Ok(value) => V::Bool(value),
            Err(error) => V::Error {
                class: r"Carbon\Exceptions\BadComparisonUnitException".to_owned(),
                message: error.to_string(),
            },
        },
        "is_same_month_with_year" => V::Bool(is_same_month_with_year(a, &b, case.arg(2).bool()).unwrap()),
        "is_same_quarter_with_year" => V::Bool(is_same_quarter_with_year(a, &b, case.arg(2).bool()).unwrap()),
        "between" => V::Bool(between(a, &b, case.arg(2).zoned(), case.arg(3).bool()).unwrap()),
        "between_included" => V::Bool(between_included(a, &b, case.arg(2).zoned()).unwrap()),
        "between_excluded" => V::Bool(between_excluded(a, &b, case.arg(2).zoned()).unwrap()),
        "closest" => encoded_date(closest(a, &b, case.arg(2).zoned()).unwrap()),
        "farthest" => encoded_date(farthest(a, &b, case.arg(2).zoned()).unwrap()),
        "average" => encoded_date(average(a, &b).unwrap()),
        "min" => encoded_date(min(a, &b).unwrap()),
        "max" => encoded_date(max(a, &b).unwrap()),
        _ => {
            return dispatch!(name, (a, &b), |x: Result<_>| V::Bool(x.unwrap());
                eq, ne, gt, gte, lt, lte, is_birthday, is_same_microsecond, is_same_millisecond,
                is_same_second, is_same_minute, is_same_hour, is_same_day, is_same_week,
                is_same_month, is_same_quarter, is_same_year, is_same_decade, is_same_century,
                is_same_millennium
            );
        }
    };
    Some(value)
}

fn modifiers(case: &Case, a: &ZonedDateTime) -> Option<V> {
    let name = case.func.as_str();
    let value = match name {
        "copy" => return Some(encoded_date(copy(a).unwrap())),
        "set_timezone" => return Some(encoded_date(set_timezone(a, zone(case.arg(1))).unwrap())),
        "set_date" => set_date(a, case.arg(1).int(), case.arg(2).int(), case.arg(3).int()),
        "set_iso_date" => set_iso_date(a, case.arg(1).int(), case.arg(2).int(), case.arg(3).int()),
        "set_time" => set_time(
            a,
            case.arg(1).int(),
            case.arg(2).int(),
            case.arg(3).int(),
            case.arg(4).int(),
        ),
        "next" => next(a, weekday(case.arg(1))),
        "previous" => previous(a, weekday(case.arg(1))),
        "first_of_month" => first_of_month(a, case.opt(1).map(weekday)),
        "last_of_month" => last_of_month(a, case.opt(1).map(weekday)),
        "first_of_quarter" => first_of_quarter(a, case.opt(1).map(weekday)),
        "last_of_quarter" => last_of_quarter(a, case.opt(1).map(weekday)),
        "first_of_year" => first_of_year(a, case.opt(1).map(weekday)),
        "last_of_year" => last_of_year(a, case.opt(1).map(weekday)),
        "nth_of_month" | "nth_of_quarter" | "nth_of_year" => {
            let n = case.arg(1).int();
            let day = weekday(case.arg(2));
            let result = match name {
                "nth_of_month" => nth_of_month(a, n, day),
                "nth_of_quarter" => nth_of_quarter(a, n, day),
                _ => nth_of_year(a, n, day),
            };
            return Some(result.unwrap().map_or(V::Bool(false), encoded_date));
        }
        _ => return None,
    };
    Some(encoded_date(value.unwrap()))
}

#[test]
fn carbon_calendar_matches_php() {
    run_group("carbon_calendar", |case, _runtime| {
        let a = case.arg(0).zoned();
        arithmetic(case, &a)
            .or_else(|| differences(case, &a))
            .or_else(|| boundaries(case, &a))
            .or_else(|| properties(case, &a))
            .or_else(|| relative(case, &a))
            .or_else(|| comparison(case, &a))
            .or_else(|| modifiers(case, &a))
            .map_or_else(|| unknown(case), Ok)
    });
}
