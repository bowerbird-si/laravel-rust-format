//! Carbon 3.15.1 date periods with bounded iteration.
//!
//! | Rust | PHP |
//! | --- | --- |
//! | [`Period::new`] | `CarbonPeriod::create($start)` |
//! | [`Period::from_spec`] | `CarbonPeriod::createFromIso($spec)` |
//! | [`Period::spec`] | `$period->spec()` |
//! | [`Period::iter`] | `foreach ($period as $date)` |
//! | [`Period::to_array`] | `$period->toArray()` |

// Based on nesbot/carbon 3.15.1 (MIT), CarbonPeriod.php. See NOTICE.

use std::{fmt, fmt::Write as _, iter::FusedIterator};

use jiff::{Span, Timestamp, ZonedDateTime, tz::TimeZone};

use super::{CarbonInput, DiffForHumans, Interval, add_span, format::format_zoned, parse};
use crate::{Error, ErrorKind, Result, php::Limits};

/// Carbon's `CarbonPeriod` with an explicit start and optional end and recurrence count.
/// Building and formatting an open period is allowed. Iteration requires a bound.
///
/// ```
/// use jiff::civil::date;
/// use laravel_rust_format_core::carbon::Period;
/// let period = Period::new(date(2024, 1, 1)).unwrap().recurrences(2);
/// assert_eq!(period.to_string(), "2 times every 1 day from 2024-01-01");
/// ```
#[derive(Debug, Clone)]
#[must_use]
pub struct Period {
    start: ZonedDateTime,
    end: Option<ZonedDateTime>,
    interval: Option<Interval>,
    recurrences: Option<usize>,
    exclude_start: bool,
    exclude_end: bool,
}

impl Period {
    /// Start a `CarbonPeriod::create($start)` with its implicit one-day step.
    ///
    /// ```
    /// use jiff::civil::date;
    /// use laravel_rust_format_core::carbon::Period;
    /// assert_eq!(Period::new(date(2024, 2, 29)).unwrap().spec(), "2024-02-29T00:00:00+00:00");
    /// ```
    pub fn new(start: impl CarbonInput) -> Result<Self> {
        Ok(Self {
            start: super::calendar::date_input(start)?,
            end: None,
            interval: None,
            recurrences: None,
            exclude_start: false,
            exclude_end: false,
        })
    }

    /// Set Carbon's `$interval` argument or `setDateInterval($interval)`. Empty steps are rejected.
    ///
    /// ```
    /// use jiff::civil::date;
    /// use laravel_rust_format_core::carbon::{Interval, Period};
    /// let period = Period::new(date(2024, 1, 1)).unwrap().interval(Interval::hours(2)).unwrap();
    /// assert_eq!(period.spec(), "2024-01-01T00:00:00+00:00/PT2H");
    /// ```
    pub fn interval(mut self, interval: Interval) -> Result<Self> {
        if interval.parts().calendar_fields() == [0; 7] {
            return Err(Error::invalid_argument("Empty interval is not accepted."));
        }
        self.interval = Some(interval);
        Ok(self)
    }

    /// Set Carbon's `$end` or `setEndDate($end)`. Endpoints are inclusive by default.
    ///
    /// ```
    /// use jiff::civil::date;
    /// use laravel_rust_format_core::carbon::Period;
    /// let period = Period::new(date(2024, 1, 1)).unwrap().end(date(2024, 1, 3)).unwrap();
    /// assert_eq!(period.iter().unwrap().count(), 3);
    /// ```
    pub fn end(mut self, end: impl CarbonInput) -> Result<Self> {
        self.end = Some(super::calendar::date_input(end)?);
        Ok(self)
    }

    /// Set Carbon's `setRecurrences($count)`. The count limits yielded dates,
    /// including when the start date is excluded.
    ///
    /// ```
    /// use jiff::civil::date;
    /// use laravel_rust_format_core::carbon::Period;
    /// let period = Period::new(date(2024, 1, 1)).unwrap().recurrences(2).exclude_start(true);
    /// assert_eq!(period.iter().unwrap().map(|d| d.day()).collect::<Vec<_>>(), [2, 3]);
    /// ```
    pub const fn recurrences(mut self, count: usize) -> Self {
        self.recurrences = Some(count);
        self
    }

    /// Toggle Carbon's `EXCLUDE_START_DATE` option.
    ///
    /// ```
    /// use jiff::civil::date;
    /// use laravel_rust_format_core::carbon::Period;
    /// let p = Period::new(date(2024, 1, 1)).unwrap().recurrences(1).exclude_start(true);
    /// assert_eq!(p.iter().unwrap().next().unwrap().day(), 2);
    /// ```
    pub const fn exclude_start(mut self, excluded: bool) -> Self {
        self.exclude_start = excluded;
        self
    }

