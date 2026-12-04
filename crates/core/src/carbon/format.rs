//! PHP date formatting and Carbon 3.15.1's default string conversions.
//!
//! The conversion patterns come from Carbon's MIT-licensed `Traits/Converter.php`.
//! PHP's format letters are implemented from observed PHP output.
//!
//! | Rust | Carbon |
//! | --- | --- |
//! | `format` | `format($pattern)` |
//! | `to_iso8601_string` | `toIso8601String()` |
//! | `to_iso_string` | `toISOString()` |
//! | `to_date_string` | `toDateString()` |
//! | `to_time_string` | `toTimeString()` |
//! | `to_date_time_string` | `toDateTimeString()` |
//! | `to_atom_string` | `toAtomString()` |
//! | `to_rfc2822_string` | `toRfc2822String()` |
//! | `to_formatted_date_string` | `toFormattedDateString()` |
//! | `to_day_date_time_string` | `toDayDateTimeString()` |
//! | `to_cookie_string` | `toCookieString()` |
//! | `to_rss_string` | `toRssString()` |
//! | `to_w3c_string` | `toW3cString()` |

use std::fmt::Write as _;

use jiff::{ZonedDateTime, tz::TimeZone};

use super::CarbonInput;
use crate::Result;

const ATOM: &str = r"Y-m-d\TH:i:sP";
const RFC2822: &str = "D, d M Y H:i:s O";
const COOKIE: &str = "l, d-M-Y H:i:s T";

const WEEKDAYS: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];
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

/// Formats a date with Carbon's `format($pattern)` using PHP's [date letters].
///
/// The framework's built-in `date` filter uses strftime patterns such as `%Y-%m-%d`.
/// This function uses bare letters such as `Y-m-d`. A backslash escapes the next character,
/// a final backslash emits a NUL byte, and unrecognized characters are copied verbatim.
/// Month and weekday names are English.
///
/// Examples in the table use `2026-12-03T14:30:07.123456+01:00[Europe/Amsterdam]`.
///
/// | Letter | Meaning | Example |
/// | --- | --- | --- |
/// | `d` | Day of month, two digits | `03` |
/// | `D` | Weekday abbreviation | `Thu` |
/// | `j` | Day of month | `3` |
/// | `l` | Full weekday name | `Thursday` |
/// | `N` | ISO weekday, Monday = 1 | `4` |
/// | `S` | English ordinal suffix | `rd` |
/// | `w` | Weekday number, Sunday = 0 | `4` |
/// | `z` | Day of year, January 1 = 0 | `336` |
/// | `W` | ISO week number, two digits | `49` |
/// | `F` | Full month name | `December` |
/// | `m` | Month number, two digits | `12` |
/// | `M` | Month abbreviation | `Dec` |
/// | `n` | Month number | `12` |
/// | `t` | Number of days in the month | `31` |
/// | `L` | Leap year flag | `0` |
/// | `o` | ISO week-numbering year | `2026` |
/// | `X` | Year with an explicit sign | `+2026` |
/// | `x` | Year with a sign when expansion requires it | `2026` |
/// | `Y` | Year, at least four digits | `2026` |
/// | `y` | Two-digit year | `26` |
/// | `a` | Lowercase meridiem | `pm` |
/// | `A` | Uppercase meridiem | `PM` |
/// | `B` | Swatch Internet Time in whole beats | `604` |
/// | `g` | Hour on a 12-hour clock | `2` |
/// | `G` | Hour on a 24-hour clock | `14` |
/// | `h` | Hour on a 12-hour clock, two digits | `02` |
/// | `H` | Hour on a 24-hour clock, two digits | `14` |
/// | `i` | Minute, two digits | `30` |
/// | `s` | Second, two digits | `07` |
/// | `u` | Fractional second in microseconds, six digits | `123456` |
/// | `v` | Fractional second in milliseconds, three digits | `123` |
/// | `e` | Time zone identifier | `Europe/Amsterdam` |
/// | `I` | Time zone daylight saving flag | `0` |
/// | `O` | UTC offset without a colon | `+0100` |
/// | `P` | UTC offset with a colon | `+01:00` |
/// | `p` | Colonized offset, with `Z` for UTC | `+01:00` |
/// | `T` | Time zone abbreviation | `CET` |
/// | `Z` | Offset in seconds east of UTC | `3600` |
/// | `c` | ISO 8601 date and time | `2026-12-03T14:30:07+01:00` |
/// | `r` | RFC 2822 date and time | `Thu, 03 Dec 2026 14:30:07 +0100` |
/// | `U` | Whole Unix seconds, rounded down | `1796304607` |
///
/// Named zones use the IANA data from Jiff, which can differ from PHP's time zone database by
/// version, historical coverage, or the choice of standard offset in zones such as Dublin.
/// `T` preserves numeric abbreviations such as `+0545`. For
/// fixed offsets, `e` prints the offset (including seconds when present) and `T` prints
/// `GMT±HHMM`. Jiff represents zero fixed offset as named UTC, so `e` and `T` print `UTC`
/// for those inputs. PHP can additionally represent a bare offset or the `Z` abbreviation.
/// Subsecond values are truncated to the requested precision.
///
/// [date letters]: https://www.php.net/manual/en/datetime.format.php
///
/// ```
/// use jiff::civil::date;
/// use laravel_rust_format_core::carbon::format;
///
/// assert_eq!(format(date(2027, 1, 1), r"o-\WW").unwrap(), "2026-W53");
/// assert_eq!(format(date(2026, 12, 3), "l jS F").unwrap(), "Thursday 3rd December");
/// ```
pub fn format(date: impl CarbonInput, format: &str) -> Result<String> {
    Ok(format_zoned(&date.to_zoned_datetime()?, format))
}

