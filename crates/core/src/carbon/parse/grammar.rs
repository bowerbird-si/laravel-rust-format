//! Shared free-form grammar, based on the PHP date/time formats manual and PHP oracle cases.
//!
//! | Rust | PHP |
//! | --- | --- |
//! | [parse] | `CarbonImmutable::parse($text, $tz)` with a clock |
//! | [modify] | `$date->modify($text)` |

mod tokens;

use std::sync::LazyLock;

use jiff::civil::{Date, DateTime, Time};
use jiff::fmt::temporal::DateTimeParser;
use jiff::tz::{AmbiguousOffset, Offset, TimeZone};
use jiff::{SignedDuration, Span, Timestamp, ZonedDateTime};

use super::{CarbonInput, date_error, localize, normalize_iso, parse_offset};
use crate::{Error, Result};
use tokens::{Calendar, Clock, TimeSyntax, Token, token};

/// Carbon's `CarbonImmutable::parse($text, $tz)` with an explicit clock.
///
/// Supports PHP calendar, time, zone and relative expressions. Clock-dependent expressions
/// use Carbon's frozen modification semantics. Also accepts RFC 9557 zone annotations.
/// Fractions have microsecond precision.
///
/// ```
/// use jiff::{civil::date, tz::TimeZone};
/// use laravel_rust_format_core::carbon::parse;
/// let result = parse("next friday noon", &TimeZone::UTC, date(2024, 1, 31)).unwrap();
/// assert_eq!(result.datetime().to_string(), "2024-02-02T12:00:00");
/// ```
pub fn parse(text: &str, tz: &TimeZone, now: impl CarbonInput) -> Result<ZonedDateTime> {
    static ISO: DateTimeParser = DateTimeParser::new();
    if text.trim_end().ends_with(']') {
        let (iso, leap_second) = normalize_iso(text.trim())?;
        let date = ISO.parse_zoned_datetime(iso.as_ref()).map_err(date_error)?;
        let date = date.checked_add(leap_second).map_err(date_error)?;
        return truncate_micros(date).ok_or_else(invalid_date);
    }
    if let Some(epoch) = text.strip_prefix('@') {
        return carbon_epoch(epoch).ok_or_else(invalid_date);
    }
    if !text.is_empty()
        && !(text.len() <= 14 && text.bytes().all(|byte| byte.is_ascii_digit()))
        && let Ok(value) = text.trim().parse::<f64>()
        && value.is_finite()
    {
        return carbon_epoch(text).ok_or_else(invalid_date);
    }
    let expression = Expression::read(text, Mode::Create).ok_or_else(invalid_date)?;
    let now = if expression.calendar.is_full() {
        Timestamp::UNIX_EPOCH.to_zoned_datetime(tz.clone())
    } else {
        now.to_zoned_datetime()?.with_time_zone(tz.clone())
    };
    if expression.depends_on_clock() {
        let modified = expression.apply(&now, Mode::Modify).ok_or_else(invalid_date)?;
        // Carbon serializes the mocked result to a civil datetime and constructs it again.
        localize(modified.datetime(), tz)
    } else {
        expression.apply(&now, Mode::Create).ok_or_else(invalid_date)
    }
}

// Carbon 3.15.1 Timestamp.php (MIT) reads each numeric chunk of the string after @.
fn carbon_epoch(text: &str) -> Option<ZonedDateTime> {
    let sign = if text.starts_with('-') { -1 } else { 1 };
    let mut seconds = 0_i64;
    let mut fraction = 0.0;
    for chunk in text.split(|c: char| !c.is_ascii_digit() && c != '.') {
        let mut parts = chunk.split('.');
        if let Some(whole) = parts.next().filter(|part| !part.is_empty()) {
            seconds = seconds.checked_add(whole.parse::<i64>().ok()?)?;
        }
        if let Some(decimal) = parts.next().filter(|part| !part.is_empty()) {
            fraction += format!("0.{decimal}").parse::<f64>().ok()?;
        }
    }
    let micros = (fraction * 1_000_000.0).round() as i64;
    let seconds = seconds.checked_add(micros / 1_000_000)?.checked_mul(i64::from(sign))?;
    Timestamp::new(seconds, sign * (micros % 1_000_000) as i32 * 1000)
        .ok()
        .map(|timestamp| timestamp.to_zoned_datetime(TimeZone::UTC))
}

