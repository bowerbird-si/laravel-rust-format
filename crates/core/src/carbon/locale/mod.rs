//! Locale-aware formatting from Carbon 3.15.1 (MIT).
//!
//! | Rust | PHP Carbon |
//! | --- | --- |
//! | [`iso_format`], [`iso_format_in`] | `$date->isoFormat($format)` |
//! | [`translated_format`], [`translated_format_in`] | `$date->translatedFormat($format)` |
//! | [`calendar`], [`calendar_in`] | `$date->calendar($reference)` |
//! | [`diff_for_humans_in`] | `$date->locale($locale)->diffForHumans($other)` |
//!
//! The default data includes 28 locales. Enable `carbon-locale-all` to install all 824
//! translations shipped by Carbon 3.15.1.
//!
//! Locale selection is explicit. Dates keep their own time zone and references never use the
//! system clock.

mod data;
#[cfg(feature = "carbon-locale-all")]
mod data_all;

use jiff::ZonedDateTime;

mod relative;
use super::format::format_zoned;
use super::{CarbonInput, DiffForHumans, Relative};
use crate::Result;
use relative::{RelativeData, RelativeDirection};

/// An installed Carbon translation, equivalent to selecting `$date->locale($code)`.
///
/// ```
/// use laravel_rust_format_core::carbon::Locale;
/// assert_eq!(Locale::new("EN-gb").code(), "en_GB");
/// ```
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Locale(&'static str);

impl Default for Locale {
    fn default() -> Self {
        Self::ENGLISH
    }
}

impl Locale {
    pub(super) const ENGLISH: Self = Self("en");
    /// Selects the best installed translation for a Carbon locale code.
    ///
    /// Codes are case-insensitive, and hyphens and underscores are interchangeable. An unavailable
    /// code falls back through its parents and then to English. `auto` also resolves to English,
    /// so the result is independent of the process locale.
    ///
    /// ```
    /// use laravel_rust_format_core::carbon::Locale;
    /// assert_eq!(Locale::new("de-ZZ").code(), "de");
    /// assert_eq!(Locale::new("unknown").code(), "en");
    /// ```
    pub fn new(code: &str) -> Self {
        let normalized = code.to_ascii_lowercase();
        let (tag, modifier) = normalized.split_once('@').unwrap_or((&normalized, ""));
        let tag = tag.replace('-', "_");
        let mut parts = tag.split('_');
        let mut code = parts.next().unwrap_or_default().to_owned();
        for part in parts {
            code.push('_');
            if part.len() <= 2 || matches!(part, "iso" | "yue") {
                code.push_str(&part.to_ascii_uppercase());
            } else {
                let mut chars = part.chars();
                if let Some(first) = chars.next() {
                    code.push(first.to_ascii_uppercase());
                }
                code.push_str(chars.as_str());
            }
        }
        if !modifier.is_empty() {
            code.push('@');
            code.push_str(modifier);
        }
        let mut key = match code.as_str() {
            "me" => "sr_Latn_ME",
            "scr" => "sh",
            other => other,
        };
        if let Some((code, _)) = lookup(key) {
            return Self(code);
        }
        if let Some((tag, _)) = key.split_once('@') {
            key = tag;
            if let Some((code, _)) = lookup(key) {
                return Self(code);
            }
        }
        while let Some((parent, _)) = key.rsplit_once('_') {
            if let Some((code, _)) = lookup(parent) {
                return Self(code);
            }
            key = parent;
        }
        Self::default()
    }

    /// The resolved Carbon locale code, like reading `$date->locale()` in PHP.
    ///
    /// ```
    /// use laravel_rust_format_core::carbon::Locale;
    /// assert_eq!(Locale::default().code(), "en");
    /// ```
    pub fn code(self) -> &'static str {
        self.0
    }

    // The private constructor stores either the installed lookup result or English.
    #[expect(clippy::expect_used)]
    fn data(self) -> &'static LocaleData {
        lookup(self.0).expect("Locale stores an installed code").1
    }
}

fn lookup(code: &str) -> Option<(&'static str, &'static LocaleData)> {
    fn find(rows: &[(&'static str, &'static LocaleData)], code: &str) -> Option<(&'static str, &'static LocaleData)> {
        rows.binary_search_by_key(&code, |(key, _)| *key)
            .ok()
            .map(|index| rows[index])
    }

    #[cfg(feature = "carbon-locale-all")]
    if let Some(entry) = find(data_all::LOCALES, code) {
        return Some(entry);
    }

    find(data::LOCALES, code)
}

