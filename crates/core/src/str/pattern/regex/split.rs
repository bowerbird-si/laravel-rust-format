//! Split a subject using a prepared PHP PCRE pattern.
//!
//! | PHP | Rust |
//! | --- | --- |
//! | `preg_split($pattern, $subject)` | [`Pattern::split`] |
//! | `preg_split($pattern, $subject, $limit, $flags)` | [`Pattern::split_with`], [`Pattern::split_bytes`] |

use super::{Pattern, check_limit};
use crate::{
    Error, Result,
    php::{PREG_SPLIT_DELIM_CAPTURE, PREG_SPLIT_NO_EMPTY, PREG_SPLIT_OFFSET_CAPTURE},
};

/// Options for PHP's `preg_split($pattern, $subject, $limit, $flags)`.
///
/// ```
/// use laravel_rust_format_core::{php::preg_split_with, str::{SplitOptions, SplitPart}};
/// let options = SplitOptions::default().no_empty(true).limit(2);
/// assert_eq!(preg_split_with("/,/", ",a,b,c", options).unwrap(),
///     [SplitPart::Text(&b"a"[..]), SplitPart::Text(&b"b,c"[..])]);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct SplitOptions {
    limit: i64,
    flags: i64,
}

impl Default for SplitOptions {
    fn default() -> Self {
        Self::new(-1, 0)
    }
}

impl SplitOptions {
    /// Sets PHP's raw limit and flag arguments. Zero and -1 allow unlimited
    /// splitting. Other negative limits and 1 return the uncut subject.
    /// Unknown flag bits are ignored.
    ///
    /// ```
    /// use laravel_rust_format_core::str::{Pattern, SplitOptions, SplitPart};
    /// assert_eq!(Pattern::new("/,/").unwrap().split_with("a,b", SplitOptions::new(1, 0)).unwrap(),
    ///     [SplitPart::Text("a,b")]);
    /// ```
    pub const fn new(limit: i64, flags: i64) -> Self {
        Self { limit, flags }
    }

    /// Overrides the PHP split limit. Captures do not count toward this limit.
    ///
    /// ```
    /// use laravel_rust_format_core::str::{Pattern, SplitOptions, SplitPart};
    /// let options = SplitOptions::default().limit(2).delimiter_capture(true);
    /// assert_eq!(Pattern::new("/(,)/").unwrap().split_with("a,b,c", options).unwrap(),
    ///     [SplitPart::Text("a"), SplitPart::Text(","), SplitPart::Text("b,c")]);
    /// ```
    pub const fn limit(mut self, limit: i64) -> Self {
        self.limit = limit;
        self
    }

    /// Sets PHP's `PREG_SPLIT_NO_EMPTY` flag. Skipped fields do not use up the limit.
    ///
    /// ```
    /// use laravel_rust_format_core::str::{Pattern, SplitOptions, SplitPart};
    /// let options = SplitOptions::default().no_empty(true);
    /// assert_eq!(Pattern::new("/,/").unwrap().split_with(",a,", options).unwrap(),
    ///     [SplitPart::Text("a")]);
    /// ```
    pub const fn no_empty(self, enabled: bool) -> Self {
        self.flag(PREG_SPLIT_NO_EMPTY, enabled)
    }

    /// Sets PHP's `PREG_SPLIT_DELIM_CAPTURE` flag, which includes delimiter capture groups.
    ///
    /// ```
    /// use laravel_rust_format_core::str::{Pattern, SplitOptions, SplitPart};
    /// let options = SplitOptions::default().delimiter_capture(true);
    /// assert_eq!(Pattern::new("/(,)/").unwrap().split_with("a,b", options).unwrap(),
    ///     [SplitPart::Text("a"), SplitPart::Text(","), SplitPart::Text("b")]);
    /// ```
    pub const fn delimiter_capture(self, enabled: bool) -> Self {
        self.flag(PREG_SPLIT_DELIM_CAPTURE, enabled)
    }

    /// Sets PHP's `PREG_SPLIT_OFFSET_CAPTURE` flag, which adds each part's byte offset.
    ///
    /// ```
    /// use laravel_rust_format_core::str::{Pattern, SplitOptions, SplitPart};
    /// let options = SplitOptions::default().offset_capture(true);
    /// assert_eq!(Pattern::new("/,/").unwrap().split_with("é,b", options).unwrap(),
    ///     [SplitPart::Offset("é", 0), SplitPart::Offset("b", 3)]);
    /// ```
    pub const fn offset_capture(self, enabled: bool) -> Self {
        self.flag(PREG_SPLIT_OFFSET_CAPTURE, enabled)
    }

    const fn flag(mut self, flag: i64, enabled: bool) -> Self {
        self.flags = if enabled { self.flags | flag } else { self.flags & !flag };
        self
    }
}