/// Carbon's `$date->modify($text)`. Returns the modified date, leaving the input unchanged.
///
/// Date-only strings preserve the clock time. Embedded zone names and offsets do not change
/// the receiver's zone, except for the special `@timestamp` syntax, which uses UTC.
///
/// ```
/// use jiff::civil::date;
/// use laravel_rust_format_core::carbon::modify;
/// let result = modify(date(2024, 1, 31).at(8, 15, 0, 0), "+1 month").unwrap();
/// assert_eq!(result.datetime().to_string(), "2024-03-02T08:15:00");
/// ```
pub fn modify(date: impl CarbonInput, text: &str) -> Result<ZonedDateTime> {
    let now = date.to_zoned_datetime()?;
    Expression::read(text, Mode::Modify)
        .and_then(|expression| expression.apply(&now, Mode::Modify))
        .ok_or_else(invalid_date)
}

pub(crate) fn parse_date_create(text: &str, tz: &TimeZone, now: impl CarbonInput) -> Option<ZonedDateTime> {
    let expression = Expression::read(text, Mode::Create)?;
    let now = now.to_zoned_datetime().ok()?.with_time_zone(tz.clone());
    if text.is_empty() {
        return truncate_micros(now);
    }
    expression.apply(&now, Mode::Create)
}

pub(crate) fn parse_strtotime(text: &str, tz: &TimeZone, now: impl CarbonInput) -> Option<i64> {
    let expression = Expression::read(text, Mode::Timestamp)?;
    let base = now.to_zoned_datetime().ok()?;
    let timestamp = Timestamp::from_second(timestamp_seconds(base.timestamp())).ok()?;
    let now = timestamp.to_zoned_datetime(tz.clone());
    let date = expression.apply(&now, Mode::Timestamp)?;
    Some(timestamp_seconds(date.timestamp()))
}

fn timestamp_seconds(timestamp: Timestamp) -> i64 {
    timestamp.as_second() - i64::from(timestamp.subsec_nanosecond() < 0)
}

fn truncate_micros(date: ZonedDateTime) -> Option<ZonedDateTime> {
    let remainder = date.subsec_nanosecond() % 1000;
    date.checked_sub(SignedDuration::from_nanos(i64::from(remainder))).ok()
}

fn invalid_date() -> Error {
    Error::invalid_argument("invalid date or time expression")
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Create,
    Modify,
    Timestamp,
}

#[derive(Default)]
struct Expression {
    calendar: Calendar,
    time: Option<Clock>,
    has_calendar: bool,
    has_time: bool,
    inherit_micros: bool,
    partial_date_seconds: bool,
    zone_count: u8,
    zone: Option<TimeZone>,
    epoch: bool,
    relative: Relative,
}

#[derive(Default)]
struct Relative {
    years: i64,
    months: i64,
    days: i64,
    hours: i64,
    minutes: i64,
    seconds: i64,
    micros: i64,
    weekdays: Option<i64>,
    weekday: Option<i64>,
    strict_weekday: bool,
    week_boundary: bool,
    month_boundary: Option<MonthBoundary>,
}

#[derive(Clone, Copy)]
enum MonthBoundary {
    First,
    Last,
    Weekday(Weekday),
}

#[derive(Clone, Copy)]
struct Weekday {
    day: i64,
    occurrence: i64,
    strict: bool,
}

impl Expression {
    fn read(text: &str, mode: Mode) -> Option<Self> {
        if text.is_empty() && mode == Mode::Create {
            return Some(Self::default());
        }
        let mut rest = text.trim_matches(space);
        if rest.is_empty() {
            return None;
        }
        let mut expression = Self::default();
        while !rest.is_empty() {
            let (len, token) = token(rest, expression.has_time, expression.zone_count > 0)?;
            if expression.partial_date_seconds && rest.starts_with(['+', '-']) && matches!(token, Token::Relative(..)) {
                return None;
            }
            expression.partial_date_seconds = false;
            expression.accept(token)?;
            rest = rest[len..].trim_start_matches(space);
        }
        Some(expression)
    }