pub(super) fn format_zoned(date: &ZonedDateTime, format: &str) -> String {
    let mut output = String::with_capacity(format.len());
    write_pattern(&mut output, date, format);
    output
}

fn write_pattern(out: &mut String, date: &ZonedDateTime, pattern: &str) {
    let mut letters = pattern.chars();
    while let Some(letter) = letters.next() {
        match letter {
            '\\' => out.push(letters.next().unwrap_or('\0')),
            'c' => {
                write_composite_year(out, date);
                write_pattern(out, date, r"-m-d\TH:i:sP");
            }
            'r' => {
                write_pattern(out, date, "D, d M ");
                write_composite_year(out, date);
                write_pattern(out, date, " H:i:s O");
            }
            _ => write_letter(out, date, letter),
        }
    }
}

// PHP counts a negative sign toward the four-character year width in c and r.
fn write_composite_year(out: &mut String, date: &ZonedDateTime) {
    let _ = write!(out, "{:04}", date.year());
}

fn write_letter(out: &mut String, date: &ZonedDateTime, letter: char) {
    let year = date.year();
    let month = date.month();
    let day = date.day();
    let hour = date.hour();
    let weekday = date.weekday();
    let weekday_name = WEEKDAYS[weekday.to_sunday_zero_offset() as usize];
    let month_name = MONTHS[(month - 1) as usize];
    let hour12 = (hour + 11) % 12 + 1;

    // Every branch writes to a String, whose formatter cannot fail here.
    let _ = match letter {
        'd' => write!(out, "{day:02}"),
        'D' => write!(out, "{}", &weekday_name[..3]),
        'j' => write!(out, "{day}"),
        'l' => write!(out, "{weekday_name}"),
        'N' => write!(out, "{}", weekday.to_monday_one_offset()),
        'S' => write!(out, "{}", ordinal_suffix(day)),
        'w' => write!(out, "{}", weekday.to_sunday_zero_offset()),
        'z' => write!(out, "{}", date.day_of_year() - 1),
        'W' => write!(out, "{:02}", date.iso_week_date().week()),
        'F' => write!(out, "{month_name}"),
        'm' => write!(out, "{month:02}"),
        'M' => write!(out, "{}", &month_name[..3]),
        'n' => write!(out, "{month}"),
        't' => write!(out, "{}", date.days_in_month()),
        'L' => write!(out, "{}", u8::from(date.in_leap_year())),
        'o' => write!(out, "{}", date.iso_week_date().year()),
        'X' => write!(out, "{year:+05}"),
        'x' | 'Y' => {
            let width = if year < 0 { 5 } else { 4 };
            write!(out, "{year:0width$}")
        }
        'y' => write!(out, "{:02}", year % 100),
        'a' => write!(out, "{}", if hour < 12 { "am" } else { "pm" }),
        'A' => write!(out, "{}", if hour < 12 { "AM" } else { "PM" }),
        'B' => {
            let beat = (unix_seconds(date) + 3600).rem_euclid(86_400) * 1000 / 86_400;
            write!(out, "{beat:03}")
        }
        'g' => write!(out, "{hour12}"),
        'G' => write!(out, "{hour}"),
        'h' => write!(out, "{hour12:02}"),
        'H' => write!(out, "{hour:02}"),
        'i' => write!(out, "{:02}", date.minute()),
        's' => write!(out, "{:02}", date.second()),
        'u' => write!(out, "{:06}", date.subsec_nanosecond() / 1000),
        'v' => write!(out, "{:03}", date.subsec_nanosecond() / 1_000_000),
        'e' | 'I' | 'O' | 'P' | 'p' | 'T' | 'Z' => return write_zone_letter(out, date, letter),
        'U' => write!(out, "{}", unix_seconds(date)),
        _ => {
            out.push(letter);
            return;
        }
    };
}