struct LocaleData {
    formats: &'static [&'static str; 10],
    names: &'static [Names; 5],
    calendar: &'static [CalendarFormat; 6],
    week: [i32; 2],
    meridiem: &'static [&'static [(u16, &'static str)]; 2],
    ordinals: &'static [&'static Table; 6],
    relative: &'static RelativeData,
    alt_numbers: &'static [&'static str],
    alt_powers: [&'static str; 3],
    eras: &'static [Era],
}

struct CalendarFormat {
    week: CalendarWeek,
    patterns: &'static [&'static str],
}

#[derive(Clone, Copy)]
#[allow(dead_code)] // Georgian is in the extended locale set.
enum CalendarWeek {
    None,
    Locale,
    Iso,
}

struct Table {
    patterns: &'static [&'static str],
    indices: &'static [u8],
    cycle: usize,
}

impl Table {
    fn pattern(&self, number: i32) -> &'static str {
        usize::try_from(number).map_or(":number", |index| self.pattern_at(index))
    }

    fn pattern_at(&self, mut index: usize) -> &'static str {
        if index >= self.indices.len() {
            if self.cycle == 0 {
                return ":number";
            }
            let cycle_start = self.indices.len() - self.cycle;
            index = cycle_start + (index - cycle_start) % self.cycle;
        }
        self.patterns[usize::from(self.indices[index])]
    }

    fn render(&self, number: i32) -> String {
        self.pattern(number).replace(":number", &number.to_string())
    }
}

impl LocaleData {
    fn ordinal(&self, index: usize, number: i32) -> String {
        let table = self.ordinals[index];
        let pattern = table.pattern(number);
        if pattern.contains(":alt") {
            pattern.replace(":alt", &alternate_number(self, number))
        } else {
            table.render(number)
        }
    }
}

struct Era {
    since_year: i32,
    since: i32,
    until: i32,
    offset: i32,
    label: [&'static str; 3],
}

const DEFAULT_ERAS: [Era; 2] = [
    Era {
        since_year: 1,
        since: 10101,
        until: i32::MAX,
        offset: 1,
        label: ["AD", "Anno Domini", "AD"],
    },
    Era {
        since_year: 0,
        since: 1231,
        until: i32::MIN,
        offset: 1,
        label: ["BC", "Before Christ", "BC"],
    },
];

impl Era {
    fn get(date: &ZonedDateTime, locale: &LocaleData) -> Option<&'static Self> {
        let date = i32::from(date.year()) * 10000 + i32::from(date.month()) * 100 + i32::from(date.day());
        let eras = if locale.eras.is_empty() {
            &DEFAULT_ERAS
        } else {
            locale.eras
        };
        eras.iter()
            .find(|era| (era.since.min(era.until)..=era.since.max(era.until)).contains(&date))
    }

    fn year(&self, year: i32) -> i32 {
        let direction = if self.since <= self.until { 1 } else { -1 };
        (year - self.since_year) * direction + self.offset
    }
}

struct Names {
    rule: ContextRule,
    standalone: &'static [&'static str],
    contextual: &'static [&'static str],
    genitive: &'static [&'static str],
}

impl Names {
    fn get(&self, index: usize, context: &str) -> &'static str {
        if self.rule == ContextRule::Ukrainian && ukrainian_genitive(context) {
            return self.genitive[index];
        }
        if !self.contextual.is_empty() && !context.is_empty() && self.rule.matches(context) {
            return self.contextual[index];
        }
        self.standalone[index]
    }
}

// Distinct PCRE format-context grammars used by Carbon's shipped locale data.
#[derive(Clone, Copy, PartialEq)]
#[allow(dead_code)] // Some context grammars only occur in the extended locale set.
enum ContextRule {
    Always,
    DayDot,
    Day,
    DayComma,
    DayCommaLong,
    Lithuanian,
    Russian,
    Belarusian,
    Georgian,
    Ukrainian,
}

