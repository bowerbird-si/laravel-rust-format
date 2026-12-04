//! English differences between dates, as in Carbon 3.15.1.
//!
//! | Rust | PHP |
//! | --- | --- |
//! | `diff_for_humans(date, Relative::Now(now))` | `$date->diffForHumans()` |
//! | `diff_for_humans(date, Relative::To(&other))` | `$date->diffForHumans($other)` |
//! | [`DiffForHumans`] | `$date->diffForHumans($other, $syntax, $short, $parts, $options)` and the options array |

// Interval formatting and rounding ported from Carbon (nesbot/carbon) 3.15.1, MIT,
// Copyright (c) Brian Nesbitt. English strings from src/Carbon/Lang/en.php by
// Milos Sakovic, Paul and Pete Scopes (pdscopes). See NOTICE.

use jiff::civil::{Date, DateTime, Time};
use jiff::tz::AmbiguousOffset;
use jiff::{SignedDuration, Timestamp, ZonedDateTime};

use super::CarbonInput;
use crate::Result;

const NO_ZERO_DIFF: u32 = 1;
const JUST_NOW: u32 = 2;
const ONE_DAY_WORDS: u32 = 4;
const TWO_DAY_WORDS: u32 = 8;
const SEQUENTIAL_PARTS_ONLY: u32 = 16;
const ROUND: u32 = 32;
const FLOOR: u32 = 64;
const CEIL: u32 = 128;

const MICROS_PER_SECOND: i64 = 1_000_000;
const MICROS_PER_DAY: i64 = 86_400 * MICROS_PER_SECOND;

/// Comparison reference for Carbon's `diffForHumans($other)`.
///
/// `Now` supplies the clock for PHP's omitted `$other` and uses `ago` / `from now`.
/// `To` supplies an explicit `$other` and uses `before` / `after`, even at the same instant.
///
/// ```
/// use laravel_rust_format_core::carbon::{Relative, diff_for_humans};
/// let now = "2026-12-03T14:30:00+00:00[UTC]".parse().unwrap();
/// let date = jiff::civil::date(2026, 12, 4).at(14, 30, 0, 0);
/// assert_eq!(diff_for_humans(date, Relative::To(&now)).unwrap(), "1 day after");
/// assert_eq!(diff_for_humans(date, Relative::Now(now)).unwrap(), "1 day from now");
/// ```
#[derive(Clone, Debug)]
pub enum Relative<'a> {
    /// Omit `$other` in PHP and use this instant as the clock.
    Now(ZonedDateTime),
    /// Pass this value as PHP's `$other`.
    To(&'a ZonedDateTime),
}

/// Carbon's `$syntax` parameter, independent of the comparison instant.
///
/// ```
/// use laravel_rust_format_core::carbon::{DiffForHumans, DiffSyntax, Relative};
/// let now = "2026-12-03T14:30:00+00:00[UTC]".parse().unwrap();
/// let earlier = jiff::civil::date(2026, 12, 3).at(14, 27, 0, 0);
/// assert_eq!(DiffForHumans::new().syntax(DiffSyntax::RelativeToOther)
///     .apply(earlier, Relative::Now(now)).unwrap(), "3 minutes before");
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DiffSyntax {
    /// `DIFF_RELATIVE_AUTO` selects the wording from [`Relative`].
    #[default]
    Auto,
    /// `DIFF_ABSOLUTE` returns the interval alone.
    Absolute,
    /// `DIFF_RELATIVE_TO_NOW` uses `ago` and `from now`.
    RelativeToNow,
    /// `DIFF_RELATIVE_TO_OTHER` uses `before` and `after`.
    RelativeToOther,
}

/// Format an English difference with Carbon's default `diffForHumans($other)` options.
///
/// The reference instant is always supplied by the caller. Carbon compares calendar fields in
/// the subject date's time zone, down to microsecond precision, and defaults to one part with
/// a minimum unit of seconds. For example, 30 days before December 3, 2026 is `1 month ago`,
/// while 30 days after is `4 weeks from now`. The framework's `for_humans` uses phrasing such as
/// `in 4 weeks` and `just now`. Carbon defaults to `4 weeks from now` and `0 seconds ago`.
///
///
/// ```
/// use laravel_rust_format_core::carbon::{Relative, diff_for_humans};
/// let now = "2026-12-03T14:30:00+00:00[UTC]".parse().unwrap();
/// let earlier = jiff::civil::date(2026, 12, 3).at(13, 0, 0, 0);
/// assert_eq!(diff_for_humans(earlier, Relative::Now(now)).unwrap(), "1 hour ago");
/// ```
pub fn diff_for_humans(date: impl CarbonInput, relative: Relative<'_>) -> Result<String> {
    DiffForHumans::new().apply(date, relative)
}