fn ordinal_suffix(day: i8) -> &'static str {
    match (day % 10, day) {
        (_, 11..=13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    }
}

fn unix_seconds(date: &ZonedDateTime) -> i64 {
    let timestamp = date.timestamp();
    timestamp.as_second() - i64::from(timestamp.subsec_nanosecond() < 0)
}

fn write_zone_letter(out: &mut String, date: &ZonedDateTime, letter: char) {
    let zone = date.time_zone();
    let offset = date.offset();
    let fixed = *zone == TimeZone::fixed(offset);
    let offset = offset.seconds();
    let sign = if offset < 0 { '-' } else { '+' };
    let hours = offset.abs() / 3600;
    let minutes = offset.abs() / 60 % 60;
    let seconds = offset.abs() % 60;

    // Every branch writes to a String, whose formatter cannot fail here.
    let _ = match letter {
        'e' => match zone.iana_name() {
            Some(name) => write!(out, "{name}"),
            None if seconds == 0 => write!(out, "{sign}{hours:02}:{minutes:02}"),
            None => write!(out, "{sign}{hours:02}:{minutes:02}:{seconds:02}"),
        },
        'I' => write!(out, "{}", u8::from(super::dst::php_is_dst(zone, date.timestamp()))),
        'O' => write!(out, "{sign}{hours:02}{minutes:02}"),
        'P' => write!(out, "{sign}{hours:02}:{minutes:02}"),
        'p' => {
            let info = zone.to_offset_info(date.timestamp());
            if info.abbreviation() == "UTC" || fixed && (0..60).contains(&offset) {
                write!(out, "Z")
            } else {
                write!(out, "{sign}{hours:02}:{minutes:02}")
            }
        }
        'T' if fixed && offset != 0 => {
            write!(out, "GMT{sign}{hours:02}{minutes:02}")
        }
        'T' => write!(out, "{}", zone.to_offset_info(date.timestamp()).abbreviation()),
        'Z' => write!(out, "{offset}"),
        _ => unreachable!("only time zone letters are passed here"),
    };
}