    fn accept(&mut self, token: Token) -> Option<()> {
        match token {
            Token::Nothing => {}
            Token::Date(calendar) => {
                if self.has_calendar {
                    return None;
                }
                self.calendar = calendar;
                self.has_calendar = true;
            }
            Token::DateTime(calendar, clock) => {
                self.accept(Token::Date(calendar))?;
                self.accept(Token::Time(clock, TimeSyntax::Standard))?;
            }
            Token::IsoWeek(calendar, days) => {
                self.accept(Token::Date(calendar))?;
                self.relative.add(Unit::Day, days)?;
            }
            Token::Year(year) => self.calendar.year = Some(year),
            Token::Time(clock, syntax) => {
                if self.has_time {
                    return None;
                }
                if self.calendar.month_first
                    && matches!(
                        syntax,
                        TimeSyntax::IncompatibleWithPartialDate | TimeSyntax::CompactMinuteWithSeparator
                    )
                {
                    return None;
                }
                self.partial_date_seconds =
                    self.calendar.month_first && matches!(syntax, TimeSyntax::PartialDateSeconds);
                self.inherit_micros = matches!(
                    syntax,
                    TimeSyntax::CompactMinute | TimeSyntax::CompactMinuteWithSeparator
                );
                self.time = Some(clock);
                self.has_time = true;
            }
            Token::Zone(zone) => {
                if self.zone_count >= 2 {
                    return None;
                }
                self.zone_count += 1;
                if self.zone.is_none() {
                    self.zone = zone;
                }
            }
            Token::Epoch(seconds, micros) => {
                if self.epoch || self.zone_count >= 2 {
                    return None;
                }
                self.calendar = Calendar::full(1970, 1, 1);
                self.has_calendar = true;
                self.reset_time(0);
                self.zone = Some(TimeZone::UTC);
                self.zone_count += 1;
                self.epoch = true;
                self.relative.add(Unit::Second, seconds)?;
                self.relative.add(Unit::Microsecond, micros)?;
            }
            Token::Reset(days, hour) => {
                self.reset_time(hour);
                self.has_time = hour != 0;
                self.relative.add(Unit::Day, days)?;
            }
            Token::Boundary(boundary) => {
                if matches!(boundary, MonthBoundary::Weekday(_)) {
                    self.reset_time(0);
                }
                self.relative.month_boundary = Some(boundary);
            }
            Token::Weekday(weekday, reset) => {
                let weeks = if weekday.occurrence > 0 {
                    weekday.occurrence - 1
                } else {
                    weekday.occurrence
                };
                self.relative.add(Unit::Week, weeks)?;
                self.relative.weekday = Some((weekday.day + 1) % 7);
                self.relative.strict_weekday = weekday.strict;
                if reset {
                    self.reset_time(0);
                }
            }
            Token::Week(value) => {
                self.relative.add(Unit::Week, value)?;
                self.relative.week_boundary = true;
            }
            Token::Relative(unit, value, reset) => {
                self.relative.add(unit, value)?;
                if reset {
                    self.reset_time(0);
                }
            }
            Token::Ago => self.relative.negate()?,
        }
        Some(())
    }

    fn reset_time(&mut self, hour: i64) {
        self.time = Some(Clock {
            seconds: hour * 3600,
            micros: 0,
        });
        self.has_time = false;
        self.inherit_micros = false;
    }

    fn depends_on_clock(&self) -> bool {
        static PROBE: LazyLock<[ZonedDateTime; 2]> = LazyLock::new(|| {
            [
                Timestamp::from_second(946_684_800),
                Timestamp::from_second(1_009_238_400),
            ]
            .map(|timestamp| {
                timestamp
                    .unwrap_or(Timestamp::UNIX_EPOCH)
                    .to_zoned_datetime(TimeZone::UTC)
            })
        });
        !self.calendar.is_full() && self.apply(&PROBE[0], Mode::Modify) != self.apply(&PROBE[1], Mode::Modify)
    }

