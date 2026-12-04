// Prefix recognizers read PHP's free-form tokens. The longest valid token wins,
// with table order resolving ties such as a dotted time versus a two-digit year.

use std::sync::LazyLock;

use jiff::civil::{Date, DateTime, Time};
use jiff::tz::TimeZone;
use pcre2::bytes::{Captures, Regex};

use super::{MonthBoundary, Unit, Weekday, weekday_index, zone};

pub(super) enum Token {
    Nothing,
    Date(Calendar),
    DateTime(Calendar, Clock),
    IsoWeek(Calendar, i64),
    Year(i64),
    Time(Clock, TimeSyntax),
    Zone(Option<TimeZone>),
    Epoch(i64, i64),
    Reset(i64, i64),
    Boundary(MonthBoundary),
    Weekday(Weekday, bool),
    Week(i64),
    Relative(Unit, i64, bool),
    Ago,
}

#[derive(Default)]
pub(super) struct Calendar {
    pub(super) year: Option<i64>,
    month: Option<i64>,
    day: Option<i64>,
    pub(super) month_first: bool,
}

impl Calendar {
    pub(super) fn full(year: i64, month: i64, day: i64) -> Self {
        Self {
            year: Some(year),
            month: Some(month),
            day: Some(day),
            month_first: false,
        }
    }

    pub(super) fn fields(&self, base: DateTime) -> (i64, i64, i64) {
        (
            self.year.unwrap_or_else(|| i64::from(base.year())),
            self.month.unwrap_or_else(|| i64::from(base.month())),
            self.day.unwrap_or_else(|| i64::from(base.day())),
        )
    }

    pub(super) fn is_full(&self) -> bool {
        self.year.is_some() && self.month.is_some() && self.day.is_some()
    }

    fn from_captures(captures: &Captures<'_>) -> Option<Self> {
        let year = match field(captures, "year") {
            Some(value) => Some(year(value)?),
            None => None,
        };
        let month = field(captures, "month").and_then(|value| bounded(value, 12).or_else(|| month_named(value)));
        let day = field(captures, "day").and_then(|value| bounded(value, 31));
        if month.is_none() || field(captures, "day").is_some() && day.is_none() {
            return None;
        }
        let day = day.or(year.map(|_| 1));
        Some(Self {
            year,
            month,
            day,
            month_first: false,
        })
    }
}

#[derive(Clone, Copy, Default)]
pub(super) struct Clock {
    pub(super) seconds: i64,
    pub(super) micros: i64,
}

#[derive(Clone, Copy)]
pub(super) enum TimeSyntax {
    Standard,
    CompactMinute,
    CompactMinuteWithSeparator,
    PartialDateSeconds,
    IncompatibleWithPartialDate,
}

impl From<Time> for Clock {
    fn from(time: Time) -> Self {
        Self {
            seconds: i64::from(time.hour()) * 3600 + i64::from(time.minute()) * 60 + i64::from(time.second()),
            micros: i64::from(time.subsec_nanosecond() / 1000),
        }
    }
}

impl Clock {
    fn from_captures(captures: &Captures<'_>) -> Option<Self> {
        let mut hour = bounded(field(captures, "hour")?, 24)?;
        let minute = field(captures, "minute").map_or(Some(0), |value| bounded(value, 59))?;
        let second = field(captures, "second").map_or(Some(0), |value| bounded(value, 60))?;
        if let Some(meridiem) = field(captures, "meridiem") {
            if !(1..=12).contains(&hour) {
                return None;
            }
            hour = hour % 12 + if meridiem.starts_with(['P', 'p']) { 12 } else { 0 };
        }
        let micros = field(captures, "fraction").map_or(Some(0), fraction)?;
        Some(Self {
            seconds: hour * 3600 + minute * 60 + second,
            micros,
        })
    }
}

type Match = (usize, Token);

fn compile(pattern: &str) -> Regex {
    Regex::new(pattern).unwrap_or_else(|error| panic!("invalid date grammar: {error}"))
}

macro_rules! grammar {
    ($name:ident = $pattern:literal) => {
        static $name: LazyLock<Regex> = LazyLock::new(|| compile($pattern));
    };
    ($name:ident, $($pattern:literal),+ $(,)?) => {
        static $name: LazyLock<Vec<Regex>> = LazyLock::new(|| {
            [$($pattern),+].into_iter().map(compile).collect()
        });
    };
}