impl ContextRule {
    fn matches(self, context: &str) -> bool {
        match self {
            Self::Always => true,
            Self::Georgian => {
                let matches = |text: &str| {
                    let (Some(first), Some((end, last))) = (text.chars().next(), text.char_indices().next_back())
                    else {
                        return false;
                    };
                    first != 'd' && !text[first.len_utf8()..].contains('\n')
                        || last != 'd' && !text[..end].contains('\n')
                };
                matches(context) || context.strip_suffix('\n').is_some_and(matches)
            }
            Self::Russian => weekday_context(context, &["В", "в"], &["прошлую", "следующую", "эту"], false),
            Self::Belarusian => weekday_context(context, &["У", "у", "ў"], &["мінулую", "наступную"], true),
            Self::Ukrainian => ["[В]", "[в]", "[У]", "[у]"].iter().any(|prefix| {
                context.match_indices(prefix).any(|(index, _)| {
                    let after = &context[index + prefix.len()..];
                    let trimmed = after.trim_start_matches(char::is_whitespace);
                    after.len() != trimmed.len() && trimmed.starts_with("dddd")
                })
            }),
            _ => self.month_context(context),
        }
    }

    fn month_context(self, context: &str) -> bool {
        if context.contains("LL") || self != Self::Lithuanian && context.contains("ll") {
            return true;
        }

        let comma = matches!(self, Self::DayComma | Self::DayCommaLong);
        let month = if self == Self::DayCommaLong { "MMMM" } else { "MMM" };
        for (index, _) in context.match_indices('D') {
            let mut rest = &context[index + 1..];
            if self == Self::DayDot {
                rest = rest.strip_prefix('D').unwrap_or(rest);
                rest = rest.strip_prefix('o').unwrap_or(rest);
                rest = rest.strip_prefix('.').unwrap_or(rest);
            } else if let Some(next) = rest.strip_prefix(['D', 'o']) {
                rest = next;
            }
            if skip_separators(rest, comma).is_some_and(|tail| tail.starts_with(month)) {
                return true;
            }
        }
        self == Self::Lithuanian
            && context.char_indices().any(|(index, _)| {
                let tail = &context[index..];
                tail.strip_prefix("MMMM")
                    .or_else(|| tail.strip_prefix("MMM"))
                    .and_then(|tail| skip_separators(tail, false))
                    .is_some_and(|tail| tail.starts_with('D'))
            })
    }
}

fn php_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r' | '\x0b' | '\x0c')
}

fn skip_separators(text: &str, comma: bool) -> Option<&str> {
    let mut tail = text;
    loop {
        let trimmed = tail.trim_start_matches(|c| php_space(c) || comma && c == ',');
        tail = trimmed;
        if comma {
            break;
        }
        let Some((literal, rest)) = tail.strip_prefix('[').and_then(|t| t.split_once(']')) else {
            break;
        };
        if literal.contains('[') {
            break;
        }
        tail = rest;
    }
    (tail.len() != text.len()).then_some(tail)
}

fn weekday_context(text: &str, prepositions: &[&str], modifiers: &[&str], single_space: bool) -> bool {
    let trim = |text| {
        if single_space {
            str::strip_prefix(text, ' ').unwrap_or(text)
        } else {
            str::trim_start_matches(text, php_space)
        }
    };
    text.match_indices('[').any(|(index, _)| {
        let tail = trim(&text[index + 1..]);
        let Some(tail) = prepositions.iter().find_map(|prefix| tail.strip_prefix(prefix)) else {
            return false;
        };
        let tail = trim(tail);
        let tail = modifiers
            .iter()
            .find_map(|modifier| tail.strip_prefix(modifier).map(trim))
            .unwrap_or_else(|| trim(tail));
        tail.strip_prefix(']')
            .is_some_and(|after| trim(after).starts_with("dddd"))
    })
}

fn ukrainian_genitive(text: &str) -> bool {
    // The accusative rule takes precedence when both appear in the original context.
    !ContextRule::Ukrainian.matches(text)
        && text.match_indices(']').any(|(index, _)| {
            let after = &text[index + 1..];
            let trimmed = after.trim_start_matches(char::is_whitespace);
            after.len() != trimmed.len() && trimmed.starts_with("dddd")
        })
}

/// The English form of Carbon's `isoFormat($format)`, using Moment-style tokens.
///
/// Brackets quote literal text, and a backslash quotes the next character. Fractions use Carbon's
/// microsecond precision, so digits past six are zero.
///
/// ```
/// use laravel_rust_format_core::carbon::iso_format;
/// let date = jiff::civil::date(2024, 2, 29).at(14, 30, 0, 0);
/// assert_eq!(iso_format(date, "dddd, MMMM Do [at] LT").unwrap(), "Thursday, February 29th at 2:30 PM");
/// ```
pub fn iso_format(date: impl CarbonInput, pattern: &str) -> Result<String> {
    iso_format_in(Locale::default(), date, pattern)
}