/// Builder for the English options to Carbon's `diffForHumans`.
///
/// | Carbon option | Builder | Effect |
/// | --- | --- | --- |
/// | `NO_ZERO_DIFF` (1) | [`DiffForHumans::no_zero_diff`] | Use 1 for an empty difference |
/// | `JUST_NOW` (2) | [`DiffForHumans::just_now`] | Use `just now` for an empty clock-relative difference |
/// | `ONE_DAY_WORDS` (4) | [`DiffForHumans::one_day_words`] | Use `yesterday` or `tomorrow` |
/// | `TWO_DAY_WORDS` (8) | [`DiffForHumans::two_day_words`] | Use `before yesterday` or `after tomorrow` |
/// | `SEQUENTIAL_PARTS_ONLY` (16) | [`DiffForHumans::sequential_parts_only`] | Stop after the first missing unit |
/// | `ROUND` (32) | [`DiffForHumans::round`] | Round excess parts to nearest, ties up |
/// | `FLOOR` (64) | [`DiffForHumans::floor`] | Round excess parts down on Carbon's reference calendar |
/// | `CEIL` (128) | [`DiffForHumans::ceil`] | Round excess parts up |
///
/// The flag precedence is `ROUND`, then `CEIL`, then `FLOOR`. The rounding flags act on the
/// full interval before any display cutoff, including fractional seconds.
///
/// ```
/// use laravel_rust_format_core::carbon::{DiffForHumans, Relative};
/// let now = "2026-12-03T14:30:00+00:00[UTC]".parse().unwrap();
/// let earlier = jiff::civil::date(2026, 12, 3).at(12, 0, 0, 0);
/// assert_eq!(DiffForHumans::new().parts(2).join().apply(earlier, Relative::Now(now)).unwrap(),
///     "2 hours and 30 minutes ago");
/// ```
#[must_use]
pub struct DiffForHumans<'a> {
    syntax: DiffSyntax,
    short: bool,
    article: bool,
    parts: usize,
    options: u32,
    join: Join<'a>,
    minimum: Option<Unit>,
    skip: &'a [&'a str],
}

enum Join<'a> {
    Glue(&'a str, &'a str),
    Custom(&'a dyn Fn(&[String]) -> String),
}

impl Default for DiffForHumans<'_> {
    fn default() -> Self {
        Self::new()
    }
}

impl<'a> DiffForHumans<'a> {
    /// Use the defaults of PHP's `diffForHumans()`, with one part and zero seconds at equality.
    ///
    /// ```
    /// use laravel_rust_format_core::carbon::{DiffForHumans, Relative};
    /// let now: jiff::ZonedDateTime = "2026-12-03T14:30:00+00:00[UTC]".parse().unwrap();
    /// assert_eq!(DiffForHumans::new().apply(&now, Relative::To(&now)).unwrap(), "0 seconds before");
    /// ```
    pub const fn new() -> Self {
        Self {
            syntax: DiffSyntax::Auto,
            short: false,
            article: false,
            parts: 1,
            options: 0,
            join: Join::Glue(" ", " "),
            minimum: Some(Unit::Second),
            skip: &[],
        }
    }

    /// Set Carbon's `$syntax` or `['syntax' => ...]` parameter.
    /// See [`DiffSyntax`] for an example of overriding the reference's default wording.
    ///
    /// ```
    /// # use laravel_rust_format_core::carbon::{DiffForHumans, Relative, DiffSyntax};
    /// # let now = "2026-12-03T14:30:00+00:00[UTC]".parse().unwrap();
    /// let date = jiff::civil::date(2026, 12, 3).at(13, 0, 0, 0);
    /// assert_eq!(DiffForHumans::new().syntax(DiffSyntax::RelativeToOther)
    ///     .apply(date, Relative::Now(now)).unwrap(), "1 hour before");
    /// ```
    pub fn syntax(mut self, syntax: DiffSyntax) -> Self {
        self.syntax = syntax;
        self
    }

    /// Use `DIFF_ABSOLUTE` syntax, such as `3 minutes`.
    ///
    /// ```
    /// # use laravel_rust_format_core::carbon::{DiffForHumans, Relative};
    /// # let now = "2026-12-03T14:30:00+00:00[UTC]".parse().unwrap();
    /// let date = jiff::civil::date(2026, 12, 3).at(13, 0, 0, 0);
    /// assert_eq!(DiffForHumans::new().absolute()
    ///     .apply(date, Relative::Now(now)).unwrap(), "1 hour");
    /// ```
    pub fn absolute(self) -> Self {
        self.syntax(DiffSyntax::Absolute)
    }

    /// Enable `$short` (or `['short' => true]`), such as `3m ago`, `2mos ago` and `1yr ago`.
    ///
    /// ```
    /// # use laravel_rust_format_core::carbon::{DiffForHumans, Relative};
    /// # let now = "2026-12-03T14:30:00+00:00[UTC]".parse().unwrap();
    /// let date = jiff::civil::date(2026, 12, 3).at(14, 27, 0, 0);
    /// assert_eq!(DiffForHumans::new().short()
    ///     .apply(date, Relative::Now(now)).unwrap(), "3m ago");
    /// ```
    pub fn short(mut self) -> Self {
        self.short = true;
        self
    }

    /// Set the maximum number of parts as in Carbon's `['parts' => $parts]` array.
    /// For example, 2 can display `2 hours 30 minutes ago`. Use -1 to show every part through the
    /// minimum unit. PHP's positional argument clamps to 1–7.
    ///
    /// ```
    /// # use laravel_rust_format_core::carbon::{DiffForHumans, Relative};
    /// # let now = "2026-12-03T14:30:00+00:00[UTC]".parse().unwrap();
    /// let date = jiff::civil::date(2026, 12, 3).at(12, 0, 0, 0);
    /// assert_eq!(DiffForHumans::new().parts(2)
    ///     .apply(date, Relative::Now(now)).unwrap(), "2 hours 30 minutes ago");
    /// ```
    pub fn parts(mut self, parts: i32) -> Self {
        self.parts = if parts == -1 { usize::MAX } else { parts.max(0) as usize };
        self
    }

