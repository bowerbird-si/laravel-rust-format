use std::borrow::Cow;

use jiff::civil::{Date, DateTime, Time};
use jiff::fmt::temporal::{DateTimeParser, PiecesOffset};
use jiff::tz::{AmbiguousOffset, Offset, TimeZone};
use jiff::{SignedDuration, Span, Timestamp, ZonedDateTime};

use super::CarbonInput;
use crate::{Error, PhpNumber, Result};

static ISO: DateTimeParser = DateTimeParser::new();

/// Carbon's `Carbon::parse($text, $tz)` for ISO calendar dates and times, RFC 3339 offsets,
/// RFC 9557 zone annotations (a Jiff extension to PHP), and civil `Y-m-d H:i:s`.
/// Also accepts `now` (or an empty string), `today`, `tomorrow` and `yesterday`.
/// Embedded zones take precedence over `tz`. Fractions are truncated to microseconds.
///
/// ```
/// use jiff::{Timestamp, tz::TimeZone};
/// use laravel_rust_format_core::carbon::parse;
/// let paris = TimeZone::get("Europe/Paris").unwrap();
/// let date = parse("2024-02-29 12:45:00", &paris, Timestamp::UNIX_EPOCH).unwrap();
/// assert_eq!(date.offset().seconds(), 3600);
/// ```
pub fn parse(text: &str, tz: &TimeZone, now: impl CarbonInput) -> Result<ZonedDateTime> {
    let text = text.trim();
    let word = text.to_ascii_lowercase();
    let date = match word.as_str() {
        "" | "now" => now.to_zoned_datetime()?.with_time_zone(tz.clone()),
        "yesterday" | "today" | "tomorrow" => {
            let days = i32::from(word == "tomorrow") - i32::from(word == "yesterday");
            let date = now.to_zoned_datetime()?.with_time_zone(tz.clone()).date();
            let date = date.checked_add(Span::new().days(days)).map_err(date_error)?;
            localize(date.at(0, 0, 0, 0), tz)?
        }
        _ => {
            let (iso, leap_second) = normalize_iso(text)?;
            let pieces = ISO.parse_pieces(iso.as_ref()).map_err(date_error)?;
            if pieces.time_zone_annotation().is_some() {
                let zoned = ISO.parse_zoned_datetime(iso.as_ref()).map_err(date_error)?;
                zoned.checked_add(leap_second).map_err(date_error)?
            } else {
                let local = pieces.date().to_datetime(pieces.time().unwrap_or_else(Time::midnight));
                let zone = match pieces.offset() {
                    Some(PiecesOffset::Zulu) => TimeZone::UTC,
                    _ => pieces.to_numeric_offset().map_or_else(|| tz.clone(), TimeZone::fixed),
                };
                localize(local.checked_add(leap_second).map_err(date_error)?, &zone)?
            }
        }
    };
    let remainder = date.subsec_nanosecond() % 1000;
    date.checked_sub(SignedDuration::from_nanos(i64::from(remainder)))
        .map_err(date_error)
}

fn normalize_iso(text: &str) -> Result<(Cow<'_, str>, SignedDuration)> {
    let mut iso = Cow::Borrowed(text);
    let mut carry = SignedDuration::ZERO;
    let bytes = text.as_bytes();
    if bytes.get(4) != Some(&b'-') || bytes.get(7) != Some(&b'-') {
        return Ok((iso, carry));
    }

    // PHP permits civil day overflow and accepts 24:xx and second 60.
    let number = |start, end| text.get(start..end)?.parse::<i16>().ok();
    let time_present = matches!(bytes.get(10), Some(b'T' | b't' | b' '));
    let hour24 = time_present && bytes.get(11..13) == Some(b"24");
    if let (Some(year), Some(month @ 0..=12), Some(day @ 0..=31)) = (number(0, 4), number(5, 7), number(8, 10))
        && (hour24 || Date::new(year, month as i8, day as i8).is_err())
    {
        let start = Date::new(year, 1, 1).map_err(date_error)?;
        let date = start
            .checked_add(Span::new().months(month - 1))
            .and_then(|date| date.checked_add(Span::new().days(day - 1 + i16::from(hour24))))
            .map_err(date_error)?;
        if hour24 {
            iso = Cow::Owned(format!("{date}{}00{}", &text[10..11], &text[13..]));
        } else {
            iso = Cow::Owned(format!("{date}{}", &text[10..]));
        }
    }

    if time_present && bytes.get(13) == Some(&b':') && bytes.get(16) == Some(&b':') {
        if bytes.get(17..19) == Some(b"60") {
            let start = iso.len() - (text.len() - 17);
            iso.to_mut().replace_range(start..start + 2, "59");
            carry = SignedDuration::from_secs(1);
        }
        if bytes.get(19) == Some(&b'.') {
            let digits = bytes[20..].iter().take_while(|digit| digit.is_ascii_digit()).count();
            if digits > 6 {
                let fraction = iso.len() - (text.len() - 20);
                iso.to_mut().replace_range(fraction + 6..fraction + digits, "");
            }
        }
        if bytes.get(19) == Some(&b',') {
            return Err(Error::invalid_argument("ISO date fractions use a decimal point"));
        }
    }
    Ok((iso, carry))
}