    /// Toggle Carbon's `EXCLUDE_END_DATE` option.
    ///
    /// ```
    /// use jiff::civil::date;
    /// use laravel_rust_format_core::carbon::Period;
    /// let p = Period::new(date(2024, 1, 1)).unwrap().end(date(2024, 1, 2)).unwrap().exclude_end(true);
    /// assert_eq!(p.iter().unwrap().count(), 1);
    /// ```
    pub const fn exclude_end(mut self, excluded: bool) -> Self {
        self.exclude_end = excluded;
        self
    }

    /// Carbon's `CarbonPeriod::createFromIso($spec)` with a full, explicit start date.
    /// Offset-free dates use UTC. `R` alone leaves the recurrence count open.
    ///
    /// ```
    /// use laravel_rust_format_core::carbon::Period;
    /// let p = Period::from_spec("R5/2024-01-01T00:00:00Z/P1D").unwrap();
    /// assert_eq!(p.spec(), "R5/2024-01-01T00:00:00+00:00/P1D");
    /// ```
    pub fn from_spec(spec: &str) -> Result<Self> {
        let invalid = || Error::invalid_argument("invalid ISO period");
        let mut parts = spec.split('/');
        let first = parts.next().ok_or_else(invalid)?;
        let (repeat, first) = if let Some(repeat) = first.strip_prefix('R') {
            let count = if repeat.is_empty() {
                None
            } else {
                Some(repeat.parse::<usize>().map_err(|_| invalid())?)
            };
            (count, parts.next().ok_or_else(invalid)?)
        } else {
            (None, first)
        };
        let start = parse_endpoint(first)?;
        let mut period = Self::new(start)?;
        period.recurrences = repeat;
        if let Some(second) = parts.next() {
            if second.starts_with('P') || second.starts_with("-P") {
                period = period.interval(Interval::from_spec(second)?)?;
                if let Some(end) = parts.next() {
                    period = period.end(parse_endpoint(end)?)?;
                }
            } else {
                period = period.end(parse_endpoint(second)?)?;
            }
        }
        if parts.next().is_some() {
            return Err(invalid());
        }
        Ok(period)
    }

    /// Carbon's `$period->spec()` or `toIso8601String()`. The implicit daily step is omitted.
    /// UTC is written as `+00:00` and exclusion flags are absent from the result.
    ///
    /// ```
    /// use laravel_rust_format_core::carbon::Period;
    /// assert_eq!(Period::from_spec("R2/2024-01-01/PT1H").unwrap().spec(),
    ///     "R2/2024-01-01T00:00:00+00:00/PT1H");
    /// ```
    pub fn spec(&self) -> String {
        let mut spec = String::new();
        if let Some(count) = self.recurrences {
            let _ = write!(spec, "R{count}/");
        }
        spec.push_str(&format_zoned(&self.start, "c"));
        if let Some(interval) = &self.interval {
            spec.push('/');
            spec.push_str(&interval.spec());
        }
        if let Some(end) = &self.end {
            spec.push('/');
            spec.push_str(&format_zoned(end, "c"));
        }
        spec
    }

    /// Iterate like Carbon's `foreach ($period as $date)`. An end or recurrence count
    /// must be set. Iteration stops at the limit or when the next date is unrepresentable
    /// or cannot progress toward the end. Use [`Period::iter_capped`] for an extra bound.
    ///
    /// ```
    /// use laravel_rust_format_core::carbon::Period;
    /// let p = Period::from_spec("2024-01-01/2024-01-03").unwrap();
    /// assert_eq!(p.iter().unwrap().count(), 3);
    /// ```
    pub fn iter(&self) -> Result<PeriodIter> {
        if self.end.is_none() && self.recurrences.is_none() {
            return Err(Error::invalid_argument(
                "period iteration requires an end, recurrence count, or cap",
            ));
        }
        self.iter_capped(usize::MAX)
    }

    /// Iterate over at most `cap` dates, including from a Carbon period with no end.
    ///
    /// ```
    /// use laravel_rust_format_core::carbon::Period;
    /// let p = Period::from_spec("2024-01-01").unwrap();
    /// assert_eq!(p.iter_capped(2).unwrap().count(), 2);
    /// ```
    pub fn iter_capped(&self, cap: usize) -> Result<PeriodIter> {
        let step = self.interval.clone().unwrap_or_else(|| Interval::days(1));
        let parts = step.parts();
        let original_zone = parts.has_time().then(|| self.start.time_zone().clone());
        let start = if original_zone.is_some() {
            self.start.with_time_zone(TimeZone::UTC)
        } else {
            self.start.clone()
        };
        Ok(PeriodIter {
            previous: None,
            start: Some(start),
            end: self.end.clone(),
            original_zone,
            step: Span::try_from(step)?,
            remaining: cap.min(self.recurrences.unwrap_or(usize::MAX)),
            descending: parts.invert,
            exclude_start: self.exclude_start,
            exclude_end: self.exclude_end,
        })
    }