/// Carbon's `toISOString()` converts to UTC with six fractional digits and a literal `Z`.
/// Returns `None` for local year zero, which Carbon considers invalid for this conversion.
/// For a negative local year Carbon selects an explicitly signed six-digit year pattern
/// before converting to UTC.
///
/// ```
/// use laravel_rust_format_core::carbon::to_iso_string;
///
/// let date: jiff::ZonedDateTime = "2026-12-03T14:30:00+01:00[Europe/Amsterdam]".parse().unwrap();
/// assert_eq!(to_iso_string(date).unwrap().as_deref(), Some("2026-12-03T13:30:00.000000Z"));
/// ```
pub fn to_iso_string(date: impl CarbonInput) -> Result<Option<String>> {
    let date = date.to_zoned_datetime()?;
    if date.year() == 0 {
        return Ok(None);
    }

    let utc = date.with_time_zone(TimeZone::UTC);
    let mut output = if date.year() < 0 {
        format!("{:+07}", utc.year())
    } else {
        format!("{:04}", utc.year())
    };
    write_pattern(&mut output, &utc, r"-m-d\TH:i:s.u\Z");
    Ok(Some(output))
}

macro_rules! conversion {
    ($name:ident, $php:literal, $description:literal, $pattern:expr, $example:literal) => {
        #[doc = concat!("Carbon's `", $php, "()`. ", $description)]
        #[doc = ""]
        #[doc = "```"]
        #[doc = concat!("use laravel_rust_format_core::carbon::", stringify!($name), ";")]
        #[doc = ""]
        #[doc = "let date: jiff::ZonedDateTime = \"2026-12-03T14:30:07.123456+01:00[Europe/Amsterdam]\".parse().unwrap();"]
        #[doc = concat!("assert_eq!(", stringify!($name), "(date).unwrap(), ", stringify!($example), ");")]
        #[doc = "```"]
        pub fn $name(date: impl CarbonInput) -> Result<String> {
            format(date, $pattern)
        }
    };
}

conversion!(
    to_iso8601_string,
    "toIso8601String",
    "Uses the local time and its numeric offset, with seconds precision.",
    ATOM,
    "2026-12-03T14:30:07+01:00"
);
conversion!(
    to_date_string,
    "toDateString",
    "Uses the date in the input time zone.",
    "Y-m-d",
    "2026-12-03"
);
conversion!(
    to_time_string,
    "toTimeString",
    "Uses the local time with the default seconds precision.",
    "H:i:s",
    "14:30:07"
);
conversion!(
    to_date_time_string,
    "toDateTimeString",
    "Uses the local date and time with the default seconds precision.",
    "Y-m-d H:i:s",
    "2026-12-03 14:30:07"
);
conversion!(
    to_atom_string,
    "toAtomString",
    "Includes the numeric offset, even for UTC.",
    ATOM,
    "2026-12-03T14:30:07+01:00"
);
conversion!(
    to_rfc2822_string,
    "toRfc2822String",
    "Uses the input zone's offset without a colon.",
    RFC2822,
    "Thu, 03 Dec 2026 14:30:07 +0100"
);
conversion!(
    to_formatted_date_string,
    "toFormattedDateString",
    "Uses the English month abbreviation and an unpadded day.",
    "M j, Y",
    "Dec 3, 2026"
);
conversion!(
    to_day_date_time_string,
    "toDayDateTimeString",
    "Uses the English weekday and month abbreviations and a 12-hour clock.",
    "D, M j, Y g:i A",
    "Thu, Dec 3, 2026 2:30 PM"
);
conversion!(
    to_cookie_string,
    "toCookieString",
    "Uses the input zone's abbreviation, including its DST form.",
    COOKIE,
    "Thursday, 03-Dec-2026 14:30:07 CET"
);
conversion!(
    to_rss_string,
    "toRssString",
    "Uses English names and a numeric offset without a colon.",
    RFC2822,
    "Thu, 03 Dec 2026 14:30:07 +0100"
);
conversion!(
    to_w3c_string,
    "toW3cString",
    "Uses local time with the numeric offset and seconds precision.",
    ATOM,
    "2026-12-03T14:30:07+01:00"
);