/// Carbon's `$date->locale($locale)->isoFormat($format)`.
///
/// The full original format determines the contextual form of month and weekday names.
///
/// ```
/// use laravel_rust_format_core::carbon::{Locale, iso_format_in};
/// let date = jiff::civil::date(2024, 2, 29);
/// assert_eq!(iso_format_in(Locale::new("pl"), date, "D MMMM YYYY").unwrap(), "29 lutego 2024");
/// ```
pub fn iso_format_in(locale: Locale, date: impl CarbonInput, pattern: &str) -> Result<String> {
    Ok(render_iso(locale.data(), &date.to_zoned_datetime()?, pattern, pattern))
}

const MACROS: [&str; 10] = ["LT", "LTS", "L", "LL", "LLL", "LLLL", "l", "ll", "lll", "llll"];

fn macro_index(tail: &str) -> Option<usize> {
    MACROS
        .iter()
        .enumerate()
        .filter(|(_, code)| tail.starts_with(**code))
        .max_by_key(|(_, code)| code.len())
        .map(|(index, _)| index)
}

fn render_iso(locale: &LocaleData, date: &ZonedDateTime, pattern: &str, context: &str) -> String {
    let mut pattern = pattern.to_owned();
    let mut output = String::with_capacity(pattern.len());
    let mut cursor = 0;
    let mut escaped = false;
    let mut expansions = 0;
    while let Some(first) = pattern[cursor..].chars().next() {
        let tail = &pattern[cursor..];
        if first == '\\' {
            cursor += 1;
            if let Some(next) = pattern[cursor..].chars().next() {
                output.push(next);
                cursor += next.len_utf8();
            }
        } else if first == '[' && !escaped || first == ']' && escaped {
            escaped = !escaped;
            cursor += 1;
        } else if !escaped {
            if expansions < 5
                && let Some(index) = macro_index(tail)
            {
                let end = cursor + MACROS[index].len();
                pattern.replace_range(cursor..end, locale.formats[index]);
                expansions += 1;
                continue;
            }

            let token = iso_token(tail);
            if token.is_empty() {
                output.push(first);
                cursor += first.len_utf8();
            } else {
                output.push_str(&render_token(locale, date, token, context));
                cursor += token.len();
            }
        } else {
            output.push(first);
            cursor += first.len_utf8();
        }
        expansions = 0;
    }
    output
}

fn iso_token(input: &str) -> &str {
    // Ordered like Carbon's ISO_FORMAT_REGEXP: e.g. DDDo precedes DDDD,
    // and YYY consists of YY followed by Y.
    let first = input.as_bytes()[0];
    let candidates: &[&str] = match first {
        b'O' => &["OY", "OM", "OD", "OH", "Oh", "Om", "Os"],
        b'M' => &["Mo", "MMMM", "MMM", "MM", "M"],
        b'D' => &["Do", "DDDo", "DDDD", "DDD", "DD", "D"],
        b'd' => &["dddd", "ddd", "dd", "do", "d"],
        b'w' => &["wo", "w|", "ww", "w"],
        b'W' => &["Wo", "W|", "WW", "W"],
        b'Q' => &["Qo", "Q"],
        b'Y' => &["YYYYYY", "YYYYY", "YYYY", "YY", "Y"],
        b'y' => &["yo", "yyyy", "yyy", "yy", "y"],
        b'h' => &["hmmss", "hmm", "hh", "h"],
        b'H' => &["Hmmss", "Hmm", "HH", "H"],
        b'k' => &["kk", "k"],
        b'm' => &["mm", "m"],
        b's' => &["ss", "s"],
        b'z' => &["zz", "z"],
        b'Z' => &["ZZ", "Z"],
        b'S' | b'N' | b'g' | b'G' => {
            let limit = if first == b'S' { 9 } else { 5 };
            let count = input.bytes().take(limit).take_while(|&byte| byte == first).count();
            return &input[..count];
        }
        b'e' | b'E' | b'a' | b'A' | b'x' | b'X' => return &input[..1],
        _ => return "",
    };
    candidates
        .iter()
        .copied()
        .find(|token| input.starts_with(token))
        .unwrap_or("")
}