    fn apply(&self, now: &ZonedDateTime, mode: Mode) -> Option<ZonedDateTime> {
        let zone = match mode {
            Mode::Modify if !self.epoch => now.time_zone(),
            _ => self.zone.as_ref().unwrap_or_else(|| now.time_zone()),
        };
        let default = if mode == Mode::Create {
            now.with_time_zone(zone.clone()).datetime()
        } else {
            now.datetime()
        };
        let mut clock = self.time.unwrap_or_else(|| {
            if mode != Mode::Modify && self.has_calendar {
                Clock::default()
            } else {
                let mut clock = Clock::from(default.time());
                if mode != Mode::Modify && self.calendar.year.is_some() {
                    clock.micros = 0;
                }
                clock
            }
        });
        if mode == Mode::Modify && self.inherit_micros {
            clock.micros = Clock::from(default.time()).micros;
        }
        let (year, month, day) = self.calendar.fields(default);
        let date = self.relative.date(year, month, day, clock)?;
        let ambiguous = zone.to_ambiguous_zoned_datetime(date);
        if mode != Mode::Modify && self.zone.is_some() {
            return ambiguous.compatible().ok();
        }
        if mode == Mode::Modify
            && let AmbiguousOffset::Fold { before, after } = ambiguous.offset()
        {
            if now.offset() == before {
                return ambiguous.earlier().ok();
            }
            if now.offset() == after {
                return ambiguous.later().ok();
            }
        }
        localize(date, zone).ok()
    }
}

#[derive(Clone, Copy)]
enum Unit {
    Year,
    Month,
    Week,
    Fortnight,
    Day,
    Hour,
    Minute,
    Second,
    Millisecond,
    Microsecond,
    Weekday,
}

impl Relative {
    fn add(&mut self, unit: Unit, value: i64) -> Option<()> {
        let (field, scale) = match unit {
            Unit::Year => (&mut self.years, 1),
            Unit::Month => (&mut self.months, 1),
            Unit::Week => (&mut self.days, 7),
            Unit::Fortnight => (&mut self.days, 14),
            Unit::Day => (&mut self.days, 1),
            Unit::Hour => (&mut self.hours, 1),
            Unit::Minute => (&mut self.minutes, 1),
            Unit::Second => (&mut self.seconds, 1),
            Unit::Millisecond => (&mut self.micros, 1000),
            Unit::Microsecond => (&mut self.micros, 1),
            Unit::Weekday => {
                self.weekdays = Some(value);
                return Some(());
            }
        };
        *field = field.checked_add(value.checked_mul(scale)?)?;
        Some(())
    }

    fn negate(&mut self) -> Option<()> {
        for field in [
            &mut self.years,
            &mut self.months,
            &mut self.days,
            &mut self.hours,
            &mut self.minutes,
            &mut self.seconds,
            &mut self.micros,
        ] {
            *field = field.checked_neg()?;
        }
        if let Some(weekday) = &mut self.weekday {
            *weekday = -*weekday;
        }
        if let Some(weekdays) = &mut self.weekdays {
            *weekdays = weekdays.checked_neg()?;
        }
        Some(())
    }

    fn date(&self, year: i64, month: i64, day: i64, clock: Clock) -> Option<DateTime> {
        let start = month_start(year, month)?;
        let initial_day = match self.month_boundary {
            Some(MonthBoundary::First | MonthBoundary::Weekday(_)) => 1,
            Some(MonthBoundary::Last) => i64::from(start.days_in_month()),
            None => day,
        };
        // Normalize absolute clock overflow before applying relative months and years.
        let carry = clock.seconds.div_euclid(86_400);
        let mut date = add_days(start, initial_day.checked_sub(1)?.checked_add(carry)?)?;
        if self.week_boundary {
            let target = self.weekday.map_or(0, |weekday| (weekday.abs() + 6) % 7);
            date = add_days(date, target - weekday_index(date))?;
        } else if let Some(weekday) = self.weekday {
            let today = (weekday_index(date) + 1) % 7;
            let days = if weekday < 0 {
                weekday.abs() - today - 7
            } else {
                let ahead = (weekday - today).rem_euclid(7);
                if ahead == 0 && self.strict_weekday { 7 } else { ahead }
            };
            date = add_days(date, days)?;
        }

        let year = i64::from(date.year()).checked_add(self.years)?;
        let month = i64::from(date.month()).checked_add(self.months)?;
        let target = month_start(year, month)?;
        let day = match self.month_boundary {
            Some(MonthBoundary::First) => 0,
            Some(MonthBoundary::Last) => i64::from(target.days_in_month()) - 1,
            Some(MonthBoundary::Weekday(weekday)) => weekday.in_month(target)?.checked_add(self.days)?,
            None => (i64::from(date.day()) - 1).checked_add(self.days)?,
        };
        let date = add_days(target, day)?;
        let seconds = self
            .hours
            .checked_mul(3600)?
            .checked_add(self.minutes.checked_mul(60)?)?
            .checked_add(self.seconds)?
            .checked_add(clock.seconds.rem_euclid(86_400))?;
        let micros = clock.micros.checked_add(self.micros)?;
        let time = date
            .to_datetime(Time::midnight())
            .checked_add(SignedDuration::from_secs(seconds))
            .ok()?
            .checked_add(SignedDuration::from_micros(micros))
            .ok()?;
        if let Some(weekdays) = self.weekdays {
            return Some(business_days(time.date(), weekdays)?.to_datetime(time.time()));
        }
        Some(time)
    }
}