    /// Use English list punctuation as with `['join' => true]`, giving `1 day, 2 hours and 3 minutes ago`.
    ///
    /// ```
    /// # use laravel_rust_format_core::carbon::{DiffForHumans, Relative};
    /// # let now = "2026-12-03T14:30:00+00:00[UTC]".parse().unwrap();
    /// let date = jiff::civil::date(2026, 12, 3).at(12, 0, 0, 0);
    /// assert_eq!(DiffForHumans::new().parts(2).join()
    ///     .apply(date, Relative::Now(now)).unwrap(), "2 hours and 30 minutes ago");
    /// ```
    pub fn join(self) -> Self {
        self.join_with_last(", ", " and ")
    }

    /// Set Carbon's string `join` option, for example `" / "` gives `2 hours / 30 minutes ago`.
    ///
    /// ```
    /// # use laravel_rust_format_core::carbon::{DiffForHumans, Relative};
    /// # let now = "2026-12-03T14:30:00+00:00[UTC]".parse().unwrap();
    /// let date = jiff::civil::date(2026, 12, 3).at(12, 0, 0, 0);
    /// assert_eq!(DiffForHumans::new().parts(2).join_with(" / ")
    ///     .apply(date, Relative::Now(now)).unwrap(), "2 hours / 30 minutes ago");
    /// ```
    pub fn join_with(self, glue: &'a str) -> Self {
        self.join_with_last(glue, glue)
    }

    /// Set Carbon's two-string `join` array. The second string is used before the last part.
    /// For example, `(", ", " + ")` gives `1 day, 2 hours + 3 minutes ago`.
    ///
    /// ```
    /// # use laravel_rust_format_core::carbon::{DiffForHumans, Relative};
    /// # let now = "2026-12-03T14:30:00+00:00[UTC]".parse().unwrap();
    /// let date = jiff::civil::date(2026, 12, 3).at(12, 0, 10, 0);
    /// assert_eq!(DiffForHumans::new().parts(3).join_with_last(", ", " + ")
    ///     .apply(date, Relative::Now(now)).unwrap(), "2 hours, 29 minutes + 50 seconds ago");
    /// ```
    pub fn join_with_last(mut self, glue: &'a str, last_glue: &'a str) -> Self {
        self.join = Join::Glue(glue, last_glue);
        self
    }

    /// Set Carbon's callable `join` option. The function receives the translated parts and
    /// returns their joined text, before Carbon applies any relative suffix.
    /// With one part and relative syntax, Carbon's unit translation takes precedence.
    ///
    /// ```
    /// # use laravel_rust_format_core::carbon::{DiffForHumans, Relative};
    /// # let now = "2026-12-03T14:30:00+00:00[UTC]".parse().unwrap();
    /// let date = jiff::civil::date(2026, 12, 3).at(12, 0, 0, 0);
    /// assert_eq!(DiffForHumans::new().parts(2).join_using(&|labels| labels.join(" + "))
    ///     .apply(date, Relative::Now(now)).unwrap(), "2 hours + 30 minutes ago");
    /// ```
    pub fn join_using(mut self, join: &'a dyn Fn(&[String]) -> String) -> Self {
        self.join = Join::Custom(join);
        self
    }

    /// Set Carbon's `aUnit` option, such as `an hour ago` or `a few seconds ago`.
    ///
    /// ```
    /// # use laravel_rust_format_core::carbon::{DiffForHumans, Relative};
    /// # let now = "2026-12-03T14:30:00+00:00[UTC]".parse().unwrap();
    /// let date = jiff::civil::date(2026, 12, 3).at(13, 0, 0, 0);
    /// assert_eq!(DiffForHumans::new().a_unit()
    ///     .apply(date, Relative::Now(now)).unwrap(), "an hour ago");
    /// ```
    pub fn a_unit(mut self) -> Self {
        self.article = true;
        self
    }

    /// Set Carbon's `minimumUnit` option using its singular name or shortcut.
    /// For example, `"ms"` allows `1 millisecond ago` and `"hour"` can yield `0 hours ago`.
    /// An unrecognized unit allows every part and leaves the empty fallback at seconds.
    ///
    /// ```
    /// # use laravel_rust_format_core::carbon::{DiffForHumans, Relative};
    /// # let now = "2026-12-03T14:30:00+00:00[UTC]".parse().unwrap();
    /// let date = jiff::civil::date(2026, 12, 3).at(14, 28, 0, 0);
    /// assert_eq!(DiffForHumans::new().minimum_unit("hour")
    ///     .apply(date, Relative::Now(now)).unwrap(), "0 hours ago");
    /// ```
    pub fn minimum_unit(mut self, unit: &str) -> Self {
        self.minimum = UNITS.iter().copied().find(|u| unit == u.name() || unit == u.short());
        self
    }

