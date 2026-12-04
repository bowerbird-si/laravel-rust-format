//! Carbon 3.15.1 intervals and PHP's DateInterval formatting.
//!
//! | Rust | PHP |
//! | --- | --- |
//! | [`Interval::from_spec`] | `new CarbonInterval($spec)` |
//! | [`Interval::from_string`] | `CarbonInterval::fromString($text)` |
//! | [`Interval::cascade`] | `$interval->cascade()` |
//! | [`Interval::total`] | `$interval->total($unit)` |
//! | [`Interval::format`] | `$interval->format($pattern)` |
//! | [`Interval::spec`] | `$interval->spec()` |
//! | [`Interval::for_humans`] | `$interval->forHumans($options)` |

// Based on nesbot/carbon 3.15.1 (MIT), CarbonInterval.php. See NOTICE.

use std::{fmt, fmt::Write as _, str::FromStr};

use jiff::{Span, ZonedDateTime};

use super::{CalendarUnit, DiffForHumans, DifferenceOptions, diff_in_unit};
use crate::{Error, Result};

use CalendarUnit::{Day, Hour, Microsecond, Millisecond, Minute, Month, Second, Week, Year};
const UNITS: [CalendarUnit; 9] = [Year, Month, Week, Day, Hour, Minute, Second, Millisecond, Microsecond];
pub(super) const DEFAULT_RATIOS: [u32; 8] = [12, 4, 7, 24, 60, 60, 1000, 1000];

/// Carbon's `getCascadeFactors()` / `setCascadeFactors()` for an adjacent chain of units.
///
/// Defaults include 7 days/week and 4 weeks/month. Values are local to the operation.
/// The ratios affect duration totals and cascading. ISO and Jiff calendar weeks retain seven days.
///
/// ```
/// use laravel_rust_format_core::carbon::{CalendarUnit, CascadeFactors, Interval};
/// let work = CascadeFactors::default().with_ratio(CalendarUnit::Hour, 8).unwrap();
/// assert_eq!(Interval::hours(10).cascade_with(work).unwrap().spec(), "P1DT2H");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CascadeFactors([u32; 8]);

impl Default for CascadeFactors {
    fn default() -> Self {
        Self(DEFAULT_RATIOS)
    }
}

impl CascadeFactors {
    /// Set how many of the smaller unit fit in its next larger unit, as in Carbon's cascade map.
    ///
    /// ```
    /// use laravel_rust_format_core::carbon::{CalendarUnit, CascadeFactors, Interval};
    /// let factors = CascadeFactors::default().with_ratio(CalendarUnit::Day, 5).unwrap();
    /// assert_eq!(Interval::weeks(2).unwrap().total_with(CalendarUnit::Day, factors).unwrap(), 14.0);
    /// ```
    pub fn with_ratio(mut self, smaller: CalendarUnit, ratio: u32) -> Result<Self> {
        let index = unit_index(smaller)?;
        if index == 0 || ratio == 0 {
            return Err(Error::invalid_argument(
                "cascade requires a positive ratio to the next larger unit",
            ));
        }
        self.0[index - 1] = ratio;
        Ok(self)
    }
}

fn unit_index(unit: CalendarUnit) -> Result<usize> {
    UNITS
        .iter()
        .position(|&item| item == unit)
        .ok_or_else(|| Error::invalid_argument("unsupported interval unit"))
}

/// The fields of PHP's `DateInterval`. The day field includes weeks.
///
/// ```
/// use laravel_rust_format_core::carbon::{Interval, IntervalParts};
/// let mut parts = IntervalParts::default();
/// parts.hours = 1;
/// parts.minutes = 30;
/// assert_eq!(Interval::from_parts(parts).spec(), "PT1H30M");
/// ```
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct IntervalParts {
    /// PHP's `y`.
    pub years: i64,
    /// PHP's `m`.
    pub months: i64,
    /// PHP's `d`, including seven days per ISO week.
    pub days: i64,
    /// PHP's `h`.
    pub hours: i64,
    /// PHP's `i`.
    pub minutes: i64,
    /// PHP's `s`.
    pub seconds: i64,
    /// PHP's `f` in whole microseconds.
    pub microseconds: i64,
    /// PHP's `invert`, independent of the signs on individual fields.
    pub invert: bool,
}