fn localize(date: DateTime, tz: &TimeZone) -> Result<ZonedDateTime> {
    let ambiguous = tz.to_ambiguous_zoned_datetime(date);
    if let AmbiguousOffset::Fold { after, .. } = ambiguous.offset()
        && Offset::UTC
            .to_timestamp(date)
            .is_ok_and(|naive| tz.to_offset(naive) == after)
    {
        return ambiguous.later().map_err(date_error);
    }
    ambiguous.compatible().map_err(date_error)
}

fn date_error(error: jiff::Error) -> Error {
    Error::invalid_argument(error.to_string())
}

/// Carbon's `Carbon::createFromTimestamp($seconds, $tz)` for integer and floating-point
/// seconds. Float input rounds to microseconds using PHP's `number_format`. PHP normalizes
/// nonfinite numeric arguments to zero.
///
/// ```
/// use jiff::tz::TimeZone;
/// use laravel_rust_format_core::carbon::{create_from_timestamp, format};
/// let date = create_from_timestamp(-0.25, &TimeZone::UTC).unwrap();
/// assert_eq!(format(date, "U.u").unwrap(), "-1.750000");
/// ```
pub fn create_from_timestamp(seconds: impl Into<PhpNumber>, tz: &TimeZone) -> Result<ZonedDateTime> {
    let timestamp = match seconds.into() {
        PhpNumber::Int(seconds) => Timestamp::from_second(seconds),
        PhpNumber::Float(seconds) if !seconds.is_finite() => Ok(Timestamp::UNIX_EPOCH),
        PhpNumber::Float(seconds) => {
            let rounded = crate::php::number_format_with(seconds.abs(), 6, ".", "")?;
            let (whole, fraction) = rounded.split_once('.').ok_or_else(timestamp_range_error)?;
            let whole = whole.parse::<i64>().map_err(|_| timestamp_range_error())?;
            let micros = fraction.parse::<i32>().map_err(|_| timestamp_range_error())?;
            let sign = if seconds < 0.0 { -1 } else { 1 };
            Timestamp::new(sign * whole, sign as i32 * micros * 1000)
        }
    };
    Ok(timestamp.map_err(date_error)?.to_zoned_datetime(tz.clone()))
}

fn timestamp_range_error() -> Error {
    Error::invalid_argument("timestamp is outside the supported range")
}

/// Carbon's `Carbon::createFromFormat($format, $text, $tz)` for a self-contained pattern.
/// Use `!` or `|` to reset missing fields to the Unix epoch, or pass a clock to
/// [create_from_format_with_now]. A parsed time defaults its unspecified fields to zero.
///
/// Supports `d j D l S z F M m n X x Y y a A g h G H i s u v e O P p T U c`, escapes,
/// whitespace, `# ? *` and `+` for trailing data. The `c` composite accepts an ISO date
/// with seconds and a numeric offset or `Z`. Zone tokens accept offsets, IANA identifiers
/// and common abbreviations. Civil overflows roll forward as in PHP.
///
/// ```
/// use jiff::tz::TimeZone;
/// use laravel_rust_format_core::carbon::{create_from_format, to_date_time_string};
/// let date = create_from_format("!Y-m", "2024-02", &TimeZone::UTC).unwrap();
/// assert_eq!(to_date_time_string(date).unwrap(), "2024-02-01 00:00:00");
/// ```
pub fn create_from_format(format: &str, text: &str, tz: &TimeZone) -> Result<ZonedDateTime> {
    parse_format(format, text, tz, None)
}