/// The precision of [`to_date_time_string_with`]: Carbon's `toDateTimeString($unitPrecision)`.
///
/// Templates and configuration pass Carbon's spellings, which [`str::parse`] accepts: case-insensitive,
/// singular or plural, and Carbon's `m` and `µ` aliases.
///
/// ```
/// use laravel_rust_format_core::carbon::DateTimePrecision;
/// assert_eq!("Minutes".parse::<DateTimePrecision>().unwrap(), DateTimePrecision::Minute);
/// assert_eq!("µ".parse::<DateTimePrecision>().unwrap(), DateTimePrecision::Microsecond);
/// assert!("hour".parse::<DateTimePrecision>().is_err());
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum DateTimePrecision {
    /// `Y-m-d H:i`.
    Minute,
    /// `Y-m-d H:i:s`, Carbon's default.
    #[default]
    Second,
    /// `Y-m-d H:i:s.v`.
    Millisecond,
    /// `Y-m-d H:i:s.u`.
    Microsecond,
}

impl std::str::FromStr for DateTimePrecision {
    type Err = crate::Error;

    fn from_str(unit: &str) -> Result<Self> {
        let lower = unit.to_lowercase();
        match lower.trim_end_matches('s') {
            "minute" => Ok(Self::Minute),
            "second" => Ok(Self::Second),
            "m" | "millisecond" => Ok(Self::Millisecond),
            "µ" | "microsecond" => Ok(Self::Microsecond),
            _ => Err(crate::Error::invalid_argument(
                "Precision unit expected among: minute, second, millisecond and microsecond.",
            )),
        }
    }
}

/// Carbon's `toDateTimeString($unitPrecision)`.
///
/// ```
/// use laravel_rust_format_core::carbon::{DateTimePrecision, to_date_time_string_with};
/// let date = jiff::civil::date(2024, 2, 29).at(8, 41, 22, 123456000);
/// assert_eq!(to_date_time_string_with(date, DateTimePrecision::Minute).unwrap(), "2024-02-29 08:41");
/// assert_eq!(to_date_time_string_with(date, DateTimePrecision::Millisecond).unwrap(), "2024-02-29 08:41:22.123");
/// ```
pub fn to_date_time_string_with(date: impl CarbonInput, precision: DateTimePrecision) -> Result<String> {
    let pattern = match precision {
        DateTimePrecision::Minute => "Y-m-d H:i",
        DateTimePrecision::Second => "Y-m-d H:i:s",
        DateTimePrecision::Millisecond => "Y-m-d H:i:s.v",
        DateTimePrecision::Microsecond => "Y-m-d H:i:s.u",
    };
    format(date, pattern)
}

/// Carbon's `toISOString(true)`. Keeps the local time and numeric offset, with six
/// fractional digits. Year zero returns `None`.
///
/// ```
/// use laravel_rust_format_core::carbon::to_iso_string_keep_offset;
/// let date: jiff::ZonedDateTime = "2024-02-29T14:30:07.123456+01:00[Europe/Paris]".parse().unwrap();
/// assert_eq!(to_iso_string_keep_offset(date).unwrap().as_deref(), Some("2024-02-29T14:30:07.123456+01:00"));
/// ```
pub fn to_iso_string_keep_offset(date: impl CarbonInput) -> Result<Option<String>> {
    let date = date.to_zoned_datetime()?;
    if date.year() == 0 {
        return Ok(None);
    }
    let mut output = if date.year() < 0 {
        format!("{:+07}", date.year())
    } else {
        format!("{:04}", date.year())
    };
    write_pattern(&mut output, &date, r"-m-d\TH:i:s.uP");
    Ok(Some(output))
}