/// Carbon's `CarbonInterval`. Components retain their magnitudes until explicitly cascaded.
///
/// ```
/// use laravel_rust_format_core::carbon::Interval;
/// assert_eq!(Interval::minutes(90).to_string(), "90 minutes");
/// assert_eq!(Interval::minutes(90).cascade().unwrap().to_string(), "1 hour 30 minutes");
/// ```
#[derive(Debug, Clone, Default)]
pub struct Interval {
    parts: IntervalParts,
    total_days: Option<i64>,
    endpoints: Option<Box<(ZonedDateTime, ZonedDateTime, bool)>>,
}

macro_rules! constructor {
    ($field:ident, $php:literal, $spec:literal) => {
        #[doc = concat!("Carbon's `CarbonInterval::", $php, "($count)` with an integer count.\n\n",
                                    "```\nuse laravel_rust_format_core::carbon::Interval;\nassert_eq!(Interval::",
                                    stringify!($field), "(2).spec(), \"", $spec, "\");\n```")]
        pub fn $field(count: i64) -> Self {
            Self::from_parts(IntervalParts {
                $field: count,
                ..IntervalParts::default()
            })
        }
    };
}

impl Interval {
    constructor!(years, "years", "P2Y");
    constructor!(months, "months", "P2M");
    constructor!(days, "days", "P2D");
    constructor!(hours, "hours", "PT2H");
    constructor!(minutes, "minutes", "PT2M");
    constructor!(seconds, "seconds", "PT2S");

    /// Carbon's `CarbonInterval::weeks($count)`. Each week is stored as seven days.
    ///
    /// ```
    /// use laravel_rust_format_core::carbon::Interval;
    /// assert_eq!(Interval::weeks(2).unwrap().spec(), "P14D");
    /// ```
    pub fn weeks(count: i64) -> Result<Self> {
        Ok(Self::days(narrow(i128::from(count) * 7)?))
    }

    /// Carbon's `CarbonInterval::milliseconds($count)`.
    ///
    /// ```
    /// use laravel_rust_format_core::carbon::Interval;
    /// assert_eq!(Interval::milliseconds(2).unwrap().format("%F"), "002000");
    /// ```
    pub fn milliseconds(count: i64) -> Result<Self> {
        Ok(Self::microseconds(narrow(i128::from(count) * 1000)?))
    }

    /// Carbon's `CarbonInterval::microseconds($count)`, including PHP's fractional storage conversion.
    ///
    /// ```
    /// use laravel_rust_format_core::carbon::Interval;
    /// assert_eq!(Interval::microseconds(1001).format("%f"), "1000");
    /// ```
    pub fn microseconds(count: i64) -> Self {
        Self::from_parts(IntervalParts {
            microseconds: stored_micros(count),
            ..IntervalParts::default()
        })
    }

    /// Construct from explicit DateInterval fields, as when setting its component properties.
    /// The fields are already in whole microseconds and are used as supplied.
    ///
    /// ```
    /// use laravel_rust_format_core::carbon::{Interval, IntervalParts};
    /// let mut parts = IntervalParts::default();
    /// parts.minutes = -90;
    /// assert_eq!(Interval::from_parts(parts).format("%r%i"), "-90");
    /// ```
    pub const fn from_parts(parts: IntervalParts) -> Self {
        Self {
            parts,
            total_days: None,
            endpoints: None,
        }
    }

    /// PHP's `y/m/d/h/i/s/f/invert` as a value.
    ///
    /// ```
    /// use laravel_rust_format_core::carbon::Interval;
    /// assert_eq!(Interval::minutes(90).parts().minutes, 90);
    /// ```
    pub const fn parts(&self) -> IntervalParts {
        self.parts
    }