grammar!(DASH_DATE = r"^(?<year>[+-]\d{4,19}|\d{3,4})-(?<month>\d{1,2})-(?<day>\d{1,2})(?!\d)");
grammar!(MONTH_DAY = r"(?i)^(?<month>[a-z]+)[ .\t]*(?<day>\d{1,2})(?:st|nd|rd|th)?(?![\d:t])");
grammar!(YEAR = r"^(?<year>[+-]\d{5,19}|\d{4})(?![\d:-])");
grammar!(EPOCH = r"^@(?<epoch>-?\d+)(?:\.(?<fraction>\d{1,6}))?(?![\d.])");
grammar!(
    EXIF = r"^(?<year>\d{4}):(?<month>\d{2}):(?<day>\d{2}) (?<hour>\d{2}):(?<minute>\d{2}):(?<second>\d{2})(?![\d.])"
);

grammar!(
    CALENDAR,
    // Basic calendar, ISO week dates and ISO ordinal dates.
    r"^(?<year>\d{4})(?<month>\d{2})(?<day>\d{2})(?!\d)",
    r"^(?<year>\d{4})-?W(?<week>0[1-9]|[1-4]\d|5[0-3])(?:-?(?<isoday>[0-7]))?(?!\d)",
    r"^(?<year>\d{4})\.?(?<ordinal>\d{3})(?!\d)",
    // Common separators. Dash-separated two-digit years go first unless the last field has four digits.
    r"^(?<year>\d{4})/(?<month>\d{1,2})/(?<day>\d{1,2})(?!\d)",
    r"^(?<day>\d{1,2})[.\t-](?<month>\d{1,2})[.-](?<year>\d{4})(?!\d)",
    r"^(?<year>\d{1,2})-(?<month>\d{1,2})-(?<day>\d{1,2})(?!\d)",
    r"^(?<day>\d{1,2})[.\t](?<month>\d{1,2})\.(?<year>\d{2})(?!\d)",
    r"^(?<month>\d{1,2})/(?<day>\d{1,2})(?:st|nd|rd|th)?/(?<year>\d{1,4})(?!\d)",
    r"^(?<month>\d{1,2})/(?<day>\d{1,2})(?:st|nd|rd|th)?(?![\d/])",
    r"^(?<year>\d{4})-(?<month>\d{1,2})(?![\d-])",
    // The separator after the CLF year is consumed here, leaving a regular time token.
    r"(?i)^(?<day>\d{1,2})(?:st|nd|rd|th)?/(?<month>[a-z]+)/(?<year>\d{4}):(?=\d)",
    r"(?i)^(?<day>\d{1,2})(?:st|nd|rd|th)?[ \t.-]*(?<month>[a-z]+)[ \t.-]*(?<year>\d{1,4})(?!\d|:)",
    r"(?i)^(?<month>[a-z]+)[ .\t-]*(?<day>\d{2})-(?<year>\d{1,4})(?!\d)",
    r"(?i)^(?<year>\d{1,4})-(?<month>[a-z]+)-(?<day>\d{2})(?!\d)",
    r"(?i)^(?<month>[a-z]+)[ .\t-]*(?<day>\d{1,2})(?:st|nd|rd|th)?[,. \t]+(?<year>\d{1,4})(?![\d:]|\.\d)",
    r"(?i)^(?<month>[a-z]+)[ .\t-]*(?<year>\d{4})(?!\d|:)",
    r"(?i)^(?<year>\d{4})[ .\t-]*(?<month>[a-z]+)(?![a-z])",
    r"(?i)^(?<day>\d{1,2})(?:st|nd|rd|th)?[ .\t-]*(?<month>[a-z]+)(?![a-z])",
    r"(?i)^(?<month>[a-z]+)(?![a-z])",
);