/// Carbon's `Carbon::createFromFormat` with a clock for missing fields, as with
/// `Carbon::setTestNow($now)`.
///
/// ```
/// use jiff::{civil::date, tz::TimeZone};
/// use laravel_rust_format_core::carbon::{create_from_format_with_now, to_date_time_string};
/// let now = date(2026, 12, 3).at(14, 30, 0, 0);
/// let parsed = create_from_format_with_now("Y-m-d", "2024-02-29", &TimeZone::UTC, now).unwrap();
/// assert_eq!(to_date_time_string(parsed).unwrap(), "2024-02-29 14:30:00");
/// ```
pub fn create_from_format_with_now(
    format: &str,
    text: &str,
    tz: &TimeZone,
    now: impl CarbonInput,
) -> Result<ZonedDateTime> {
    let now = now.to_zoned_datetime()?.with_time_zone(tz.clone()).datetime();
    parse_format(format, text, tz, Some(now))
}

#[derive(Default)]
struct Fields {
    year: Option<i64>,
    month: Option<i64>,
    day: Option<i64>,
    ordinal: Option<i64>,
    weekday: Option<i8>,
    hour: Option<i64>,
    minute: Option<i64>,
    second: Option<i64>,
    micros: Option<i64>,
    pm: Option<bool>,
    zone: Option<TimeZone>,
    reset: bool,
}

impl Fields {
    fn build(self, tz: &TimeZone, now: Option<DateTime>) -> Result<ZonedDateTime> {
        let default = if self.reset {
            Some(jiff::civil::date(1970, 1, 1).at(0, 0, 0, 0))
        } else {
            now
        };
        let missing = || Error::invalid_argument("missing date fields require a clock or the ! or | reset modifier");
        let year = self
            .year
            .or(default.map(|date| i64::from(date.year())))
            .ok_or_else(missing)?;
        let year = i16::try_from(year).map_err(|_| Error::invalid_argument("year outside Jiff's range"))?;
        let start = Date::new(year, 1, 1).map_err(date_error)?;
        let mut date = if let Some(ordinal) = self.ordinal {
            start.checked_add(Span::new().days(ordinal))
        } else {
            let month = self
                .month
                .or(default.map(|date| i64::from(date.month())))
                .ok_or_else(missing)?;
            let day = self
                .day
                .or(default.map(|date| i64::from(date.day())))
                .ok_or_else(missing)?;
            start
                .checked_add(Span::new().months(month - 1))
                .and_then(|date| date.checked_add(Span::new().days(day - 1)))
        }
        .map_err(date_error)?;
        if let Some(weekday) = self.weekday {
            let days = (weekday - date.weekday().to_monday_zero_offset() as i8).rem_euclid(7);
            date = date.checked_add(Span::new().days(days)).map_err(date_error)?;
        }
        let has_time = self.hour.is_some() || self.minute.is_some() || self.second.is_some() || self.micros.is_some();
        let base = if has_time {
            Time::midnight()
        } else {
            default.map(|date| date.time()).ok_or_else(missing)?
        };
        let mut hour = self.hour.unwrap_or(i64::from(base.hour()));
        if let Some(pm) = self.pm {
            hour = hour % 12 + if pm { 12 } else { 0 };
        }
        let minutes = self.minute.unwrap_or(i64::from(base.minute()));
        let seconds = self.second.unwrap_or(i64::from(base.second()));
        let micros = self.micros.unwrap_or(i64::from(base.subsec_nanosecond()) / 1000);
        let date = date
            .at(0, 0, 0, 0)
            .checked_add(SignedDuration::from_secs(hour * 3600 + minutes * 60 + seconds))
            .and_then(|date| date.checked_add(SignedDuration::from_micros(micros)))
            .map_err(date_error)?;
        localize(date, self.zone.as_ref().unwrap_or(tz))
    }
}

fn parse_format(format: &str, text: &str, tz: &TimeZone, now: Option<DateTime>) -> Result<ZonedDateTime> {
    if text.contains('\0') {
        return Err(Error::invalid_argument(
            "DateTimeImmutable::createFromFormat(): Argument #2 ($datetime) must not contain any null bytes",
        ));
    }
    let mut fields = Fields::default();
    let mut input = Input(text);
    let mut allow_trailing = false;
    let mut letters = format.chars().peekable();
    while let Some(letter) = letters.next() {
        match letter {
            '!' => {
                fields = Fields {
                    reset: true,
                    ..Fields::default()
                }
            }
            '|' => fields.reset = true,
            '+' => allow_trailing = true,
            _ => {
                if input.0.is_empty() && !matches!(letter, ' ' | '\t') {
                    return Err(Error::invalid_argument("Not enough data available to satisfy format"));
                }
                let next = letters.peek().copied();
                read_field(letter, next, &mut fields, &mut input, &mut letters)?;
            }
        }
    }
    if !input.0.is_empty() && !allow_trailing {
        return Err(Error::invalid_argument("Trailing data"));
    }
    fields.build(tz, now)
}