    /// Carbon's `$interval->weeks` computed from the day field.
    ///
    /// ```
    /// use laravel_rust_format_core::carbon::Interval;
    /// assert_eq!(Interval::days(17).whole_weeks(), 2);
    /// ```
    pub const fn whole_weeks(&self) -> i64 {
        self.parts.days / 7
    }

    /// PHP's `days` property, available only on a date difference.
    ///
    /// ```
    /// use laravel_rust_format_core::carbon::{Interval, diff};
    /// use jiff::civil::date;
    /// assert_eq!(Interval::days(2).total_days(), None);
    /// assert_eq!(diff(date(2024, 1, 1), date(2024, 1, 3)).unwrap().total_days(), Some(2));
    /// ```
    pub const fn total_days(&self) -> Option<i64> {
        self.total_days
    }

    /// Carbon's `$interval->invert($inverted)`. Set the sign flag independently of the fields.
    ///
    /// ```
    /// use laravel_rust_format_core::carbon::Interval;
    /// assert_eq!(Interval::days(2).invert(true).format("%r%d"), "-2");
    /// ```
    pub fn invert(mut self, inverted: bool) -> Self {
        if self.parts.invert != inverted {
            self.endpoints = None;
            self.parts.invert = inverted;
        }
        self
    }

    /// Parse `new CarbonInterval($spec)` using ISO duration designators, including weeks.
    ///
    /// ```
    /// use laravel_rust_format_core::carbon::Interval;
    /// assert_eq!(Interval::from_spec("P1Y2M3DT4H").unwrap().spec(), "P1Y2M3DT4H");
    /// ```
    pub fn from_spec(spec: &str) -> Result<Self> {
        parse_spec(spec)
    }

    /// Carbon's `CarbonInterval::fromString($text)` for English unit names and abbreviations.
    /// Fractional weeks, days and clock units carry to smaller units.
    ///
    /// ```
    /// use laravel_rust_format_core::carbon::Interval;
    /// assert_eq!(Interval::from_string("2w 1.5h 20ms").unwrap().spec_with(true, false),
    ///     "P14DT1H30M0.020000S");
    /// ```
    pub fn from_string(text: &str) -> Result<Self> {
        parse_units(text)
    }

    /// Carbon's `$interval->cascade()` with the default conversion factors.
    ///
    /// ```
    /// use laravel_rust_format_core::carbon::Interval;
    /// assert_eq!(Interval::days(28).cascade().unwrap().spec(), "P1M");
    /// ```
    pub fn cascade(self) -> Result<Self> {
        self.cascade_with(CascadeFactors::default())
    }

    /// Carbon's `cascade()` using a local equivalent of `setCascadeFactors()`.
    ///
    /// ```
    /// use laravel_rust_format_core::carbon::{CalendarUnit, CascadeFactors, Interval};
    /// let factors = CascadeFactors::default().with_ratio(CalendarUnit::Hour, 8).unwrap();
    /// assert_eq!(Interval::hours(9).cascade_with(factors).unwrap().spec(), "P1DT1H");
    /// ```
    pub fn cascade_with(mut self, factors: CascadeFactors) -> Result<Self> {
        let days_per_week = i64::from(factors.0[2]);
        let mut original = self.parts.values(days_per_week).map(i128::from);
        let micros = i128::from(self.parts.microseconds);
        let ratio = i128::from(factors.0[7]);
        original[7] = micros / ratio;
        original[8] = micros % ratio;
        let carry = |mut values: [i128; 9]| {
            for index in (0..8).rev() {
                let ratio = i128::from(factors.0[index]);
                values[index] += values[index + 1].div_euclid(ratio);
                values[index + 1] = values[index + 1].rem_euclid(ratio);
            }
            values
        };
        let mut values = carry(original);
        let negative = values.iter().any(|&value| value < 0);
        if negative && values.iter().any(|&value| value > 0) {
            values = carry(original.map(|value| -value));
        } else if negative {
            values = values.map(|value| -value);
        }
        let [years, months, weeks, days, hours, minutes, seconds, millis, micros] = values;
        let parts = IntervalParts {
            years: narrow(years)?,
            months: narrow(months)?,
            days: narrow(weeks * i128::from(days_per_week) + days)?,
            hours: narrow(hours)?,
            minutes: narrow(minutes)?,
            seconds: narrow(seconds)?,
            microseconds: stored_micros(narrow(millis * i128::from(factors.0[7]) + micros)?),
            invert: self.parts.invert ^ negative,
        };
        if self.parts != parts {
            self.endpoints = None;
            self.parts = parts;
        }
        Ok(self)
    }