grammar!(
    CLOCK,
    r"(?i)^(?<hour>\d{1,2}):(?<minute>\d{2}):(?<second>\d{2})[.:](?<fraction>\d+)[ \t]*(?<meridiem>[ap]\.?m\.?)(?![a-z])",
    r"(?i)^(?<hour>\d{1,2})(?:[.:](?<minute>\d{2})(?:[.:](?<second>\d{2}))?)?[ \t]*(?<meridiem>[ap]\.?m\.?)(?![a-z])",
    r"(?i)^t?(?<hour>\d{1,2}):(?<minute>\d{1,2})(?:[.:](?<second>\d{1,2})(?:\.(?<fraction>\d+))?)?(?!\d)",
    r"(?i)^t?(?<hour>\d{1,2})\.(?<minute>\d{1,2})(?:[.:](?<second>\d{1,2})(?:\.(?<fraction>\d+))?)?(?!\d)",
    r"(?i)^t?(?<hour>\d{2})(?<minute>\d{2})(?<second>\d{2})(?!\d)",
    r"(?i)^t?(?<hour>\d{2})(?<minute>\d{2})(?!\d)",
    r"(?i)^t(?<hour>\d{2})(?!\d)",
);

grammar!(
    RELATIVE,
    r"(?i)^(?<pos>front|back)[ \t]+of[ \t]+(?<hour>\d{1,2})(?:[ \t]*(?<meridiem>[ap]\.?m\.?)(?![a-z]))?(?!\d)",
    r"(?i)^(?<amount>[a-z]+)[ \t]+(?<target>[a-z]+)[ \t]+(?<of>of)(?![a-z])",
    r"(?i)^(?<amount>[+-]?[ \t]*\d+)[ \t]*(?<target>[a-zµ]+)(?![a-zµ])",
    r"(?i)^(?<amount>[a-z]+)[ \t]+(?<target>[a-zµ]+)(?![a-zµ])",
    r"(?i)^(?<target>[a-z]+)(?![a-z])",
);

grammar!(
    ZONE,
    r"^(?<zone>(?:GMT)?[+-](?:\d{1,2}(?::\d{2}){1,2}|\d{1,6}))(?![\d:])",
    r"(?i)^\(?(?<zone>[a-z]{1,6})\)?",
    r"^(?<zone>[A-Z][a-z]+/[A-Za-z0-9_/]+(?:-[A-Za-z][A-Za-z0-9_/]*)*)",
);
grammar!(UNKNOWN_ZONE = r"(?i)^[a-z]{1,6}");

fn matches<'a>(regex: &Regex, input: &'a str) -> Option<(usize, Captures<'a>)> {
    let captures = regex.captures(input.as_bytes()).ok()??;
    let length = captures.get(0)?.end();
    Some((length, captures))
}

fn field<'a>(captures: &Captures<'a>, name: &str) -> Option<&'a str> {
    std::str::from_utf8(captures.name(name)?.as_bytes()).ok()
}

fn bounded(value: &str, max: i64) -> Option<i64> {
    let value = value.parse().ok()?;
    (0..=max).contains(&value).then_some(value)
}

fn year(value: &str) -> Option<i64> {
    let parsed = value.parse::<i64>().ok()?;
    Some(if value.len() <= 2 {
        parsed + if parsed < 70 { 2000 } else { 1900 }
    } else {
        parsed
    })
}

fn fraction(value: &str) -> Option<i64> {
    let length = value.len().min(6);
    Some(value.get(..length)?.parse::<i64>().ok()? * 10_i64.pow(6 - length as u32))
}

fn month_named(value: &str) -> Option<i64> {
    let month = match value.to_ascii_lowercase().as_str() {
        "jan" | "january" | "i" => 1,
        "feb" | "february" | "ii" => 2,
        "mar" | "march" | "iii" => 3,
        "apr" | "april" | "iv" => 4,
        "may" | "v" => 5,
        "jun" | "june" | "vi" => 6,
        "jul" | "july" | "vii" => 7,
        "aug" | "august" | "viii" => 8,
        "sep" | "sept" | "september" | "ix" => 9,
        "oct" | "october" | "x" => 10,
        "nov" | "november" | "xi" => 11,
        "dec" | "december" | "xii" => 12,
        _ => return None,
    };
    Some(month)
}