fn render_token(locale: &LocaleData, date: &ZonedDateTime, token: &str, context: &str) -> String {
    let year = i32::from(date.year());
    let month = i32::from(date.month());
    let day = i32::from(date.day());
    let hour = i32::from(date.hour());
    let weekday = i32::from(date.weekday().to_sunday_zero_offset());
    let day_of_year = i32::from(date.day_of_year());
    let quarter = (month - 1) / 3 + 1;
    let ordinal = |index, value| locale.ordinal(index, value);
    let name = |index: usize, offset| locale.names[index].get(offset, context).to_string();
    let alt = |value| alternate_number(locale, value);

    match token {
        "OY" => alt(year),
        "OM" => alt(month),
        "OD" => alt(day),
        "OH" => alt(hour),
        "Oh" => alt((hour + 11) % 12 + 1),
        "Om" => alt(i32::from(date.minute())),
        "Os" => alt(i32::from(date.second())),
        "Y" => year.to_string(),
        "YY" => format_zoned(date, "y"),
        "YYYY" | "YYYYY" => signed_pad(year, token.len()),
        "YYYYYY" => format!("{}{}", if year < 0 { "" } else { "+" }, signed_pad(year, 6)),
        "Q" => quarter.to_string(),
        "Qo" => ordinal(2, quarter),
        "M" => month.to_string(),
        "MM" => format!("{month:02}"),
        "MMM" => name(1, (month - 1) as usize),
        "MMMM" => name(0, (month - 1) as usize),
        "Mo" => ordinal(2, month),
        "D" => day.to_string(),
        "DD" => format!("{day:02}"),
        "Do" => ordinal(0, day),
        "DDD" => day_of_year.to_string(),
        "DDDD" => format!("{day_of_year:03}"),
        "DDDo" => ordinal(1, day_of_year),
        "d" | "e" => weekday.to_string(),
        "dd" => name(4, weekday as usize),
        "ddd" => name(3, weekday as usize),
        "dddd" => name(2, weekday as usize),
        "E" => date.weekday().to_monday_one_offset().to_string(),
        "W" | "WW" | "Wo" | "w" | "ww" | "wo" => {
            let iso = token.starts_with('W');
            let (week, _) = week_date(date, if iso { [1, 4] } else { locale.week });
            match token {
                "Wo" => ordinal(3, week),
                "wo" => ordinal(4, week),
                _ => signed_pad(week, token.len()),
            }
        }
        "a" | "A" => {
            let minute = (hour * 60 + i32::from(date.minute())) as u16;
            let changes = locale.meridiem[usize::from(token == "a")];
            changes[changes.partition_point(|&(start, _)| start <= minute) - 1]
                .1
                .to_string()
        }
        "H" => format_zoned(date, "G"),
        "HH" => format_zoned(date, "H"),
        "h" => format_zoned(date, "g"),
        "hh" => format_zoned(date, "h"),
        "hmm" => format_zoned(date, "gi"),
        "hmmss" => format_zoned(date, "gis"),
        "Hmm" => format_zoned(date, "Gi"),
        "Hmmss" => format_zoned(date, "Gis"),
        "k" | "kk" => signed_pad(if hour == 0 { 24 } else { hour }, token.len()),
        "m" => date.minute().to_string(),
        "mm" => format_zoned(date, "i"),
        "s" => date.second().to_string(),
        "ss" => format_zoned(date, "s"),
        "Z" => format_zoned(date, "P"),
        "ZZ" => format_zoned(date, "O"),
        "z" => format_zoned(date, "T"),
        "zz" => format_zoned(date, "e"),
        "x" => {
            let seconds = date.timestamp().as_second() - i64::from(date.timestamp().subsec_nanosecond() < 0);
            let micros = seconds as f64 * 1_000_000.0 + f64::from(date.subsec_nanosecond() / 1000);
            crate::php::echo(crate::php::round(micros / 1000.0, 0))
        }
        "X" => format_zoned(date, "U"),
        _ => match token.as_bytes()[0] {
            b'S' => format!("{:06}000", date.subsec_nanosecond() / 1000)[..token.len()].to_owned(),
            b'g' | b'G' => {
                let (_, week_year) = week_date(date, if token.starts_with('G') { [1, 4] } else { locale.week });
                signed_pad(week_year, token.len())
            }
            b'N' => {
                let index = match token.len() {
                    4 => 1,
                    5 => 2,
                    _ => 0,
                };
                Era::get(date, locale).map_or("", |era| era.label[index]).to_string()
            }
            b'y' => {
                let era_year = Era::get(date, locale).map_or(year, |era| era.year(year));
                if token == "yo" {
                    ordinal(5, era_year)
                } else {
                    signed_pad(era_year, token.len())
                }
            }
            _ => token.to_owned(),
        },
    }
}