    /// Carbon's `$interval->total($unit)`, using default factors for an unanchored interval.
    ///
    /// ```
    /// use laravel_rust_format_core::carbon::{CalendarUnit, Interval};
    /// assert_eq!(Interval::minutes(90).total(CalendarUnit::Hour).unwrap(), 1.5);
    /// ```
    pub fn total(&self, unit: CalendarUnit) -> Result<f64> {
        self.total_with(unit, CascadeFactors::default())
    }

    /// Carbon's `total($unit)` with explicit cascade ratios. A date difference uses its
    /// original endpoints, as Carbon does, including the actual length of a DST day.
    ///
    /// ```
    /// use laravel_rust_format_core::carbon::{CalendarUnit, CascadeFactors, Interval};
    /// let factors = CascadeFactors::default().with_ratio(CalendarUnit::Hour, 8).unwrap();
    /// assert_eq!(Interval::days(2).total_with(CalendarUnit::Hour, factors).unwrap(), 16.0);
    /// ```
    pub fn total_with(&self, unit: CalendarUnit, factors: CascadeFactors) -> Result<f64> {
        let mut index = unit_index(unit)?;
        if let Some((start, end, absolute)) = self.endpoints.as_deref() {
            return diff_in_unit(start, end, unit, DifferenceOptions::default().absolute(*absolute));
        }
        let day_ratio = i64::from(factors.0[2]);
        let values = self.parts.values(day_ratio);
        if unit == Week {
            index += 1;
        }
        // Keep Carbon's accumulation order for fractional totals.
        let mut value = 0.0;
        for sub in (index + 1..values.len()).rev() {
            value = (value + values[sub] as f64) / f64::from(factors.0[sub - 1]);
        }
        value += values[index] as f64;
        let mut factor = 1.0;
        for upper in (0..index).rev() {
            factor *= f64::from(factors.0[upper]);
            value += values[upper] as f64 * factor;
        }
        if self.parts.invert {
            value = -value;
        }
        if unit == Week {
            value /= day_ratio as f64;
        }
        Ok(value)
    }

    /// Carbon's `$interval->spec()`. Default output omits fractions and uses unsigned fields.
    ///
    /// ```
    /// use laravel_rust_format_core::carbon::Interval;
    /// assert_eq!(Interval::minutes(-90).spec(), "PT90M");
    /// ```
    pub fn spec(&self) -> String {
        self.spec_with(false, false)
    }

    /// Carbon's `spec($microseconds, $withNegatives)`. Signed output preserves the invert prefix.
    ///
    /// ```
    /// use laravel_rust_format_core::carbon::Interval;
    /// let interval = Interval::from_spec("PT1.25S").unwrap().invert(true);
    /// assert_eq!(interval.spec_with(true, true), "-PT1.250000S");
    /// ```
    pub fn spec_with(&self, microseconds: bool, with_negatives: bool) -> String {
        let p = self.parts;
        let component = |value: i64| {
            if with_negatives {
                i128::from(value)
            } else {
                i128::from(value).abs()
            }
        };
        let mut spec = String::new();
        if with_negatives && p.invert {
            spec.push('-');
        }
        spec.push('P');
        for (value, designator) in [(p.years, 'Y'), (p.months, 'M'), (p.days, 'D')] {
            if value != 0 {
                let _ = write!(spec, "{}{designator}", component(value));
            }
        }
        if p.hours != 0 || p.minutes != 0 || p.seconds != 0 || microseconds && p.microseconds != 0 {
            spec.push('T');
            for (value, designator) in [(p.hours, 'H'), (p.minutes, 'M')] {
                if value != 0 {
                    let _ = write!(spec, "{}{designator}", component(value));
                }
            }
            if microseconds && p.microseconds != 0 {
                let micros = component(p.seconds) * 1_000_000 + component(p.microseconds);
                let sign = if micros < 0 { "-" } else { "" };
                let absolute = micros.abs();
                let _ = write!(spec, "{sign}{}.{:06}S", absolute / 1_000_000, absolute % 1_000_000);
            } else if p.seconds != 0 {
                let _ = write!(spec, "{}S", component(p.seconds));
            }
        }
        if spec == "P" { "PT0S".into() } else { spec }
    }