fn calendar(captures: &Captures<'_>, month_first: bool) -> Option<Token> {
    if let Some(week) = field(captures, "week") {
        let year = field(captures, "year")?.parse().ok()?;
        let jan4 = Date::new(year, 1, 4).ok()?;
        let day = field(captures, "isoday").map_or(Some(1), |value| bounded(value, 7))?;
        let days = (week.parse::<i64>().ok()? - 1) * 7 + day - 1 - weekday_index(jan4);
        return Some(Token::IsoWeek(Calendar::full(i64::from(year), 1, 1), days + 3));
    }
    if let Some(ordinal) = field(captures, "ordinal") {
        let year = field(captures, "year")?.parse().ok()?;
        let day = bounded(ordinal, 366)?;
        return (day != 0).then_some(Token::Date(Calendar::full(year, 1, day)));
    }
    let mut calendar = Calendar::from_captures(captures)?;
    // Roman months are recognized only as part of a calendar expression.
    if calendar.year.is_none()
        && calendar.day.is_none()
        && field(captures, "month")?
            .bytes()
            .all(|byte| matches!(byte.to_ascii_lowercase(), b'i' | b'v' | b'x'))
    {
        return None;
    }
    calendar.month_first = month_first;
    Some(Token::Date(calendar))
}

fn weekday(word: &str) -> Option<i64> {
    let index = match word {
        "mon" | "monday" | "mondays" => 0,
        "tue" | "tues" | "tuesday" | "tuesdays" => 1,
        "wed" | "wednesday" | "wednesdays" => 2,
        "thu" | "thur" | "thurs" | "thursday" | "thursdays" => 3,
        "fri" | "friday" | "fridays" => 4,
        "sat" | "saturday" | "saturdays" => 5,
        "sun" | "sunday" | "sundays" => 6,
        _ => return None,
    };
    Some(index)
}

fn ordinal(word: &str) -> Option<i64> {
    let occurrence = match word {
        "last" | "previous" => -1,
        "this" => 0,
        "first" | "next" => 1,
        "second" => 2,
        "third" => 3,
        "fourth" => 4,
        "fifth" => 5,
        "sixth" => 6,
        "seventh" => 7,
        "eighth" => 8,
        "ninth" => 9,
        "tenth" => 10,
        "eleventh" => 11,
        "twelfth" => 12,
        _ => return None,
    };
    Some(occurrence)
}

fn unit(word: &str) -> Option<Unit> {
    let unit = match word {
        "ms" => Unit::Millisecond,
        "µs" => Unit::Microsecond,
        _ => match word.strip_suffix('s').unwrap_or(word) {
            "year" => Unit::Year,
            "month" => Unit::Month,
            "week" => Unit::Week,
            "fortnight" | "forthnight" => Unit::Fortnight,
            "day" => Unit::Day,
            "hour" => Unit::Hour,
            "min" | "minute" => Unit::Minute,
            "sec" | "second" => Unit::Second,
            "msec" | "millisecond" => Unit::Millisecond,
            "µsec" | "usec" | "microsecond" => Unit::Microsecond,
            "weekday" => Unit::Weekday,
            _ => return None,
        },
    };
    Some(unit)
}

fn relative(captures: &Captures<'_>) -> Option<Token> {
    if let Some(position) = field(captures, "pos") {
        let clock = Clock::from_captures(captures)?;
        let adjustment = if position.eq_ignore_ascii_case("back") {
            900
        } else {
            -900
        };
        return Some(Token::Time(
            Clock {
                seconds: clock.seconds + adjustment,
                micros: 0,
            },
            TimeSyntax::Standard,
        ));
    }
    let target = field(captures, "target")?.to_ascii_lowercase();
    let day = weekday(&target);
    if let Some(amount) = field(captures, "amount") {
        let amount = amount.to_ascii_lowercase();
        let ordinal = ordinal(&amount);
        let value = ordinal.or_else(|| amount.replace([' ', '\t'], "").parse::<i64>().ok())?;
        let day = day.map(|day| Weekday {
            day,
            occurrence: value,
            strict: ordinal.is_some() && value > 0,
        });
        if field(captures, "of").is_some() {
            let boundary = match (amount.as_str(), target.as_str(), day) {
                ("first", "day", _) => MonthBoundary::First,
                ("last", "day", _) => MonthBoundary::Last,
                (_, _, Some(day)) if ordinal.is_some() => MonthBoundary::Weekday(day),
                _ => return None,
            };
            return Some(Token::Boundary(boundary));
        }
        if let Some(day) = day {
            return Some(Token::Weekday(day, ordinal.is_some()));
        }
        if target == "week" && matches!(amount.as_str(), "this" | "next" | "last" | "previous") {
            return Some(Token::Week(value));
        }
        let unit = unit(&target)?;
        return Some(Token::Relative(
            unit,
            value,
            matches!(unit, Unit::Weekday) && ordinal.is_some(),
        ));
    }
    Some(match target.as_str() {
        "now" => Token::Nothing,
        "midnight" | "today" => Token::Reset(0, 0),
        "noon" => Token::Reset(0, 12),
        "tomorrow" => Token::Reset(1, 0),
        "yesterday" => Token::Reset(-1, 0),
        "ago" => Token::Ago,
        _ => Token::Weekday(
            Weekday {
                day: day?,
                occurrence: 0,
                strict: false,
            },
            true,
        ),
    })
}