    /// Set Carbon's `skip` array using unit names, plurals or shortcuts.
    /// For example, skipping `"hour"` turns `2 hours 30 minutes ago` into `150 minutes ago`.
    ///
    /// ```
    /// # use laravel_rust_format_core::carbon::{DiffForHumans, Relative};
    /// # let now = "2026-12-03T14:30:00+00:00[UTC]".parse().unwrap();
    /// let date = jiff::civil::date(2026, 12, 3).at(12, 0, 0, 0);
    /// assert_eq!(DiffForHumans::new().skip(&["hour"])
    ///     .apply(date, Relative::Now(now)).unwrap(), "150 minutes ago");
    /// ```
    pub fn skip(mut self, units: &'a [&'a str]) -> Self {
        self.skip = units;
        self
    }

    /// Set Carbon's `$options` bit mask, replacing any previously set flags.
    /// For example, `options(6)` enables both `JUST_NOW` and `ONE_DAY_WORDS`.
    ///
    /// ```
    /// # use laravel_rust_format_core::carbon::{DiffForHumans, Relative};
    /// # let now = "2026-12-03T14:30:00+00:00[UTC]".parse().unwrap();
    /// let date = jiff::civil::date(2026, 12, 3).at(14, 30, 0, 0);
    /// assert_eq!(DiffForHumans::new().options(6)
    ///     .apply(date, Relative::Now(now)).unwrap(), "just now");
    /// ```
    pub fn options(mut self, options: u32) -> Self {
        self.options = options;
        self
    }

    /// Add Carbon's `NO_ZERO_DIFF`, giving `1 second ago` for an empty clock-relative difference.
    ///
    /// ```
    /// # use laravel_rust_format_core::carbon::{DiffForHumans, Relative};
    /// # let now = "2026-12-03T14:30:00+00:00[UTC]".parse().unwrap();
    /// let date = jiff::civil::date(2026, 12, 3).at(14, 30, 0, 0);
    /// assert_eq!(DiffForHumans::new().no_zero_diff()
    ///     .apply(date, Relative::Now(now)).unwrap(), "1 second ago");
    /// ```
    pub fn no_zero_diff(self) -> Self {
        self.flag(NO_ZERO_DIFF)
    }

    /// Add Carbon's `JUST_NOW`, giving `just now` for an empty clock-relative difference.
    ///
    /// ```
    /// # use laravel_rust_format_core::carbon::{DiffForHumans, Relative};
    /// # let now = "2026-12-03T14:30:00+00:00[UTC]".parse().unwrap();
    /// let date = jiff::civil::date(2026, 12, 3).at(14, 30, 0, 0);
    /// assert_eq!(DiffForHumans::new().just_now()
    ///     .apply(date, Relative::Now(now)).unwrap(), "just now");
    /// ```
    pub fn just_now(self) -> Self {
        self.flag(JUST_NOW)
    }

    /// Add Carbon's `ONE_DAY_WORDS`, giving `yesterday` or `tomorrow` for one long-form day.
    /// This applies with clock-relative syntax and exactly one requested part.
    ///
    /// ```
    /// # use laravel_rust_format_core::carbon::{DiffForHumans, Relative};
    /// # let now = "2026-12-03T14:30:00+00:00[UTC]".parse().unwrap();
    /// let date = jiff::civil::date(2026, 12, 2).at(14, 30, 0, 0);
    /// assert_eq!(DiffForHumans::new().one_day_words()
    ///     .apply(date, Relative::Now(now)).unwrap(), "yesterday");
    /// ```
    pub fn one_day_words(self) -> Self {
        self.flag(ONE_DAY_WORDS)
    }

    /// Add Carbon's `TWO_DAY_WORDS`, giving `before yesterday` or `after tomorrow` for two
    /// long-form days with clock-relative syntax and exactly one requested part.
    ///
    /// ```
    /// # use laravel_rust_format_core::carbon::{DiffForHumans, Relative};
    /// # let now = "2026-12-03T14:30:00+00:00[UTC]".parse().unwrap();
    /// let date = jiff::civil::date(2026, 12, 1).at(14, 30, 0, 0);
    /// assert_eq!(DiffForHumans::new().two_day_words()
    ///     .apply(date, Relative::Now(now)).unwrap(), "before yesterday");
    /// ```
    pub fn two_day_words(self) -> Self {
        self.flag(TWO_DAY_WORDS)
    }

    /// Add Carbon's `SEQUENTIAL_PARTS_ONLY`, giving `1 day ago` for 1 day, 0 hours and 5 minutes.
    ///
    /// ```
    /// # use laravel_rust_format_core::carbon::{DiffForHumans, Relative};
    /// # let now = "2026-12-03T14:30:00+00:00[UTC]".parse().unwrap();
    /// let date = jiff::civil::date(2026, 12, 2).at(14, 25, 0, 0);
    /// assert_eq!(DiffForHumans::new().parts(3).sequential_parts_only()
    ///     .apply(date, Relative::Now(now)).unwrap(), "1 day ago");
    /// ```
    pub fn sequential_parts_only(self) -> Self {
        self.flag(SEQUENTIAL_PARTS_ONLY)
    }

    /// Add Carbon's `ROUND`. With one part, 90 minutes gives `2 hours ago`.
    ///
    /// ```
    /// # use laravel_rust_format_core::carbon::{DiffForHumans, Relative};
    /// # let now = "2026-12-03T14:30:00+00:00[UTC]".parse().unwrap();
    /// let date = jiff::civil::date(2026, 12, 3).at(13, 0, 0, 0);
    /// assert_eq!(DiffForHumans::new().round()
    ///     .apply(date, Relative::Now(now)).unwrap(), "2 hours ago");
    /// ```
    pub fn round(self) -> Self {
        self.flag(ROUND)
    }

    /// Add Carbon's `CEIL`. With one part, 61 minutes gives `2 hours ago`.
    ///
    /// ```
    /// # use laravel_rust_format_core::carbon::{DiffForHumans, Relative};
    /// # let now = "2026-12-03T14:30:00+00:00[UTC]".parse().unwrap();
    /// let date = jiff::civil::date(2026, 12, 3).at(13, 29, 0, 0);
    /// assert_eq!(DiffForHumans::new().ceil()
    ///     .apply(date, Relative::Now(now)).unwrap(), "2 hours ago");
    /// ```
    pub fn ceil(self) -> Self {
        self.flag(CEIL)
    }

    /// Add Carbon's `FLOOR`. With one part, 119 minutes gives `1 hour ago`.
    /// Carbon anchors the interval on a UTC calendar before rounding, which can normalize units.
    ///
    /// ```
    /// # use laravel_rust_format_core::carbon::{DiffForHumans, Relative};
    /// # let now = "2026-12-03T14:30:00+00:00[UTC]".parse().unwrap();
    /// let date = jiff::civil::date(2026, 12, 3).at(12, 31, 0, 0);
    /// assert_eq!(DiffForHumans::new().floor()
    ///     .apply(date, Relative::Now(now)).unwrap(), "1 hour ago");
    /// ```
    pub fn floor(self) -> Self {
        self.flag(FLOOR)
    }

    fn flag(mut self, flag: u32) -> Self {
        self.options |= flag;
        self
    }

    /// Call Carbon's `diffForHumans` with these options and the supplied comparison reference.
    ///
    /// ```
    /// use laravel_rust_format_core::carbon::{DiffForHumans, Relative};
    /// let now = "2026-12-03T14:30:00+00:00[UTC]".parse().unwrap();
    /// let earlier = jiff::civil::date(2026, 12, 3).at(13, 0, 0, 0);
    /// assert_eq!(DiffForHumans::new().round().absolute()
    ///     .apply(earlier, Relative::Now(now)).unwrap(), "2 hours");
    /// ```
    pub fn apply(&self, date: impl CarbonInput, relative: Relative<'_>) -> Result<String> {
        let Difference {
            parts: selected,
            empty,
            syntax,
            future,
        } = self.difference(date, relative)?;
        let absolute = syntax == DiffSyntax::Absolute;
        let clock_wording = syntax == DiffSyntax::RelativeToNow;
        if empty && clock_wording && self.options & JUST_NOW != 0 {
            return Ok("just now".into());
        }

        let labels: Vec<_> = selected
            .iter()
            .map(|&(unit, count)| unit.render(count, self.short, self.article && !empty))
            .collect();
        let joined = match self.join {
            Join::Glue(glue, last_glue) => {
                let (last, rest) = labels.split_last().expect("at least one label");
                if rest.is_empty() {
                    last.clone()
                } else {
                    rest.join(glue) + last_glue + last
                }
            }
            Join::Custom(join) => join(&labels),
        };

        if self.parts == 1 && clock_wording && !self.short {
            match (selected[0], future) {
                ((Unit::Day, 1), false) if self.options & ONE_DAY_WORDS != 0 => return Ok("yesterday".into()),
                ((Unit::Day, 1), true) if self.options & ONE_DAY_WORDS != 0 => return Ok("tomorrow".into()),
                ((Unit::Day, 2), false) if self.options & TWO_DAY_WORDS != 0 => return Ok("before yesterday".into()),
                ((Unit::Day, 2), true) if self.options & TWO_DAY_WORDS != 0 => return Ok("after tomorrow".into()),
                _ => {}
            }
        }

        let joined = if !absolute && self.parts == 1 {
            let (unit, count) = selected[0];
            unit.render(count, self.short, self.article)
        } else {
            joined
        };
        let suffix = match (syntax, future) {
            (DiffSyntax::Absolute, _) => "",
            (DiffSyntax::RelativeToNow, true) => " from now",
            (DiffSyntax::RelativeToNow, false) => " ago",
            (_, true) => " after",
            (_, false) => " before",
        };
        Ok(joined + suffix)
    }

    pub(super) fn difference(&self, date: impl CarbonInput, relative: Relative<'_>) -> Result<Difference> {
        let date = date.to_zoned_datetime()?;
        let (reference, automatic_syntax) = match &relative {
            Relative::Now(now) => (now, DiffSyntax::RelativeToNow),
            Relative::To(other) => (*other, DiffSyntax::RelativeToOther),
        };
        let syntax = if self.syntax == DiffSyntax::Auto {
            automatic_syntax
        } else {
            self.syntax
        };

        let reference = reference.with_time_zone(date.time_zone().clone());
        let future = micros(date.timestamp()) > micros(reference.timestamp());
        let (earlier, later) = if future {
            (&reference, &date)
        } else {
            (&date, &reference)
        };
        let (mut interval, total_days) = calendar_interval(earlier, later, future);
        if self.skip.is_empty() {
            // Carbon's serialized copy makes a negative component positive again.
            interval.clock = interval.clock.map(i64::abs);
            interval.days = interval.days.abs();
        }
        if !self.skip.is_empty()
            && total_days >= 28
            && (interval.years == 0 || self.skips(Unit::Year, true))
            && (interval.months == 0 || self.skips(Unit::Month, true))
        {
            interval.years = 0;
            interval.months = 0;
            interval.days = total_days;
        }
        let interval = match self.options & (ROUND | CEIL | FLOOR) {
            0 => interval,
            flags => {
                let mode = if flags & ROUND != 0 {
                    Rounding::Nearest
                } else if flags & CEIL != 0 {
                    Rounding::Up
                } else {
                    Rounding::Down
                };
                interval.round_parts(self.parts, mode)
            }
        };

        let mut values = interval.display_values();
        for (index, &factor) in CASCADE.iter().enumerate() {
            if values[index] != 0 && self.skips(UNITS[index], false) {
                values[index + 1] += values[index] * factor;
                values[index] = 0;
            }
        }
        let mut selected = Vec::new();
        let mut fallback = Unit::Second;
        for (unit, count) in UNITS.into_iter().zip(values) {
            if count > 0 {
                selected.push((unit, count));
            } else if self.options & SEQUENTIAL_PARTS_ONLY != 0 && !selected.is_empty() {
                break;
            }
            if selected.len() >= self.parts {
                break;
            }
            if self.minimum == Some(unit) {
                fallback = unit;
                break;
            }
        }
        let empty = selected.is_empty();
        if empty {
            let count = i64::from(self.options & NO_ZERO_DIFF != 0);
            selected.push((fallback, count));
        }

        Ok(Difference {
            parts: selected,
            empty,
            syntax,
            future,
        })
    }

    fn skips(&self, unit: Unit, case_sensitive: bool) -> bool {
        self.skip.iter().any(|name| unit.matches(name, case_sensitive))
    }
}