fn signed_pad(value: i32, width: usize) -> String {
    let sign = if value < 0 { "-" } else { "" };
    format!("{sign}{:0width$}", value.unsigned_abs())
}

/// Carbon's `$date->locale($locale)->startOfWeek()`, using the locale's first weekday.
///
/// ```
/// use jiff::civil::date;
/// use laravel_rust_format_core::carbon::{Locale, start_of_week_in};
/// assert_eq!(start_of_week_in(Locale::new("ar"), date(2024, 5, 15)).unwrap().date(), date(2024, 5, 11));
/// ```
pub fn start_of_week_in(locale: Locale, date: impl CarbonInput) -> Result<ZonedDateTime> {
    super::start_of_week_on(date, locale_weekday(locale, 0)?)
}

/// Carbon's `$date->locale($locale)->endOfWeek()`, including the last microsecond.
///
/// ```
/// use jiff::civil::date;
/// use laravel_rust_format_core::carbon::{Locale, end_of_week_in};
/// assert_eq!(end_of_week_in(Locale::new("ar"), date(2024, 5, 15)).unwrap().date(), date(2024, 5, 17));
/// ```
pub fn end_of_week_in(locale: Locale, date: impl CarbonInput) -> Result<ZonedDateTime> {
    super::end_of_week_on(date, locale_weekday(locale, 6)?)
}

fn locale_weekday(locale: Locale, offset: i32) -> Result<jiff::civil::Weekday> {
    jiff::civil::Weekday::from_sunday_zero_offset(((locale.data().week[0] + offset) % 7) as i8)
        .map_err(|error| crate::Error::invalid_argument(error.to_string()))
}

/// Carbon's locale-sensitive `$date->week()`. The first day and the week containing
/// New Year follow the locale. Use [`iso_week_of_year`] for Carbon's standard ISO week.
///
/// ```
/// use jiff::civil::date;
/// use laravel_rust_format_core::carbon::{Locale, week_of_year_in};
/// assert_eq!(week_of_year_in(Locale::new("en"), date(2021, 1, 1)).unwrap(), 1);
/// ```
pub fn week_of_year_in(locale: Locale, date: impl CarbonInput) -> Result<i32> {
    Ok(week_date(&date.to_zoned_datetime()?, locale.data().week).0)
}

/// Carbon's `$date->weekOfYear` property or `$date->isoWeek()`. ISO weeks start
/// on Monday, and week one contains January 4.
///
/// ```
/// use jiff::civil::date;
/// use laravel_rust_format_core::carbon::iso_week_of_year;
/// assert_eq!(iso_week_of_year(date(2021, 1, 1)).unwrap(), 53);
/// ```
pub fn iso_week_of_year(date: impl CarbonInput) -> Result<i32> {
    Ok(week_date(&date.to_zoned_datetime()?, [1, 4]).0)
}

fn week_date(date: &ZonedDateTime, [first_day, january_day]: [i32; 2]) -> (i32, i32) {
    let day = i32::from(date.day_of_year()) - 1;
    let year = i32::from(date.year());
    let jan1 = (i32::from(date.weekday().to_sunday_zero_offset()) - day).rem_euclid(7);
    let start = |jan1: i32| january_day - 1 - (jan1 + january_day - 1 - first_day).rem_euclid(7);
    let days = i32::from(date.days_in_year());
    let this = start(jan1);
    let next = days + start((jan1 + days).rem_euclid(7));
    if day >= next {
        (1, year + 1)
    } else if day < this {
        let previous_year = year - 1;
        let leap = previous_year % 4 == 0 && (previous_year % 100 != 0 || previous_year % 400 == 0);
        let previous_days = 365 + i32::from(leap);
        let previous = start((jan1 - previous_days).rem_euclid(7)) - previous_days;
        ((day - previous) / 7 + 1, previous_year)
    } else {
        ((day - this) / 7 + 1, year)
    }
}