    /// PHP's `DateInterval::format($pattern)`. Uppercase components are zero-padded.
    /// `%a` prints total days from a date difference. Unknown letters pass through.
    ///
    /// ```
    /// use laravel_rust_format_core::carbon::Interval;
    /// let interval = Interval::from_spec("P2DT1H5M0.25S").unwrap();
    /// assert_eq!(interval.format("%R%d %H:%I:%S.%F (%a)"), "+2 01:05:00.250000 ((unknown))");
    /// ```
    pub fn format(&self, pattern: &str) -> String {
        let p = self.parts;
        let mut output = String::new();
        let mut chars = pattern.chars();
        while let Some(character) = chars.next() {
            if character != '%' {
                output.push(character);
                continue;
            }
            let Some(token) = chars.next() else { break };
            let value = match token.to_ascii_lowercase() {
                'y' => p.years,
                'm' => p.months,
                'd' => p.days,
                'h' => p.hours,
                'i' => p.minutes,
                's' => p.seconds,
                'f' => p.microseconds,
                _ => {
                    match token {
                        '%' => output.push('%'),
                        'a' => match self.total_days {
                            Some(days) => {
                                let _ = write!(output, "{days}");
                            }
                            None => output.push_str("(unknown)"),
                        },
                        'R' | 'r' if p.invert => output.push('-'),
                        'R' => output.push('+'),
                        'r' => {}
                        _ => {
                            output.push('%');
                            output.push(token);
                        }
                    }
                    continue;
                }
            };
            let width = match token {
                'F' => 6,
                c if c.is_ascii_uppercase() => 2,
                _ => 0,
            };
            let _ = write!(output, "{value:0width$}");
        }
        output
    }

    /// Carbon's `$interval->forHumans($options)`. Start with [`DiffForHumans::for_interval`]
    /// for the standalone defaults of absolute syntax and unlimited parts.
    ///
    /// ```
    /// use laravel_rust_format_core::carbon::{DiffForHumans, Interval};
    /// let options = DiffForHumans::for_interval().join();
    /// assert_eq!(Interval::minutes(90).cascade().unwrap().for_humans(&options).unwrap(),
    ///     "1 hour and 30 minutes");
    /// ```
    pub fn for_humans(&self, options: &DiffForHumans<'_>) -> Result<String> {
        options.render_interval(self.parts)
    }

    pub(super) fn from_difference(
        parts: IntervalParts,
        days: i64,
        start: ZonedDateTime,
        end: ZonedDateTime,
        absolute: bool,
    ) -> Self {
        Self {
            parts,
            total_days: Some(days),
            endpoints: Some(Box::new((start, end, absolute))),
        }
    }
}

impl IntervalParts {
    pub(super) fn values(self, days_per_week: i64) -> [i64; 9] {
        [
            self.years,
            self.months,
            self.days / days_per_week,
            self.days % days_per_week,
            self.hours,
            self.minutes,
            self.seconds,
            self.microseconds / 1000,
            self.microseconds % 1000,
        ]
    }

    pub(super) fn has_time(self) -> bool {
        self.hours != 0 || self.minutes != 0 || self.seconds != 0 || self.microseconds != 0
    }