pub(super) struct Difference {
    pub(super) parts: Vec<(Unit, i64)>,
    pub(super) syntax: DiffSyntax,
    pub(super) future: bool,
    empty: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Unit {
    Year,
    Month,
    Week,
    Day,
    Hour,
    Minute,
    Second,
    Millisecond,
    Microsecond,
}

use Unit::{Day, Hour, Microsecond, Millisecond, Minute, Month, Second, Week, Year};
const UNITS: [Unit; 9] = [Year, Month, Week, Day, Hour, Minute, Second, Millisecond, Microsecond];
const CASCADE: [i64; 8] = [12, 4, 7, 24, 60, 60, 1000, 1000];
const ROUNDING_UNITS: [Unit; 8] = [Year, Month, Week, Day, Hour, Minute, Second, Microsecond];

impl Unit {
    fn name(self) -> &'static str {
        match self {
            Year => "year",
            Month => "month",
            Week => "week",
            Day => "day",
            Hour => "hour",
            Minute => "minute",
            Second => "second",
            Millisecond => "millisecond",
            Microsecond => "microsecond",
        }
    }

    fn short(self) -> &'static str {
        match self {
            Year => "y",
            Month => "m",
            Week => "w",
            Day => "d",
            Hour => "h",
            Minute => "min",
            Second => "s",
            Millisecond => "ms",
            Microsecond => "µs",
        }
    }

    fn matches(self, name: &str, case_sensitive: bool) -> bool {
        let equal = |a: &str, b: &str| {
            if case_sensitive {
                a == b
            } else {
                a.eq_ignore_ascii_case(b)
            }
        };
        equal(name, self.name())
            || equal(name, self.short())
            || name
                .split_at_checked(self.name().len())
                .is_some_and(|(singular, suffix)| equal(singular, self.name()) && equal(suffix, "s"))
    }

    fn render(self, count: i64, short: bool, article: bool) -> String {
        if short {
            let suffix = match self {
                Year if count == 1 => "yr",
                Year => "yrs",
                Month if count == 1 => "mo",
                Month => "mos",
                Minute => "m",
                _ => self.short(),
            };
            return format!("{count}{suffix}");
        }
        if article {
            if self == Second && count <= 1 {
                return "a few seconds".into();
            }
            if count == 1 {
                return format!("{} {}", if self == Hour { "an" } else { "a" }, self.name());
            }
        }
        let plural = if count == 1 { "" } else { "s" };
        format!("{count} {}{plural}", self.name())
    }
}