fn alternate_number(locale: &LocaleData, mut number: i32) -> String {
    let symbol = |n: i32| {
        usize::try_from(n)
            .ok()
            .and_then(|i| locale.alt_numbers.get(i).copied())
            .filter(|s| !s.is_empty())
    };
    if let Some(value) = symbol(number) {
        return value.to_owned();
    }
    let mut prefix = String::new();
    let base = if number > 99 && symbol(99).is_some() {
        for (power, label) in [10_000, 1_000, 100].into_iter().zip(locale.alt_powers) {
            if (power..power * 10).contains(&number) && !label.is_empty() {
                let units = number / power;
                number %= power;
                if units > 1 {
                    prefix.push_str(symbol(units).unwrap_or_default());
                }
                prefix.push_str(label);
            }
        }
        100
    } else if number > 9 && symbol(9).is_some() {
        10
    } else {
        return number.to_string();
    };

    let mut chunks = Vec::new();
    while number != 0 {
        let chunk = number % base;
        chunks.push(symbol(chunk).map_or_else(|| format!("alt_numbers.{chunk}"), str::to_owned));
        number /= base;
    }
    prefix.extend(chunks.iter().rev().map(String::as_str));
    prefix
}

/// The English form of Carbon's `translatedFormat($format)`, using PHP `date()` letters.
///
/// ```
/// use laravel_rust_format_core::carbon::translated_format;
/// let date = jiff::civil::date(2024, 2, 29);
/// assert_eq!(translated_format(date, "l, jS F Y").unwrap(), "Thursday, 29th February 2024");
/// ```
pub fn translated_format(date: impl CarbonInput, pattern: &str) -> Result<String> {
    translated_format_in(Locale::default(), date, pattern)
}

/// Carbon's `$date->locale($locale)->translatedFormat($format)`.
///
/// Uses PHP format letters. Word forms follow the converted format's context. Composite letters
/// such as `r` retain the output of PHP's raw formatter.
///
/// ```
/// use laravel_rust_format_core::carbon::{Locale, translated_format_in};
/// assert_eq!(translated_format_in(Locale::new("ru"), jiff::civil::date(2024, 5, 1), "j F").unwrap(),
///     "1 мая");
/// ```
pub fn translated_format_in(locale: Locale, date: impl CarbonInput, pattern: &str) -> Result<String> {
    let date = date.to_zoned_datetime()?;
    let locale = locale.data();
    let mut iso = String::new();
    let mut context = String::new();
    let mut chars = pattern.chars();
    while let Some(letter) = chars.next() {
        let translated = match letter {
            '\\' => {
                iso.push(letter);
                iso.extend(chars.next());
                continue;
            }
            'D' => "ddd",
            'l' => "dddd",
            'F' => "MMMM",
            'M' => "MMM",
            'a' => "a",
            'A' => "A",
            'S' => {
                let day = i32::from(date.day());
                let suffix = locale.ordinal(0, day).replace(&day.to_string(), "");
                iso.push('[');
                iso.push_str(&suffix);
                iso.push(']');
                context.push('[');
                context.push_str(&suffix);
                context.push(']');
                continue;
            }
            _ => {
                if let Some(replacement) = translated_context(letter) {
                    iso.push('[');
                    iso.push_str(&format_zoned(&date, letter.encode_utf8(&mut [0; 4])));
                    iso.push(']');
                    context.push_str(replacement);
                } else {
                    if letter.is_ascii_alphabetic() {
                        iso.push('\\');
                        context.push('\\');
                    }
                    iso.push(letter);
                    context.push(letter);
                }
                continue;
            }
        };
        iso.push_str(translated);
        context.push_str(translated);
    }
    Ok(render_iso(locale, &date, &iso, &context))
}

fn translated_context(letter: char) -> Option<&'static str> {
    Some(match letter {
        'm' => "MM",
        'd' => "DD",
        't' | 'j' => "D",
        'N' | 'w' => "e",
        'n' => "M",
        'o' | 'Y' => "YYYY",
        'y' => "YY",
        'g' => "h",
        'G' => "H",
        'h' => "hh",
        'H' => "HH",
        'i' => "mm",
        's' => "ss",
        'z' | 'W' | 'L' | 'X' | 'x' | 'B' | 'u' | 'v' | 'E' | 'e' | 'I' | 'O' | 'P' | 'p' | 'Z' | 'c' | 'r' | 'U'
        | 'T' => " ",
        _ => return None,
    })
}

/// The English form of Carbon's `calendar($reference)`.
///
/// The comparison uses the start of each date in the subject's time zone. At a distance of
/// seven days or more, the result uses Carbon's `L` format.
///
/// ```
/// use laravel_rust_format_core::carbon::calendar;
/// let day = jiff::civil::date(2024, 2, 29);
/// assert_eq!(calendar(day.at(14, 30, 0, 0), day).unwrap(), "Today at 2:30 PM");
/// ```
pub fn calendar(date: impl CarbonInput, reference: impl CarbonInput) -> Result<String> {
    calendar_in(Locale::default(), date, reference)
}