    pub(super) fn calendar_fields(self) -> [i64; 7] {
        [
            self.years,
            self.months,
            self.days,
            self.hours,
            self.minutes,
            self.seconds,
            self.microseconds,
        ]
    }
}

fn narrow(value: i128) -> Result<i64> {
    i64::try_from(value).map_err(|_| Error::invalid_argument("interval component overflow"))
}

fn stored_micros(microseconds: i64) -> i64 {
    (microseconds as f64 / 1_000_000.0 * 1_000_000.0) as i64
}

impl fmt::Display for Interval {
    /// Carbon's `CarbonInterval::__toString()`, in the default English locale.
    ///
    /// ```
    /// use laravel_rust_format_core::carbon::Interval;
    /// assert_eq!(Interval::seconds(2).to_string(), "2 seconds");
    /// ```
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(
            &self
                .for_humans(&DiffForHumans::for_interval())
                .map_err(|_| fmt::Error)?,
        )
    }
}

impl FromStr for Interval {
    type Err = Error;

    /// Parse an ISO spec or a compact English definition, as with `CarbonInterval::make($value)`.
    ///
    /// ```
    /// use laravel_rust_format_core::carbon::Interval;
    /// assert_eq!("1h 5m".parse::<Interval>().unwrap().spec(), "PT1H5M");
    /// ```
    fn from_str(text: &str) -> Result<Self> {
        let text = text.trim();
        if text.starts_with('P') || text.starts_with("-P") {
            Self::from_spec(text)
        } else {
            Self::from_string(text)
        }
    }
}

impl From<Span> for Interval {
    /// Convert Jiff's span to Carbon fields, collapsing weeks and discarding sub-microsecond precision.
    ///
    /// ```
    /// use laravel_rust_format_core::carbon::Interval;
    /// assert_eq!(Interval::from(jiff::Span::new().weeks(-2)).format("%r%d"), "-14");
    /// ```
    fn from(span: Span) -> Self {
        Self::from_parts(IntervalParts {
            years: i64::from(span.get_years()).abs(),
            months: i64::from(span.get_months()).abs(),
            days: (i64::from(span.get_weeks()) * 7 + i64::from(span.get_days())).abs(),
            hours: i64::from(span.get_hours()).abs(),
            minutes: span.get_minutes().abs(),
            seconds: span.get_seconds().abs(),
            microseconds: (span.get_milliseconds() * 1000 + span.get_microseconds() + span.get_nanoseconds() / 1000)
                .abs(),
            invert: span.is_negative(),
        })
    }
}

impl TryFrom<Interval> for Span {
    type Error = Error;

    /// Convert Carbon fields to a Jiff span. Mixed component signs and values outside the
    /// range of a Jiff span return an error. Date-difference metadata stays in the interval.
    ///
    /// ```
    /// use laravel_rust_format_core::carbon::Interval;
    /// let span = jiff::Span::try_from(Interval::minutes(90).invert(true)).unwrap();
    /// assert_eq!(span.get_minutes(), -90);
    /// ```
    fn try_from(interval: Interval) -> Result<Self> {
        let values = interval.parts.calendar_fields();
        if values.iter().any(|&value| value < 0) && values.iter().any(|&value| value > 0) {
            return Err(Error::invalid_argument(
                "Jiff spans require a common sign on all fields",
            ));
        }
        let mut signed = values;
        if interval.parts.invert {
            for value in &mut signed {
                *value = narrow(-i128::from(*value))?;
            }
        }
        let [y, m, d, h, min, s, us] = signed;
        Span::new()
            .try_years(y)
            .and_then(|span| span.try_months(m))
            .and_then(|span| span.try_days(d))
            .and_then(|span| span.try_hours(h))
            .and_then(|span| span.try_minutes(min))
            .and_then(|span| span.try_seconds(s))
            .and_then(|span| span.try_microseconds(us))
            .map_err(|error| Error::invalid_argument(error.to_string()))
    }
}