#[derive(Clone, Copy)]
struct Interval {
    years: i64,
    months: i64,
    days: i64,
    clock: [i64; 4],
}

impl Interval {
    fn display_values(self) -> [i64; 9] {
        let [hours, minutes, seconds, micros] = self.clock;
        [
            self.years,
            self.months,
            self.days / 7,
            self.days % 7,
            hours,
            minutes,
            seconds,
            micros / 1000,
            micros % 1000,
        ]
    }

    fn round_parts(self, parts: usize, mode: Rounding) -> Self {
        let mut interval = self;
        let mut previous_width = usize::MAX;
        loop {
            let [y, m, w, d, h, min, s, ms, us] = interval.display_values();
            let values = [y, m, w, d, h, min, s, ms * 1000 + us];
            if values.iter().filter(|&&value| value != 0).count() <= parts {
                break;
            }
            let first = values.iter().position(|&value| value != 0).unwrap();
            let last = values.iter().rposition(|&value| value != 0).unwrap();
            let width = last + 1 - first;
            let Some(index) = width.min(previous_width - 1).checked_sub(2) else {
                break;
            };
            interval = self.round_at(ROUNDING_UNITS[first + index], mode);
            previous_width = width;
        }
        interval
    }

    fn round_at(self, unit: Unit, mode: Rounding) -> Self {
        // Carbon applies the raw interval on 2000-01-01 UTC before rounding. Gregorian
        // years repeat every 400 years, so the synthetic date stays inside Jiff's range
        // even when a skip option replaces the calendar interval with several millennia of days.
        const DAYS_PER_GREGORIAN_CYCLE: i64 = 146_097;
        let omitted_cycles = self.years / 400 + self.days / DAYS_PER_GREGORIAN_CYCLE;
        let year = 2000 + (self.years % 400) as i16;
        let month = (self.months + 1) as i8;
        let base = jiff::civil::date(year, month, 1).at(0, 0, 0, 0);
        let [hours, minutes, seconds, micros] = self.clock;
        let interval_time = (hours * 3600 + minutes * 60 + seconds) * MICROS_PER_SECOND + micros;
        let days = self.days % DAYS_PER_GREGORIAN_CYCLE;
        let date = base
            .checked_add(SignedDuration::from_micros(days * MICROS_PER_DAY + interval_time))
            .expect("the synthetic date is inside the supported range");
        let origin = jiff::civil::date(2000, 1, 1).at(0, 0, 0, 0);
        let date = if omitted_cycles == 0 && date < origin {
            // Carbon flips the synthetic interval before rounding when adding
            // its mixed-sign fields lands before the rounding origin.
            origin
                .checked_add(origin.duration_since(date))
                .expect("reflected interval")
        } else {
            date
        };
        let time = time_micros(date.time());
        let day = i64::from(date.day() - 1);
        let month_days = i64::from(date.days_in_month());

        let (rounded_date, rounded_time) = match unit {
            Year => {
                let width = month_days * MICROS_PER_DAY;
                let remainder = i64::from(date.month() - 1) * width + day * MICROS_PER_DAY + time;
                (
                    jiff::civil::date(date.year() + mode.increment(remainder, width * 12) as i16, 1, 1),
                    0,
                )
            }
            Month => {
                let start = date.date().first_of_month();
                let increment = mode.increment(day * MICROS_PER_DAY + time, month_days * MICROS_PER_DAY);
                (
                    if increment == 0 {
                        start
                    } else {
                        shift_days(start, month_days)
                    },
                    0,
                )
            }
            Week | Day => {
                let days = if unit == Week { 7 } else { 1 };
                let width = days * MICROS_PER_DAY;
                let day_offset = (day / days + mode.increment(day % days * MICROS_PER_DAY + time, width)) * days;
                (shift_days(date.date().first_of_month(), day_offset), 0)
            }
            Hour | Minute | Second | Millisecond | Microsecond => {
                let width = match unit {
                    Hour => 3600 * MICROS_PER_SECOND,
                    Minute => 60 * MICROS_PER_SECOND,
                    Second => MICROS_PER_SECOND,
                    Millisecond => 1000,
                    _ => 1,
                };
                let rounded = (time / width + mode.increment(time % width, width)) * width;
                (
                    shift_days(date.date(), rounded / MICROS_PER_DAY),
                    rounded % MICROS_PER_DAY,
                )
            }
        };
        Self {
            years: omitted_cycles * 400 + i64::from(rounded_date.year() - 2000),
            months: i64::from(rounded_date.month() - 1),
            days: i64::from(rounded_date.day() - 1),
            clock: clock_values(rounded_time),
        }
    }
}