impl Weekday {
    fn in_month(self, start: Date) -> Option<i64> {
        if self.occurrence < 0 {
            let last = i64::from(start.days_in_month()) - 1;
            let date = add_days(start, last)?;
            Some(last - (weekday_index(date) - self.day).rem_euclid(7))
        } else {
            Some((self.day - weekday_index(start)).rem_euclid(7) + 7 * (self.occurrence.max(1) - 1))
        }
    }
}

fn weekday_index(date: Date) -> i64 {
    i64::from(date.weekday().to_monday_zero_offset())
}

fn month_start(year: i64, month: i64) -> Option<Date> {
    let start = Date::new(i16::try_from(year).ok()?, 1, 1).ok()?;
    start
        .checked_add(Span::new().try_months(month.checked_sub(1)?).ok()?)
        .ok()
}

fn add_days(date: Date, days: i64) -> Option<Date> {
    date.checked_add(Span::new().try_days(days).ok()?).ok()
}

fn business_days(date: Date, count: i64) -> Option<Date> {
    let weekday = weekday_index(date);
    let weeks = count / 5;
    let tail = count % 5;
    let days = match (weekday, count.signum()) {
        (5 | 6, 0) => 7 - weekday,
        (5 | 6, 1) if tail == 0 => 4 - weekday,
        (5 | 6, 1) => 6 - weekday + tail,
        (5 | 6, -1) if tail == 0 => 7 - weekday,
        (5 | 6, -1) => 5 - weekday + tail,
        (_, _) if weekday + tail >= 5 => tail + 2,
        (_, _) if weekday + tail < 0 => tail - 2,
        _ => tail,
    };
    add_days(date, weeks.checked_mul(7)?.checked_add(days)?)
}

fn space(character: char) -> bool {
    matches!(character, ' ' | '\t' | '\r' | '\n' | '\0' | '\u{a0}' | '\u{202f}')
}

fn zone(name: &str) -> Option<TimeZone> {
    use std::collections::BTreeMap;
    static ZONES: LazyLock<BTreeMap<&str, i32>> = LazyLock::new(|| {
        include_str!("zones.txt")
            .lines()
            .filter_map(|line| {
                let (name, seconds) = line.split_once(' ')?;
                Some((name, seconds.parse().ok()?))
            })
            .collect()
    });
    let numeric = name.strip_prefix("GMT").unwrap_or(name);
    if numeric.starts_with(['+', '-']) {
        let digits = &numeric[1..];
        if let Some((hours, rest)) = digits.split_once(':') {
            let (minutes, seconds) = rest.split_once(':').unwrap_or((rest, "0"));
            if hours.parse::<u8>().ok()? > 24 || minutes.parse::<u8>().ok()? > 59 || seconds.parse::<u8>().ok()? > 60 {
                return None;
            }
        } else {
            let (minutes, seconds) = match digits.len() {
                3 | 4 => (&digits[digits.len() - 2..], "0"),
                6 => (&digits[2..4], &digits[4..]),
                _ => ("0", "0"),
            };
            if minutes.parse::<u8>().ok()? > 59 || seconds.parse::<u8>().ok()? > 60 {
                return None;
            }
        }
        return parse_offset(numeric).map(TimeZone::fixed);
    }
    let lowered = name.to_ascii_lowercase();
    if let Some(&seconds) = ZONES.get(lowered.as_str()) {
        return Offset::from_seconds(seconds).ok().map(TimeZone::fixed);
    }
    // Textual time zone identifiers start with a capitalized region. The rest can vary in case.
    let (region, _) = name.split_once('/')?;
    let (first, rest) = region.as_bytes().split_first()?;
    if first.is_ascii_uppercase() && !rest.is_empty() && rest.iter().all(u8::is_ascii_lowercase) {
        TimeZone::get(name).ok()
    } else {
        None
    }
}