fn parse_spec(spec: &str) -> Result<Interval> {
    let invalid = || Error::invalid_argument(format!("Invalid duration: {spec}"));
    let inverted = spec.starts_with('-');
    let mut rest = spec
        .strip_prefix('-')
        .unwrap_or(spec)
        .strip_prefix('P')
        .ok_or_else(invalid)?;
    let mut fields = [None; 7];
    let mut time = false;
    let mut next = 0;
    while !rest.is_empty() {
        if let Some(after) = rest.strip_prefix('T').filter(|_| !time) {
            time = true;
            rest = after;
            continue;
        }
        let end = rest
            .find(|c: char| !matches!(c, '0'..='9' | '+' | '-' | '.'))
            .ok_or_else(invalid)?;
        let (number, suffix) = rest.split_at(end);
        let unit = match (time, suffix.as_bytes()[0]) {
            (false, b'Y') => 0,
            (false, b'M') => 1,
            (false, b'W') => 2,
            (false, b'D') => 3,
            (true, b'H') => 4,
            (true, b'M') => 5,
            (true, b'S') => 6,
            _ => return Err(invalid()),
        };
        if unit < next || number.is_empty() {
            return Err(invalid());
        }
        next = unit + 1;
        fields[unit] = Some(number);
        rest = &suffix[1..];
    }

    let native = fields.iter().flatten().next().is_some()
        && fields
            .iter()
            .flatten()
            .all(|text| text.bytes().all(|byte| byte.is_ascii_digit()));
    let mut whole = [0; 7];
    let mut fraction = [0.0; 7];
    for (index, text) in fields.into_iter().enumerate() {
        let Some(text) = text else { continue };
        let (integer, decimal) = text.split_once('.').unwrap_or((text, ""));
        whole[index] = match integer {
            "-" | "+" | "" if !decimal.is_empty() => 0,
            _ => integer.parse::<i64>().map_err(|_| invalid())?,
        };
        if !decimal.is_empty() {
            if !decimal.bytes().all(|byte| byte.is_ascii_digit()) {
                return Err(invalid());
            }
            fraction[index] = text.parse::<f64>().map_err(|_| invalid())? - whole[index] as f64;
        } else if text.ends_with('.') {
            return Err(invalid());
        }
    }

    let [years, months, weeks, days, hours, minutes, seconds] = whole;
    let [
        _,
        _,
        week_fraction,
        day_fraction,
        hour_fraction,
        minute_fraction,
        second_fraction,
    ] = fraction;
    let fractional_days = week_fraction * 7.0 + day_fraction;
    let days = i128::from(weeks) * 7 + i128::from(days);
    let combined_days = if fractional_days < 0.0 && days > 0 {
        days + fractional_days.floor() as i128
    } else if fractional_days > 0.0 && days < 0 {
        days + fractional_days.ceil() as i128
    } else {
        days + fractional_days.trunc() as i128
    };
    let micros = fields[6]
        .and_then(|text| text.split_once('.').map(|(_, digits)| digits))
        .map_or(Ok(0), |digits| {
            let digits = &digits[..digits.len().min(6)];
            Ok::<_, Error>(digits.parse::<i64>().map_err(|_| invalid())? * 10i64.pow(6 - digits.len() as u32))
        })?;
    let microseconds = stored_micros(micros);
    let values = [years, months, narrow(combined_days)?, hours, minutes, seconds];
    let mut adjusted = values.map(i128::from);
    let mut invert = native && inverted;
    if !native && fraction.iter().any(|&value| value != 0.0) {
        // The ISO fallback truncates fields, adds an English relative interval for
        // their fractions, then applies the negative field setters from the spec.
        let day_remainder = fractional_days - (combined_days - days) as f64;
        let delta = parse_units(&format!(
            "{day_remainder:.14}d {hour_fraction:.14}h {minute_fraction:.14}m {:.6}s {} microseconds",
            second_fraction - micros as f64 / 1_000_000.0,
            micros - microseconds,
        ))?
        .parts;
        for (target, component) in adjusted.iter_mut().zip(delta.calendar_fields()) {
            *target += i128::from(component);
        }
        let combined_micros = i128::from(microseconds) + i128::from(delta.microseconds);
        if adjusted.iter().all(|&value| value <= 0)
            && combined_micros <= 0
            && (adjusted.iter().any(|&value| value < 0) || combined_micros < 0)
        {
            adjusted = adjusted.map(|value| -value);
            invert = true;
        }
    }
    for (value, original) in adjusted.iter_mut().zip(values) {
        if original < 0 {
            *value = i128::from(original);
        }
    }
    if weeks < 0 {
        adjusted[2] = i128::from(weeks) * 7;
    }
    if whole[3] < 0 {
        adjusted[2] = i128::from(whole[3]);
    }
    let [years, months, days, hours, minutes, seconds] = adjusted;
    Ok(Interval::from_parts(IntervalParts {
        years: narrow(years)?,
        months: narrow(months)?,
        days: narrow(days)?,
        hours: narrow(hours)?,
        minutes: narrow(minutes)?,
        seconds: narrow(seconds)?,
        microseconds,
        invert,
    }))
}