/// Carbon's `$date->locale($locale)->calendar($reference)` with its standard locale formats.
///
/// ```
/// use laravel_rust_format_core::carbon::{Locale, calendar_in};
/// let today = jiff::civil::date(2024, 2, 29);
/// let tomorrow = jiff::civil::date(2024, 3, 1).at(14, 30, 0, 0);
/// assert_eq!(calendar_in(Locale::new("fr"), tomorrow, today).unwrap(), "Demain à 14:30");
/// ```
pub fn calendar_in(locale: Locale, date: impl CarbonInput, reference: impl CarbonInput) -> Result<String> {
    let locale = locale.data();
    let date = date.to_zoned_datetime()?;
    let reference = reference.to_zoned_datetime()?.with_time_zone(date.time_zone().clone());
    let index = calendar_index(&date, &reference);
    let calendar = &locale.calendar[index];
    let weekday = date.weekday().to_sunday_zero_offset() as usize;
    let pattern = match (calendar.patterns, calendar.week) {
        ([pattern], _) => pattern,
        (patterns, CalendarWeek::None) => patterns[weekday],
        (patterns, CalendarWeek::Locale) => {
            let comparison_week = week_date(&reference, Locale::default().data().week).0;
            let different = week_date(&date, locale.week).0 != comparison_week;
            patterns[weekday * 2 + usize::from(different)]
        }
        (patterns, CalendarWeek::Iso) => {
            let different = week_date(&date, [1, 4]) != week_date(&reference, [1, 4]);
            patterns[weekday * 2 + usize::from(different)]
        }
    };
    Ok(render_iso(locale, &date, pattern, pattern))
}

fn calendar_index(date: &ZonedDateTime, reference: &ZonedDateTime) -> usize {
    let days = date.date().duration_since(reference.date()).as_secs() / 86_400;
    if days == 0 {
        return 0;
    }
    if days.abs() > 7 {
        return 5;
    }

    // A DST gap at midnight can move startOfDay() to a later wall time. Carbon interpolates
    // between adjacent days in that case, so compare to the anniversary of the earlier start.
    let (earlier, later) = if days < 0 { (date, reference) } else { (reference, date) };
    let zone = date.time_zone();
    let elapsed = earlier.date().to_zoned_datetime(zone.clone()).ok().and_then(|start| {
        let end = later.date().to_zoned_datetime(zone.clone()).ok()?;
        let anniversary = later
            .date()
            .to_datetime(start.time())
            .to_zoned_datetime(zone.clone())
            .ok()?;
        Some(end.cmp(&anniversary))
    });
    let elapsed = elapsed.unwrap_or(std::cmp::Ordering::Equal);
    let whole_days = days.abs() - i64::from(elapsed.is_lt());

    if whole_days >= 7 {
        5
    } else if days > 0 {
        whole_days.min(2) as usize
    } else if whole_days < 1 || whole_days == 1 && elapsed.is_eq() {
        3
    } else {
        4
    }
}

/// Carbon's `$date->locale($locale)->diffForHumans($other)` with the default one-part options.
///
/// Use [`Relative::Now`] for the wording Carbon uses when `$other` is omitted, or
/// [`Relative::To`] to provide a comparison instant with equivalent before/after wording.
///
/// ```
/// use laravel_rust_format_core::carbon::{Locale, Relative, diff_for_humans_in};
/// let now = "2024-02-29T14:30:00+00:00[UTC]".parse().unwrap();
/// let earlier = jiff::civil::date(2024, 2, 29).at(12, 30, 0, 0);
/// assert_eq!(diff_for_humans_in(Locale::new("fr"), earlier, Relative::Now(now)).unwrap(), "il y a 2 heures");
/// ```
pub fn diff_for_humans_in(locale: Locale, date: impl CarbonInput, relative: Relative<'_>) -> Result<String> {
    DiffForHumans::new().locale(locale).apply(date, relative)
}

#[cfg(all(test, feature = "carbon-locale-all"))]
mod tests {
    use super::{Locale, data_all};

    #[test]
    fn extended_codes_resolve_to_the_exported_catalogues() {
        for &(code, _) in data_all::LOCALES {
            assert_eq!(Locale::new(code).code(), code);
        }
    }
}