#[derive(Clone, Copy)]
enum Rounding {
    Nearest,
    Up,
    Down,
}

impl Rounding {
    fn increment(self, remainder: i64, width: i64) -> i64 {
        i64::from(match self {
            Self::Nearest => remainder * 2 >= width,
            Self::Up => remainder > 0,
            Self::Down => false,
        })
    }
}

fn micros(timestamp: Timestamp) -> i64 {
    timestamp.as_nanosecond().div_euclid(1000) as i64
}

fn unix_seconds(timestamp: Timestamp) -> i64 {
    micros(timestamp).div_euclid(MICROS_PER_SECOND)
}

fn time_micros(time: Time) -> i64 {
    let seconds = i64::from(time.hour()) * 3600 + i64::from(time.minute()) * 60 + i64::from(time.second());
    seconds * MICROS_PER_SECOND + i64::from(time.subsec_nanosecond() / 1000)
}

fn shift_days(date: Date, days: i64) -> Date {
    date.checked_add(SignedDuration::from_secs(days * 86400))
        .expect("day shift within the input dates or the synthetic rounding calendar")
}

/// PHP's calendar fields retain the direction of the month borrow, even though the residual
/// time is measured from the earlier side. Subtracting back from March 1 to January 31 borrows
/// from January. Subtracting forward borrows February first.
fn calendar_interval(earlier: &ZonedDateTime, later: &ZonedDateTime, inverted: bool) -> (Interval, i64) {
    let a = earlier.date();
    let b = later.date();
    let elapsed = micros(later.timestamp()) - micros(earlier.timestamp());
    let offset_delta = later.offset().seconds() - earlier.offset().seconds();
    if b < a {
        // A backward offset transition can move the clock into the previous day.
        // PHP counts the reversed civil day and adds the repeated time to the elapsed time.
        let days = a.duration_since(b).as_secs() / 86400;
        let clock = clock_values(elapsed - i64::from(offset_delta) * MICROS_PER_SECOND);
        return (
            Interval {
                years: 0,
                months: 0,
                days,
                clock,
            },
            days,
        );
    }

    let mut months = i64::from(b.year() - a.year()) * 12 + i64::from(b.month() - a.month());
    let mut days = i64::from(b.day() - a.day());
    let mut total_days = b.duration_since(a).as_secs() / 86400;
    let clock_delta = time_micros(later.time()) - time_micros(earlier.time());

    let earlier_dst = earlier.time_zone().to_offset_info(earlier.timestamp()).dst().is_dst();
    let later_dst = later.time_zone().to_offset_info(later.timestamp()).dst().is_dst();
    let mut first_fold_borrow = false;
    let mut clock = if a == b {
        if offset_delta < 0 && clock_delta < 0 {
            // PHP's same-day rollback correction works on the whole Unix-second
            // difference and carries the wall-clock fraction separately.
            let fraction = i64::from(earlier.time().subsec_nanosecond() / 1000)
                - i64::from(later.time().subsec_nanosecond() / 1000);
            let unix_seconds =
                unix_seconds(later.timestamp()) - unix_seconds(earlier.timestamp()) - i64::from(fraction < 0);
            let [hours, minutes, seconds, _] = clock_values(unix_seconds * MICROS_PER_SECOND);
            let correction = match (earlier_dst, later_dst) {
                (true, false) => i64::from(earlier.hour() - later.hour()),
                (false, true) => -1,
                _ => 0,
            };
            [
                hours + correction,
                minutes,
                seconds,
                fraction.rem_euclid(MICROS_PER_SECOND),
            ]
        } else if offset_delta < 0 && (earlier_dst == later_dst || later_dst && clock_delta == 0) {
            clock_values(clock_delta)
        } else if clock_delta < 0 {
            clock_values(elapsed)
        } else if offset_delta > 0 && !later_dst {
            clock_values(clock_delta)
        } else {
            clock_with_offset(clock_delta, offset_delta)
        }
    } else {
        let borrowed = clock_delta < 0;
        if borrowed {
            days -= 1;
            total_days -= 1;
        }
        let remainder = clock_delta.rem_euclid(MICROS_PER_DAY);
        let zone = later.time_zone();
        let in_first_fold = matches!(
            zone.to_ambiguous_zoned_datetime(later.datetime()).offset(),
            AmbiguousOffset::Fold { before, .. } if before == later.offset()
        );
        if in_first_fold
            && later.offset().seconds() < 0
            && offset_delta == 0
            && unix_seconds(later.timestamp()) - unix_seconds(earlier.timestamp()) >= 86400
        {
            // PHP can use 24 hours for the remainder when the endpoint is in the first
            // occurrence of a repeated hour, even on a multi-day difference.
            first_fold_borrow = true;
            let [_, minutes, seconds, micros] = clock_values(remainder);
            [24, minutes, seconds, micros]
        } else if borrowed && total_days == 0 && offset_delta < 0 && earlier_dst != later_dst {
            clock_with_offset(remainder, offset_delta)
        } else if offset_delta > 0 && later_dst && !earlier_dst {
            let anchor_date = if borrowed { shift_days(b, -1) } else { b };
            let anchor = DateTime::from_parts(anchor_date, earlier.time());
            let anchor_offset = match zone.to_ambiguous_zoned_datetime(anchor).offset() {
                AmbiguousOffset::Unambiguous { offset } => offset,
                AmbiguousOffset::Gap { before, after } => {
                    let is_next_day = anchor_date.duration_since(a).as_secs() == 86400;
                    // At the first whole second of the gap PHP subtracts the
                    // offset change, even for an anchor with fractional seconds.
                    if is_next_day
                        && let Ok(projected) = before.to_timestamp(anchor)
                        && projected
                            .checked_sub(SignedDuration::from_secs(1))
                            .is_ok_and(|previous| zone.to_offset(previous) == after)
                    {
                        after
                    } else {
                        before
                    }
                }
                AmbiguousOffset::Fold { before, .. } => before,
            };
            clock_with_offset(remainder, (later.offset().seconds() - anchor_offset.seconds()).max(0))
        } else {
            clock_values(remainder)
        }
    };
    // Assignment to CarbonInterval::f goes through PHP's floating-point seconds and
    // truncates on conversion back to microseconds (e.g. 1001 becomes 1000).
    clock[3] = (clock[3] as f64 / 1_000_000.0 * 1_000_000.0) as i64;

    let mut borrow_month = if inverted {
        a.first_of_month()
    } else {
        b.first_of_month()
    };
    while days < 0 && months > 0 {
        if !inverted {
            borrow_month = shift_days(borrow_month, -1).first_of_month();
        }
        days += i64::from(borrow_month.days_in_month());
        months -= 1;
        if inverted {
            borrow_month = shift_days(borrow_month, i64::from(borrow_month.days_in_month()));
        }
    }
    (
        Interval {
            years: months / 12,
            months: months % 12,
            days: days - i64::from(first_fold_borrow),
            clock,
        },
        total_days,
    )
}

fn clock_values(micros: i64) -> [i64; 4] {
    let seconds = micros / MICROS_PER_SECOND;
    [
        seconds / 3600,
        seconds / 60 % 60,
        seconds % 60,
        micros % MICROS_PER_SECOND,
    ]
}

fn clock_with_offset(micros: i64, offset: i32) -> [i64; 4] {
    let [hours, minutes, seconds, subsecond] = clock_values(micros);
    // PHP corrects offsets one component at a time. In Lord Howe it can report 60 minutes
    // or a negative minute field rather than carrying or borrowing an hour.
    let offset = i64::from(offset);
    [
        hours - offset / 3600,
        minutes - offset / 60 % 60,
        seconds - offset % 60,
        subsecond,
    ]
}