fn parse_units(text: &str) -> Result<Interval> {
    let invalid = || Error::invalid_argument(format!("Invalid interval definition: {text}"));
    let mut rest = text.trim();
    let mut units = [0i128; 9];
    while !rest.is_empty() {
        let number_len = rest
            .bytes()
            .take_while(|byte| matches!(byte, b'-' | b'0'..=b'9' | b'.'))
            .count();
        let (number, after) = rest.split_at(number_len);
        let after = after.trim_start();
        let unit_len = after
            .find(|c: char| c.is_whitespace() || c.is_ascii_digit() || c == '-')
            .unwrap_or(after.len());
        let (unit, remaining) = after.split_at(unit_len);
        rest = remaining.trim_start();
        let (index, multiple) = match unit.to_ascii_lowercase().as_str() {
            "millennia" | "millennium" => (0, 1000),
            "century" | "centuries" => (0, 100),
            "decade" | "decades" => (0, 10),
            "year" | "years" | "y" | "yr" | "yrs" => (0, 1),
            "quarter" | "quarters" => (1, 3),
            "month" | "months" | "mo" | "mos" => (1, 1),
            "week" | "weeks" | "w" => (2, 1),
            "day" | "days" | "d" => (3, 1),
            "hour" | "hours" | "h" => (4, 1),
            "minute" | "minutes" | "m" => (5, 1),
            "second" | "seconds" | "s" => (6, 1),
            "millisecond" | "milliseconds" | "milli" | "ms" => (7, 1),
            "microsecond" | "microseconds" | "micro" | "µs" => (8, 1),
            _ => return Err(invalid()),
        };
        let (integer, decimal) = number.split_once('.').unwrap_or((number, ""));
        let whole = integer.parse::<i64>().map_err(|_| invalid())?;
        units[index] += i128::from(whole) * multiple;
        if !decimal.is_empty() {
            let value = number.parse::<f64>().map_err(|_| invalid())?;
            let mut fraction = value - whole as f64;
            for sub in index.max(2)..8 {
                if index < 2 || (fraction * 1_000_000.0).round() == 0.0 {
                    break;
                }
                fraction *= f64::from(DEFAULT_RATIOS[sub]);
                let count = if sub == 7 { fraction.round() } else { fraction.trunc() };
                units[sub + 1] += count as i128;
                fraction -= count;
            }
        }
    }
    let [years, months, weeks, days, hours, minutes, seconds, millis, micros] = units;
    // Carbon's constructor first folds positive weeks into days and then
    // applies negative setters in argument order.
    let days = if days < 0 {
        days
    } else if weeks < 0 {
        weeks * 7
    } else {
        weeks * 7 + days
    };
    Ok(Interval::from_parts(IntervalParts {
        years: narrow(years)?,
        months: narrow(months)?,
        days: narrow(days)?,
        hours: narrow(hours)?,
        minutes: narrow(minutes)?,
        seconds: narrow(seconds)?,
        microseconds: stored_micros(narrow(millis * 1000 + micros)?),
        invert: false,
    }))
}