pub(super) fn token(input: &str, has_time: bool, can_ignore_zone: bool) -> Option<Match> {
    if input.starts_with([',', '.']) {
        return Some((1, Token::Nothing));
    }

    let mut best = None;
    let mut consider = |length, candidate| {
        if let Some(candidate) = candidate
            && best.as_ref().is_none_or(|(best_length, _)| length > *best_length)
        {
            best = Some((length, candidate));
        }
    };

    for regex in RELATIVE.iter() {
        if let Some((length, captures)) = matches(regex, input) {
            consider(length, relative(&captures));
        }
    }
    if let Some((length, captures)) = matches(&DASH_DATE, input) {
        consider(length, Some(Token::Date(Calendar::from_captures(&captures)?)));
    }
    if let Some((length, captures)) = matches(&EXIF, input) {
        consider(
            length,
            Some(Token::DateTime(
                Calendar::from_captures(&captures)?,
                Clock::from_captures(&captures)?,
            )),
        );
    }
    let year = matches(&YEAR, input).and_then(|(length, captures)| Some((length, year(field(&captures, "year")?)?)));
    if has_time && let Some((length, year)) = year {
        consider(length, Some(Token::Year(year)));
    }
    for (index, regex) in CLOCK.iter().enumerate() {
        if let Some((length, captures)) = matches(regex, input) {
            let time_text = &input[..length];
            let syntax = match index {
                4 if !input.starts_with(['T', 't']) => TimeSyntax::Standard,
                5 if !input.starts_with(['T', 't']) => TimeSyntax::CompactMinute,
                5 => TimeSyntax::CompactMinuteWithSeparator,
                2 if field(&captures, "second").is_some()
                    && time_text.matches(':').count() == 2
                    && field(&captures, "fraction").is_none()
                    && !input.starts_with(['T', 't']) =>
                {
                    TimeSyntax::PartialDateSeconds
                }
                2 | 3 if input.starts_with(['T', 't']) || field(&captures, "second").is_some() => {
                    TimeSyntax::IncompatibleWithPartialDate
                }
                4 | 6 => TimeSyntax::IncompatibleWithPartialDate,
                _ => TimeSyntax::Standard,
            };
            consider(
                length,
                Clock::from_captures(&captures).map(|clock| Token::Time(clock, syntax)),
            );
        }
    }
    for regex in CALENDAR.iter() {
        if let Some((length, captures)) = matches(regex, input) {
            consider(length, calendar(&captures, false));
        }
    }
    if let Some((length, captures)) = matches(&MONTH_DAY, input) {
        consider(length, calendar(&captures, true));
    }
    if let Some((length, year)) = year {
        consider(length, Some(Token::Year(year)));
    }
    if let Some((length, captures)) = matches(&EPOCH, input) {
        let epoch = field(&captures, "epoch")?;
        let seconds = epoch.parse().ok()?;
        let micros = field(&captures, "fraction").map_or(Some(0), fraction)?;
        consider(
            length,
            Some(Token::Epoch(
                seconds,
                if epoch.starts_with('-') { -micros } else { micros },
            )),
        );
    }
    for regex in ZONE.iter() {
        if let Some((length, captures)) = matches(regex, input) {
            let zone = field(&captures, "zone").and_then(zone);
            if zone.is_some() {
                consider(length, Some(Token::Zone(zone)));
            }
        }
    }
    if can_ignore_zone && let Some((length, _)) = matches(&UNKNOWN_ZONE, input) {
        consider(length, Some(Token::Zone(None)));
    }
    best
}