fn read_field(
    letter: char,
    next: Option<char>,
    fields: &mut Fields,
    input: &mut Input<'_>,
    letters: &mut std::iter::Peekable<std::str::Chars<'_>>,
) -> Result<()> {
    match letter {
        'Y' => fields.year = Some(input.number(1, 4, "A four digit year could not be found")?.0),
        'X' | 'x' => fields.year = Some(input.signed("An expanded digit year could not be found")?),
        'y' => {
            let (year, _) = input.number(1, 2, "A two digit year could not be found")?;
            fields.year = Some(year + if year < 70 { 2000 } else { 1900 });
        }
        'm' | 'n' => {
            fields.month = Some(input.number(1, 2, "A two digit month could not be found")?.0);
            fields.ordinal = None;
        }
        'd' | 'j' => {
            fields.day = Some(input.number(1, 2, "A two digit day could not be found")?.0);
            fields.ordinal = None;
        }
        'z' => fields.ordinal = Some(input.number(1, 3, "A three digit day of year could not be found")?.0),
        'M' | 'F' => {
            const MONTHS: [&str; 12] = [
                "January",
                "February",
                "March",
                "April",
                "May",
                "June",
                "July",
                "August",
                "September",
                "October",
                "November",
                "December",
            ];
            fields.month = Some(input.name(&MONTHS, "A textual month could not be found")? as i64 + 1);
            fields.ordinal = None;
        }
        'D' | 'l' => {
            const DAYS: [&str; 7] = [
                "Monday",
                "Tuesday",
                "Wednesday",
                "Thursday",
                "Friday",
                "Saturday",
                "Sunday",
            ];
            fields.weekday = Some(input.name(&DAYS, "A textual day could not be found")? as i8);
        }
        'S' => {
            if let Some(rest) = ["st", "nd", "rd", "th"]
                .iter()
                .find_map(|suffix| input.0.strip_prefix(suffix))
            {
                input.0 = rest;
            }
        }
        'g' | 'h' | 'G' | 'H' => {
            let hour = input.number(1, 2, "A two digit hour could not be found")?.0;
            if matches!(letter, 'g' | 'h') && hour > 12 {
                return Err(Error::invalid_argument("Hour cannot be higher than 12"));
            }
            fields.hour = Some(hour);
        }
        'i' => fields.minute = Some(input.number(2, 2, "A two digit minute could not be found")?.0),
        's' => fields.second = Some(input.number(2, 2, "A two digit second could not be found")?.0),
        'u' | 'v' => {
            let max = if letter == 'u' { 6 } else { 3 };
            let (fraction, digits) = input.number(1, max, "A fractional second could not be found")?;
            fields.micros = Some(fraction * 10_i64.pow(6 - digits as u32));
        }
        'a' | 'A' => {
            let meridiem = input
                .0
                .get(..2)
                .ok_or_else(|| Error::invalid_argument("A meridian could not be found"))?;
            fields.pm = match meridiem.to_ascii_lowercase().as_str() {
                "am" => Some(false),
                "pm" => Some(true),
                _ => return Err(Error::invalid_argument("A meridian could not be found")),
            };
            input.0 = &input.0[2..];
        }
        'e' | 'O' | 'P' | 'p' | 'T' => fields.zone = Some(input.zone()?),
        'U' => {
            let timestamp =
                Timestamp::from_second(input.signed("Epoch seconds could not be found")?).map_err(date_error)?;
            let date = timestamp.to_zoned_datetime(TimeZone::UTC);
            fields.year = Some(i64::from(date.year()));
            fields.month = Some(i64::from(date.month()));
            fields.day = Some(i64::from(date.day()));
            fields.hour = Some(i64::from(date.hour()));
            fields.minute = Some(i64::from(date.minute()));
            fields.second = Some(i64::from(date.second()));
            fields.zone = Some(TimeZone::UTC);
        }
        'c' => {
            let mut iso = r"Y-m-d\TH:i:sP".chars().peekable();
            while let Some(letter) = iso.next() {
                let next = iso.peek().copied();
                read_field(letter, next, fields, input, &mut iso)?;
            }
        }
        ' ' | '\t' => input.0 = input.0.trim_start_matches([' ', '\t', '\u{a0}', '\u{202f}']),
        '#' => {
            if !input.0.starts_with([';', ':', '/', '.', ',', '-', '(', ')']) {
                return Err(Error::invalid_argument("The separation symbol could not be found"));
            }
            input.0 = &input.0[1..];
        }
        '?' => {
            let first = input
                .0
                .chars()
                .next()
                .ok_or_else(|| Error::invalid_argument("Not enough data available to satisfy format"))?;
            input.0 = &input.0[first.len_utf8()..];
        }
        '*' => {
            input.0 = input.0.trim_start_matches(|c: char| {
                !c.is_ascii_digit() && Some(c) != next && !matches!(c, ';' | ':' | '/' | '.' | ',' | '-' | '(' | ')')
            });
        }
        '\\' => input.literal(letters.next().unwrap_or('\\'))?,
        literal => input.literal(literal)?,
    }
    Ok(())
}