    /// Carbon's `$period->toArray()`. The period must be bounded and the collected
    /// dates must fit in the crate's default collection budget.
    ///
    /// ```
    /// use laravel_rust_format_core::carbon::Period;
    /// let p = Period::from_spec("R2/2024-01-01/P3D").unwrap();
    /// assert_eq!(p.to_array().unwrap().last().unwrap().day(), 4);
    /// ```
    pub fn to_array(&self) -> Result<Vec<ZonedDateTime>> {
        let limit = Limits::default().collection_limit::<ZonedDateTime>();
        let dates: Vec<_> = self.iter()?.take(limit + 1).collect();
        if dates.len() > limit {
            return Err(Error::new(
                ErrorKind::LimitExceeded,
                "period collection item limit exceeded",
            ));
        }
        Ok(dates)
    }
}

fn parse_endpoint(text: &str) -> Result<ZonedDateTime> {
    if !text
        .trim_start()
        .starts_with(|character: char| character.is_ascii_digit() || character == '-')
    {
        return Err(Error::invalid_argument("ISO period requires an explicit date"));
    }
    parse(text, &TimeZone::UTC, Timestamp::UNIX_EPOCH)
}

impl fmt::Display for Period {
    /// Carbon's `$period->toString()`, in English.
    ///
    /// ```
    /// use laravel_rust_format_core::carbon::Period;
    /// let p = Period::from_spec("R1/2024-01-01/PT1H30M").unwrap();
    /// assert_eq!(p.to_string(), "Once every 1 hour and 30 minutes from 2024-01-01");
    /// ```
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let midnight = |date: &ZonedDateTime| date.hour() == 0 && date.minute() == 0 && date.second() == 0;
        let pattern = if midnight(&self.start) && self.end.as_ref().is_none_or(midnight) {
            "Y-m-d"
        } else {
            "Y-m-d H:i:s"
        };
        match self.recurrences {
            Some(1) => formatter.write_str("Once every ")?,
            Some(count) => write!(formatter, "{count} times every ")?,
            None => formatter.write_str("Every ")?,
        }
        let interval = self.interval.clone().unwrap_or_else(|| Interval::days(1));
        let label = interval
            .for_humans(&DiffForHumans::for_interval().join())
            .map_err(|_| fmt::Error)?;
        write!(formatter, "{label} from {}", format_zoned(&self.start, pattern))?;
        if let Some(end) = &self.end {
            write!(formatter, " to {}", format_zoned(end, pattern))?;
        }
        Ok(())
    }
}

/// A bounded stream of Carbon period dates. See [`Period::iter`].
///
/// ```
/// use laravel_rust_format_core::carbon::Period;
/// let p = Period::from_spec("R2/2024-01-01/P1D").unwrap();
/// assert_eq!(p.iter().unwrap().map(|d| d.day()).collect::<Vec<_>>(), [1, 2]);
/// ```
#[derive(Debug, Clone)]
pub struct PeriodIter {
    previous: Option<ZonedDateTime>,
    start: Option<ZonedDateTime>,
    end: Option<ZonedDateTime>,
    original_zone: Option<TimeZone>,
    step: Span,
    remaining: usize,
    descending: bool,
    exclude_start: bool,
    exclude_end: bool,
}

impl Iterator for PeriodIter {
    type Item = ZonedDateTime;

    fn next(&mut self) -> Option<Self::Item> {
        if self.remaining == 0 {
            return None;
        }
        let date = if let Some(start) = self.start.take() {
            if self.exclude_start {
                add_span(start, self.step).ok()?
            } else {
                start
            }
        } else {
            let previous = self.previous.take()?;
            let next = add_span(&previous, self.step).ok()?;
            if self.end.is_some() && (next == previous || (next < previous) != self.descending) {
                return None;
            }
            next
        };
        if let Some(end) = &self.end
            && ((date == *end && self.exclude_end) || (date != *end && (date > *end) != self.descending))
        {
            return None;
        }
        self.remaining -= 1;
        let output = self
            .original_zone
            .as_ref()
            .map_or_else(|| date.clone(), |zone| date.with_time_zone(zone.clone()));
        self.previous = Some(date);
        Some(output)
    }
}

impl FusedIterator for PeriodIter {}