/// A PHP `preg_split` result entry. The payload is text for `Pattern::split`
/// and bytes for `php::preg_split`.
///
/// ```
/// use laravel_rust_format_core::str::{Pattern, SplitOptions, SplitPart};
/// let options = SplitOptions::default().delimiter_capture(true).offset_capture(true);
/// assert_eq!(Pattern::new("/(-)|(,)/").unwrap().split_with("a,b", options).unwrap(),
///     [SplitPart::Offset("a", 0), SplitPart::Offset("", -1),
///      SplitPart::Offset(",", 1), SplitPart::Offset("b", 2)]);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SplitPart<T> {
    /// A plain field or delimiter capture, with offsets disabled.
    Text(T),
    /// A field or delimiter capture and its byte offset. An unmatched interior capture has offset -1.
    Offset(T, i64),
}

impl Pattern {
    /// Runs PHP's `preg_split` with default options using this compiled pattern.
    /// The text form rejects a field that cuts through a UTF-8 character.
    ///
    /// ```
    /// use laravel_rust_format_core::str::{Pattern, SplitPart};
    /// assert_eq!(Pattern::new("//u").unwrap().split("é").unwrap(),
    ///     [SplitPart::Text(""), SplitPart::Text("é"), SplitPart::Text("")]);
    /// ```
    pub fn split<'s>(&self, subject: &'s str) -> Result<Vec<SplitPart<&'s str>>> {
        self.split_with(subject, SplitOptions::default())
    }

    /// Runs PHP's `preg_split` with explicit options using this compiled pattern.
    ///
    /// ```
    /// use laravel_rust_format_core::str::{Pattern, SplitOptions, SplitPart};
    /// assert_eq!(Pattern::new("/,/").unwrap().split_with("a,b", SplitOptions::new(2, 4)).unwrap(),
    ///     [SplitPart::Offset("a", 0), SplitPart::Offset("b", 2)]);
    /// ```
    pub fn split_with<'s>(&self, subject: &'s str, options: SplitOptions) -> Result<Vec<SplitPart<&'s str>>> {
        self.collect_split(subject.as_bytes(), options, |part| {
            std::str::from_utf8(part).map_err(|_| Error::unsupported("PCRE split field is not valid UTF-8"))
        })
    }

    /// Runs PHP's `preg_split` with raw bytes using this compiled pattern.
    ///
    /// ```
    /// use laravel_rust_format_core::str::{Pattern, SplitOptions, SplitPart};
    /// assert_eq!(Pattern::new("/,/").unwrap().split_bytes(b"a,\xff", SplitOptions::default()).unwrap(),
    ///     [SplitPart::Text(&b"a"[..]), SplitPart::Text(&b"\xff"[..])]);
    /// ```
    pub fn split_bytes<'s>(&self, subject: &'s [u8], options: SplitOptions) -> Result<Vec<SplitPart<&'s [u8]>>> {
        self.collect_split(subject, options, Ok)
    }

    fn collect_split<'s, T>(
        &self,
        subject: &'s [u8],
        options: SplitOptions,
        convert: impl Fn(&'s [u8]) -> Result<T>,
    ) -> Result<Vec<SplitPart<T>>> {
        self.check_subject(subject.len())?;
        let mut output = Vec::new();
        let mut bytes = 0;
        let mut emit = |part: &'s [u8], offset| {
            if part.is_empty() && options.flags & PREG_SPLIT_NO_EMPTY != 0 {
                return Ok(false);
            }
            check_limit(
                output.len() + 1,
                self.limits.output.max_collection_items,
                "PCRE split item count",
            )?;
            self.limits.output.check_growth(bytes, part.len())?;
            bytes += part.len();
            let part = convert(part)?;
            output.push(if options.flags & PREG_SPLIT_OFFSET_CAPTURE == 0 {
                SplitPart::Text(part)
            } else {
                SplitPart::Offset(part, offset)
            });
            Ok(true)
        };
        let mut copied = 0;
        let mut remaining = match options.limit {
            -1 | 0 => None,
            limit => Some(limit.saturating_sub(1)),
        };
        if remaining.is_none_or(|left| left > 0) {
            let mut matches = self.limits.max_matches;
            self.walk(subject, &mut matches, |captures| {
                let (start, end) = captures
                    .locations
                    .get(0)
                    .ok_or_else(|| Error::unsupported("PCRE split match has no range"))?;
                let prefix = subject
                    .get(copied..start)
                    .ok_or_else(|| Error::unsupported("PCRE returned an overlapping split range"))?;
                if emit(prefix, copied as i64)?
                    && let Some(left) = &mut remaining
                {
                    *left -= 1;
                }
                if options.flags & PREG_SPLIT_DELIM_CAPTURE != 0
                    && let Some(last) = (1..captures.locations.len())
                        .rev()
                        .find(|&index| captures.locations.get(index).is_some())
                {
                    for index in 1..=last {
                        if let Some((start, end)) = captures.locations.get(index) {
                            let capture = subject
                                .get(start..end)
                                .ok_or_else(|| Error::unsupported("PCRE returned an invalid split capture range"))?;
                            emit(capture, start as i64)?;
                        } else {
                            emit(b"", -1)?;
                        }
                    }
                }
                copied = end;
                Ok(remaining != Some(0))
            })?;
        }
        let tail = subject
            .get(copied..)
            .ok_or_else(|| Error::unsupported("PCRE returned an invalid split range"))?;
        emit(tail, copied as i64)?;
        Ok(output)
    }
}