struct Input<'a>(&'a str);

impl Input<'_> {
    fn literal(&mut self, literal: char) -> Result<()> {
        self.0 = self
            .0
            .strip_prefix(literal)
            .ok_or_else(|| Error::invalid_argument("The format separator does not match"))?;
        Ok(())
    }

    fn number(&mut self, min: usize, max: usize, message: &str) -> Result<(i64, usize)> {
        let length = self.0.bytes().take(max).take_while(u8::is_ascii_digit).count();
        if length < min {
            return Err(Error::invalid_argument(message));
        }
        let (digits, rest) = self.0.split_at(length);
        self.0 = rest;
        Ok((digits.parse().map_err(|_| Error::invalid_argument(message))?, length))
    }

    fn signed(&mut self, message: &str) -> Result<i64> {
        let sign = usize::from(self.0.starts_with(['+', '-']));
        let length = self.0[sign..].bytes().take(19).take_while(u8::is_ascii_digit).count();
        let (digits, rest) = self.0.split_at(sign + length);
        self.0 = rest;
        digits.parse().map_err(|_| Error::invalid_argument(message))
    }

    fn name(&mut self, names: &[&str], message: &str) -> Result<usize> {
        for (index, name) in names.iter().enumerate() {
            for prefix in [*name, &name[..3]] {
                if self
                    .0
                    .get(..prefix.len())
                    .is_some_and(|text| text.eq_ignore_ascii_case(prefix))
                {
                    self.0 = &self.0[prefix.len()..];
                    return Ok(index);
                }
            }
        }
        Err(Error::invalid_argument(message))
    }

    fn zone(&mut self) -> Result<TimeZone> {
        let numeric = self.0.strip_prefix("GMT").unwrap_or(self.0);
        let zone = if numeric.starts_with(['+', '-']) {
            let length = 1 + numeric[1..]
                .bytes()
                .take_while(|byte| byte.is_ascii_digit() || *byte == b':')
                .count();
            let (offset, rest) = numeric.split_at(length);
            self.0 = rest;
            parse_offset(offset).map(TimeZone::fixed)
        } else {
            let length = self
                .0
                .bytes()
                .take_while(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'/' | b'_' | b'+' | b'-'))
                .count();
            let (name, rest) = self.0.split_at(length);
            self.0 = rest;
            let hours = match name.to_ascii_uppercase().as_str() {
                "Z" | "UTC" | "GMT" => Some(0),
                "CET" | "BST" => Some(1),
                "CEST" | "EET" => Some(2),
                "EEST" => Some(3),
                "EST" => Some(-5),
                "EDT" => Some(-4),
                "CST" => Some(-6),
                "CDT" => Some(-5),
                "MST" => Some(-7),
                "MDT" => Some(-6),
                "PST" => Some(-8),
                "PDT" => Some(-7),
                _ => None,
            };
            hours
                .and_then(|hours| Offset::from_seconds(hours * 3600).ok())
                .map(TimeZone::fixed)
                .or_else(|| TimeZone::get(name).ok())
        };
        zone.ok_or_else(|| Error::invalid_argument("The timezone could not be found in the database"))
    }
}

fn parse_offset(offset: &str) -> Option<Offset> {
    let sign = if offset.starts_with('-') { -1 } else { 1 };
    let digits = &offset[1..];
    let (hours, minutes, seconds) = if let Some((hours, rest)) = digits.split_once(':') {
        let (minutes, seconds) = rest.split_once(':').unwrap_or((rest, "0"));
        (hours, minutes, seconds)
    } else {
        match digits.len() {
            1 | 2 => (digits, "0", "0"),
            3 | 4 => (&digits[..digits.len() - 2], &digits[digits.len() - 2..], "0"),
            6 => (&digits[..2], &digits[2..4], &digits[4..]),
            _ => return None,
        }
    };
    let component = |value: &str| (value.len() <= 2).then(|| value.parse::<i32>().ok()).flatten();
    Offset::from_seconds(sign * (component(hours)? * 3600 + component(minutes)? * 60 + component(seconds)?)).ok()
}
