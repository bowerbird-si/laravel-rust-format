use crate::{Error, ErrorKind, Result, php::Limits};
use pcre2::bytes::{CaptureLocations, Regex, RegexBuilder};
use std::{borrow::Cow, sync::OnceLock};
mod split;
mod word;
pub use split::{SplitOptions, SplitPart};

/// One delimited PHP PCRE pattern or an ordered list, as accepted by `Str::isMatch`
/// and `Str::replaceMatches`.
///
/// ```
/// use laravel_rust_format_core::str::{Patterns, is_match};
/// assert!(is_match(Patterns::Many(&["/x/", "/y/"]), "yes").unwrap());
/// ```
#[derive(Debug, Clone, Copy)]
pub enum Patterns<'a> {
    /// A single pattern, including delimiters and optional modifiers.
    One(&'a str),
    /// Patterns visited in slice order.
    Many(&'a [&'a str]),
}

impl<'a> From<&'a str> for Patterns<'a> {
    fn from(pattern: &'a str) -> Self {
        Self::One(pattern)
    }
}

impl<'a> From<&'a [&'a str]> for Patterns<'a> {
    fn from(patterns: &'a [&'a str]) -> Self {
        Self::Many(patterns)
    }
}

impl<'a, const N: usize> From<&'a [&'a str; N]> for Patterns<'a> {
    fn from(patterns: &'a [&'a str; N]) -> Self {
        Self::Many(patterns)
    }
}

impl<'a> Patterns<'a> {
    fn as_slice(&self) -> &[&'a str] {
        match self {
            Self::One(pattern) => std::slice::from_ref(pattern),
            Self::Many(patterns) => patterns,
        }
    }
}

/// PHP's `Str::match($pattern, $subject)`. Returns capture 1 when present (including an
/// empty capture), otherwise the whole match. A miss returns the empty string.
///
/// Invalid patterns and captures that split a UTF-8 character return an error.
///
/// ```
/// use laravel_rust_format_core::str::match_first;
/// assert_eq!(match_first(r"/ID-(\d+)/", "ID-42").unwrap(), "42");
/// assert_eq!(match_first("/orange/", "apple").unwrap(), "");
/// ```
pub fn match_first<'s>(pattern: &str, subject: &'s str) -> Result<&'s str> {
    Pattern::new(pattern)?.match_first(subject)
}

/// PHP's `Str::isMatch($pattern, $value)`. Tests patterns in order, and stops on a
/// match or error. An empty list returns false.
///
/// ```
/// use laravel_rust_format_core::str::is_match;
/// assert!(is_match(&["/^file:/", "/^https:/i"], "HTTPS://example.org").unwrap());
/// assert!(!is_match(&[], "anything").unwrap());
/// ```
pub fn is_match<'a>(patterns: impl Into<Patterns<'a>>, value: &str) -> Result<bool> {
    let patterns = patterns.into();
    for pattern in checked_patterns(&patterns)? {
        if Pattern::new(pattern)?.is_match(value)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// PHP's `Str::matchAll($pattern, $subject)`. Returns the first capture of each match
/// if the pattern has one, and the whole match otherwise. Unset first captures are empty strings.
///
/// ```
/// use laravel_rust_format_core::str::match_all;
/// assert_eq!(match_all(r"/(\d+)|x/", "3 x 12").unwrap(), ["3", "", "12"]);
/// ```
pub fn match_all<'s>(pattern: &str, subject: &'s str) -> Result<Vec<&'s str>> {
    Pattern::new(pattern)?.match_all(subject)
}

/// PHP's `Str::replaceMatches($pattern, $replace, $subject)` with the default unlimited
/// replacement count. Supports PHP's numeric replacement references.
/// A list of patterns applies the same replacement to each in sequence.
///
/// ```
/// use laravel_rust_format_core::str::replace_matches;
/// assert_eq!(replace_matches(r"/(\w+):(\d+)/", r"${2}-\1", "id:42").unwrap(), "42-id");
/// ```
pub fn replace_matches<'a>(patterns: impl Into<Patterns<'a>>, replacement: &str, subject: &str) -> Result<String> {
    replace_matches_with_limit(patterns, replacement, subject, -1)
}

/// PHP's `Str::replaceMatches` with an explicit replacement limit **per pattern**.
/// Negative limits mean unlimited and zero makes no replacements.
///
/// ```
/// use laravel_rust_format_core::str::replace_matches_with_limit;
/// assert_eq!(replace_matches_with_limit("/x/", "y", "xxx", 1).unwrap(), "yxx");
/// ```
pub fn replace_matches_with_limit<'a>(
    patterns: impl Into<Patterns<'a>>,
    replacement: &str,
    subject: &str,
    limit: i64,
) -> Result<String> {
    replace_matches_with_limits(patterns, replacement, subject, limit, RegexLimits::default())
}

/// Laravel's Str::replaceMatches with an explicit replacement count and resource policy.
///
/// ~~~
/// use laravel_rust_format_core::str::{RegexLimits, replace_matches_with_limits};
/// let limits = RegexLimits { max_matches: 1, ..RegexLimits::default() };
/// assert!(replace_matches_with_limits(&["/x/", "/y/"], "y", "x", -1, limits).is_err());
/// ~~~
pub fn replace_matches_with_limits<'a>(
    patterns: impl Into<Patterns<'a>>,
    replacement: &str,
    subject: &str,
    limit: i64,
    limits: RegexLimits,
) -> Result<String> {
    replace_sequence(patterns.into(), subject, limit, limits, |_, captures, output| {
        expand_replacement(replacement, captures, output)
    })
}

/// PHP's `Str::replaceMatches` with parallel pattern and replacement arrays.
/// If there are fewer replacements than patterns, the missing replacements are empty.
///
/// ```
/// use laravel_rust_format_core::str::replace_matches_many;
/// assert_eq!(replace_matches_many(&["/x/", "/y/"], &["z"], "x-y", -1).unwrap(), "z-");
/// ```
pub fn replace_matches_many(patterns: &[&str], replacements: &[&str], subject: &str, limit: i64) -> Result<String> {
    replace_matches_many_with_limits(patterns, replacements, subject, limit, RegexLimits::default())
}

/// Laravel's Str::replaceMatches with replacement arrays and an explicit resource policy.
///
/// ~~~
/// use laravel_rust_format_core::str::{RegexLimits, replace_matches_many_with_limits};
/// assert_eq!(replace_matches_many_with_limits(&["/x/"], &["z"], "x", -1, RegexLimits::default()).unwrap(), "z");
/// ~~~
pub fn replace_matches_many_with_limits(
    patterns: &[&str],
    replacements: &[&str],
    subject: &str,
    limit: i64,
    limits: RegexLimits,
) -> Result<String> {
    replace_sequence(patterns.into(), subject, limit, limits, |index, captures, output| {
        expand_replacement(replacements.get(index).copied().unwrap_or(""), captures, output)
    })
}

/// PHP's `Str::replaceMatches` with a callback. The callback's output is inserted literally.
/// The limit applies separately to each pattern in a list. A negative limit is unlimited.
///
/// ```
/// use laravel_rust_format_core::str::replace_matches_with;
/// let output = replace_matches_with(r"/(?<name>\w+)/", "hello world", -1, |hit| {
///     Ok(hit.name("name")?.unwrap_or("").to_ascii_uppercase())
/// }).unwrap();
/// assert_eq!(output, "HELLO WORLD");
/// ```
pub fn replace_matches_with<'a>(
    patterns: impl Into<Patterns<'a>>,
    subject: &str,
    limit: i64,
    mut replacement: impl FnMut(&MatchCaptures<'_, '_>) -> Result<String>,
) -> Result<String> {
    replace_sequence(
        patterns.into(),
        subject,
        limit,
        RegexLimits::default(),
        |_, captures, output| output.append(replacement(captures)?.as_bytes()),
    )
}

/// A borrowed capture set for PHP's `Str::replaceMatches` callback.
/// Use `get(0)` for the overall match.
///
/// ```
/// use laravel_rust_format_core::str::replace_matches_with;
/// assert_eq!(replace_matches_with("/a(b)/", "ab", -1, |m| {
///     Ok(format!("{}:{}", m.get(0)?.unwrap(), m.get(1)?.unwrap()))
/// }).unwrap(), "ab:b");
/// ```
pub struct MatchCaptures<'s, 'r> {
    subject: &'s [u8],
    locations: &'r CaptureLocations,
    names: &'r [Option<String>],
}

impl<'s> MatchCaptures<'s, '_> {
    /// Gets a numbered capture supplied to `Str::replaceMatches`.
    /// Unset captures before a participating group are empty strings. Unset trailing
    /// captures are omitted, as in PHP's callback array.
    ///
    /// ```
    /// use laravel_rust_format_core::str::replace_matches_with;
    /// assert_eq!(replace_matches_with("/a(b)?/", "a", -1, |m| {
    ///     Ok(m.get(1)?.unwrap_or("missing").to_owned())
    /// }).unwrap(), "missing");
    /// ```
    pub fn get(&self, index: usize) -> Result<Option<&'s str>> {
        match self.locations.get(index) {
            Some((start, end)) => capture_text(self.subject, start, end).map(Some),
            None if index < self.locations.len()
                && (index + 1..self.locations.len()).any(|later| self.locations.get(later).is_some()) =>
            {
                Ok(Some(""))
            }
            None => Ok(None),
        }
    }

    /// Gets a named capture supplied to `Str::replaceMatches`.
    /// If PCRE permits duplicate names, the last participating capture wins.
    ///
    /// ```
    /// use laravel_rust_format_core::str::replace_matches_with;
    /// assert_eq!(replace_matches_with("/a(?<tail>b)/", "ab", -1, |m| {
    ///     Ok(m.name("tail")?.unwrap().to_owned())
    /// }).unwrap(), "b");
    /// ```
    pub fn name(&self, name: &str) -> Result<Option<&'s str>> {
        let mut unset = None;
        for (index, _) in self
            .names
            .iter()
            .enumerate()
            .rev()
            .filter(|(_, candidate)| candidate.as_deref() == Some(name))
        {
            if let Some((start, end)) = self.locations.get(index) {
                return capture_text(self.subject, start, end).map(Some);
            }
            if unset.is_none() {
                unset = self.get(index)?;
            }
        }
        Ok(unset)
    }
}

fn capture_text(subject: &[u8], start: usize, end: usize) -> Result<&str> {
    let capture = subject
        .get(start..end)
        .ok_or_else(|| Error::unsupported("PCRE returned an invalid capture range"))?;
    std::str::from_utf8(capture).map_err(|_| Error::unsupported("PCRE capture is not valid UTF-8"))
}

fn checked_patterns<'a, 'p>(patterns: &'a Patterns<'p>) -> Result<&'a [&'p str]> {
    let patterns = patterns.as_slice();
    check_limit(patterns.len(), 128, "PCRE pattern count")?;
    Ok(patterns)
}

fn replace_sequence(
    patterns: Patterns<'_>,
    subject: &str,
    limit: i64,
    limits: RegexLimits,
    mut replacement: impl FnMut(usize, &MatchCaptures<'_, '_>, &mut Replacement) -> Result<()>,
) -> Result<String> {
    check_limit(subject.len(), limits.max_subject_bytes, "PCRE subject bytes")?;
    let mut current = Cow::Borrowed(subject.as_bytes());
    let mut matches = limits.max_matches;
    for (index, pattern) in checked_patterns(&patterns)?.iter().enumerate() {
        let pattern = Pattern::with_limits(pattern, limits)?;
        if limit != 0 {
            current = Cow::Owned(
                pattern.replace_bytes(&current, limit, &mut matches, |captures, output| {
                    replacement(index, captures, output)
                })?,
            );
        }
    }
    limits.output.check_output(current.len())?;
    replacement_text(current.into_owned())
}

fn replacement_text(value: Vec<u8>) -> Result<String> {
    String::from_utf8(value).map_err(|_| Error::unsupported("PCRE replacement is not valid UTF-8"))
}

struct Replacement {
    output: Vec<u8>,
    limits: Limits,
}

impl Replacement {
    fn append(&mut self, value: &[u8]) -> Result<()> {
        self.limits.check_growth(self.output.len(), value.len())?;
        self.output.extend_from_slice(value);
        Ok(())
    }
}

fn expand_replacement(replacement: &str, captures: &MatchCaptures<'_, '_>, output: &mut Replacement) -> Result<()> {
    let mut rest = replacement;
    while let Some(index) = rest.find(['$', '\\']) {
        let (literal, tokens) = rest.split_at(index);
        output.append(literal.as_bytes())?;
        let marker = tokens.as_bytes()[0] as char;
        rest = &tokens[1..];
        if marker == '\\' && rest.starts_with(['\\', '$']) {
            output.append(&rest.as_bytes()[..1])?;
            rest = &rest[1..];
        } else if let Some((index, tail)) = numeric_reference(rest, marker) {
            if let Some((start, end)) = captures.locations.get(index) {
                let capture = captures
                    .subject
                    .get(start..end)
                    .ok_or_else(|| Error::unsupported("PCRE returned an invalid capture range"))?;
                output.append(capture)?;
            }
            rest = tail;
        } else {
            output.append(&[marker as u8])?;
        }
    }
    output.append(rest.as_bytes())
}

fn numeric_reference(text: &str, marker: char) -> Option<(usize, &str)> {
    let (digits, braced) = match text.strip_prefix('{') {
        Some(text) if marker == '$' => (text, true),
        _ => (text, false),
    };
    let length = digits.bytes().take(2).take_while(u8::is_ascii_digit).count();
    if length == 0 {
        return None;
    }
    let tail = &digits[length..];
    let tail = if braced { tail.strip_prefix('}')? } else { tail };
    Some((digits[..length].parse().ok()?, tail))
}

pub(crate) fn pcre_error(error: pcre2::Error) -> Error {
    // PCRE2_ERROR_JIT_STACKLIMIT, MATCHLIMIT, DEPTHLIMIT and HEAPLIMIT.
    if matches!(error.code(), -46 | -47 | -53 | -63) {
        Error::new(ErrorKind::LimitExceeded, error.to_string())
    } else {
        Error::invalid_argument(error.to_string())
    }
}

pub(crate) fn check_limit(actual: usize, max: usize, name: &str) -> Result<()> {
    if actual > max {
        return Err(Error::new(ErrorKind::LimitExceeded, format!("{name} limit exceeded")));
    }
    Ok(())
}

fn check_matches(max: usize, actual: usize) -> Result<()> {
    check_limit(actual, max, "PCRE match count")
}

/// Resource policy for a prepared PHP PCRE pattern.
///
/// ~~~
/// use laravel_rust_format_core::str::{Pattern, RegexLimits};
/// let limits = RegexLimits { max_matches: 1, ..RegexLimits::default() };
/// assert!(Pattern::with_limits("/x/", limits).unwrap().match_all("xx").is_err());
/// ~~~
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RegexLimits {
    /// Maximum source pattern length, including delimiters and flags.
    pub max_pattern_bytes: usize,
    /// Maximum subject length, including intermediate replacement subjects.
    pub max_subject_bytes: usize,
    /// Maximum count of matching operations inside one PCRE2 engine call.
    pub match_limit: u32,
    /// Maximum PCRE2 backtracking depth.
    pub depth_limit: u32,
    /// Maximum PCRE2 match heap in KiB.
    pub heap_kib: u32,
    /// Maximum number of matches accepted by one helper call.
    pub max_matches: usize,
    /// Maximum output bytes and collected captures.
    pub output: Limits,
}

impl Default for RegexLimits {
    fn default() -> Self {
        Self {
            max_pattern_bytes: 16 * 1024,
            max_subject_bytes: 8 * 1024 * 1024,
            match_limit: 1_000_000,
            depth_limit: 1_000,
            heap_kib: 8 * 1024,
            max_matches: 100_000,
            output: Limits::default(),
        }
    }
}

impl RegexLimits {
    pub(crate) fn directives(self) -> String {
        format!(
            "(*LIMIT_MATCH={})(*LIMIT_DEPTH={})(*LIMIT_HEAP={})",
            self.match_limit, self.depth_limit, self.heap_kib
        )
    }
}

/// A compiled, delimited PHP PCRE pattern for Laravel pattern helpers.
/// Cloning or sharing the original input is unnecessary after preparation.
///
/// ~~~
/// use laravel_rust_format_core::str::Pattern;
/// let pattern = Pattern::new(r"/(\d+)/").unwrap();
/// assert_eq!(pattern.match_first("id:42").unwrap(), "42");
/// assert!(!pattern.is_match("no digits").unwrap());
/// ~~~
#[derive(Debug)]
pub struct Pattern {
    regex: Regex,
    source: Box<str>,
    utf: bool,
    limits: RegexLimits,
    retry: OnceLock<Result<Regex>>,
}

impl Pattern {
    /// Compiles a PHP pattern with the default resource policy.
    ///
    /// ~~~
    /// use laravel_rust_format_core::str::Pattern;
    /// assert!(Pattern::new("/oh/i").unwrap().is_match("OH").unwrap());
    /// ~~~
    pub fn new(pattern: &str) -> Result<Self> {
        Self::with_limits(pattern, RegexLimits::default())
    }

    /// Compiles a PHP pattern with a caller-supplied policy.
    ///
    /// ~~~
    /// use laravel_rust_format_core::str::{Pattern, RegexLimits};
    /// let limits = RegexLimits { max_pattern_bytes: 2, ..RegexLimits::default() };
    /// assert!(Pattern::with_limits("/x/", limits).is_err());
    /// ~~~
    pub fn with_limits(pattern: &str, limits: RegexLimits) -> Result<Self> {
        check_limit(pattern.len(), limits.max_pattern_bytes, "PCRE pattern bytes")?;
        let parsed = ParsedPattern::parse(pattern)?;
        Ok(Self {
            regex: parsed.compile(false, limits)?,
            source: pattern.into(),
            utf: parsed.utf,
            limits,
            retry: OnceLock::new(),
        })
    }

    fn check_subject(&self, len: usize) -> Result<()> {
        check_limit(len, self.limits.max_subject_bytes, "PCRE subject bytes")
    }

    /// Tests this prepared pattern as Laravel's Str::isMatch.
    ///
    /// ~~~
    /// use laravel_rust_format_core::str::Pattern;
    /// assert!(Pattern::new("/ok/").unwrap().is_match("ok").unwrap());
    /// ~~~
    pub fn is_match(&self, subject: &str) -> Result<bool> {
        self.check_subject(subject.len())?;
        let hit = self.regex.is_match(subject.as_bytes()).map_err(pcre_error)?;
        check_matches(self.limits.max_matches, usize::from(hit))?;
        Ok(hit)
    }

    /// Returns Laravel's Str::match result with this prepared pattern.
    ///
    /// ~~~
    /// use laravel_rust_format_core::str::Pattern;
    /// assert_eq!(Pattern::new("/a(b)/").unwrap().match_first("ab").unwrap(), "b");
    /// ~~~
    pub fn match_first<'s>(&self, subject: &'s str) -> Result<&'s str> {
        self.check_subject(subject.len())?;
        let mut locations = self.regex.capture_locations();
        let Some(found) = self
            .regex
            .captures_read(&mut locations, subject.as_bytes())
            .map_err(pcre_error)?
        else {
            return Ok("");
        };
        check_matches(self.limits.max_matches, 1)?;
        if let Some((start, end)) = locations.get(1) {
            return self.capture(subject, start, end);
        }
        if (2..locations.len()).any(|index| locations.get(index).is_some()) {
            return Ok("");
        }
        self.capture(subject, found.start(), found.end())
    }

    fn capture<'s>(&self, subject: &'s str, start: usize, end: usize) -> Result<&'s str> {
        self.limits.output.check_output(end.saturating_sub(start))?;
        capture_text(subject.as_bytes(), start, end)
    }

    /// Collects Laravel's Str::matchAll results with this prepared pattern.
    ///
    /// ~~~
    /// use laravel_rust_format_core::str::Pattern;
    /// assert_eq!(Pattern::new("/x/").unwrap().match_all("xx").unwrap(), ["x", "x"]);
    /// ~~~
    pub fn match_all<'s>(&self, subject: &'s str) -> Result<Vec<&'s str>> {
        let mut output = Vec::new();
        let mut bytes = 0;
        let mut remaining = self.limits.max_matches;
        self.walk(subject.as_bytes(), &mut remaining, |captures| {
            let item = captures.get(usize::from(captures.locations.len() > 1))?.unwrap_or("");
            check_limit(
                output.len() + 1,
                self.limits.output.max_collection_items,
                "PCRE capture count",
            )?;
            self.limits.output.check_growth(bytes, item.len())?;
            bytes += item.len();
            output.push(item);
            Ok(true)
        })?;
        Ok(output)
    }

    /// Applies a PHP replacement string with this prepared pattern.
    /// The caller can set a lower replacement count, or use -1 for the policy maximum.
    ///
    /// ~~~
    /// use laravel_rust_format_core::str::Pattern;
    /// assert_eq!(Pattern::new("/x/").unwrap().replace("y", "xx", 1).unwrap(), "yx");
    /// ~~~
    pub fn replace(&self, replacement: &str, subject: &str, limit: i64) -> Result<String> {
        let mut matches = self.limits.max_matches;
        replacement_text(
            self.replace_bytes(subject.as_bytes(), limit, &mut matches, |captures, output| {
                expand_replacement(replacement, captures, output)
            })?,
        )
    }

    fn replace_bytes(
        &self,
        subject: &[u8],
        limit: i64,
        matches: &mut usize,
        mut replacement: impl FnMut(&MatchCaptures<'_, '_>, &mut Replacement) -> Result<()>,
    ) -> Result<Vec<u8>> {
        self.check_subject(subject.len())?;
        if limit == 0 {
            self.limits.output.check_output(subject.len())?;
            return Ok(subject.to_vec());
        }
        let mut output = Replacement {
            output: Vec::new(),
            limits: self.limits.output,
        };
        let mut copied = 0;
        let mut remaining = limit;
        self.walk(subject, matches, |captures| {
            let (start, end) = captures
                .locations
                .get(0)
                .ok_or_else(|| Error::unsupported("PCRE returned no full match range"))?;
            let preceding = subject
                .get(copied..start)
                .ok_or_else(|| Error::unsupported("PCRE returned an overlapping replacement range"))?;
            output.append(preceding)?;
            replacement(captures, &mut output)?;
            copied = end;
            if remaining > 0 {
                remaining -= 1;
            }
            Ok(remaining != 0)
        })?;
        output.append(&subject[copied..])?;
        Ok(output.output)
    }

    fn walk<'s>(
        &self,
        subject: &'s [u8],
        matches: &mut usize,
        mut on_match: impl FnMut(&MatchCaptures<'s, '_>) -> Result<bool>,
    ) -> Result<()> {
        self.check_subject(subject.len())?;
        let mut locations = self.regex.capture_locations();
        let mut retry_locations = None;
        let mut offset = 0;
        let mut retry = false;
        loop {
            let (regex, locations) = if retry {
                let regex = self
                    .retry
                    .get_or_init(|| ParsedPattern::parse(&self.source)?.compile(true, self.limits));
                let regex = regex.as_ref().map_err(Clone::clone)?;
                let locations = retry_locations.get_or_insert_with(|| regex.capture_locations());
                (regex, locations)
            } else {
                (&self.regex, &mut locations)
            };
            let Some(found) = regex.captures_read_at(locations, subject, offset).map_err(pcre_error)? else {
                if retry {
                    offset += 1;
                    if self.utf {
                        while subject
                            .get(offset)
                            .is_some_and(|byte| byte & 0b1100_0000 == 0b1000_0000)
                        {
                            offset += 1;
                        }
                    }
                    retry = false;
                    continue;
                }
                return Ok(());
            };
            check_matches(*matches, 1)?;
            *matches -= 1;
            let captures = MatchCaptures {
                subject,
                locations,
                names: regex.capture_names(),
            };
            if !on_match(&captures)? {
                return Ok(());
            }
            offset = found.end();
            retry = found.start() == offset;
            if retry && offset == subject.len() {
                return Ok(());
            }
        }
    }
}

struct ParsedPattern<'p> {
    builder: RegexBuilder,
    body: &'p str,
    flags: String,
    unicode_classes: bool,
    extended: bool,
    utf: bool,
}

impl<'p> ParsedPattern<'p> {
    fn parse(pattern: &'p str) -> Result<Self> {
        let pattern = pattern.trim_start_matches(|c: char| c.is_ascii_whitespace() || c == '\u{b}');
        let (body, modifiers) = delimit(pattern)?;
        let mut builder = RegexBuilder::new();
        let mut flags = String::new();
        let mut unicode_classes = false;
        let mut extended = false;
        for modifier in modifiers.chars() {
            match modifier {
                'i' => {
                    builder.caseless(true);
                }
                'm' => {
                    builder.multi_line(true);
                }
                's' => {
                    builder.dotall(true);
                }
                'x' => {
                    builder.extended(true);
                    extended = true;
                }
                'u' => {
                    builder.utf(true);
                    unicode_classes = true;
                }
                'J' | 'U' | 'n' | 'r' => {
                    if !flags.contains(modifier) {
                        flags.push(modifier);
                    }
                }
                'X' | 'S' | ' ' | '\n' | '\r' => {}
                'A' | 'D' => {
                    return Err(Error::unsupported(format!(
                        "PHP PCRE modifier {modifier} is unsupported"
                    )));
                }
                _ => {
                    return Err(Error::invalid_argument(format!(
                        "unknown PHP PCRE modifier {modifier:?}"
                    )));
                }
            }
        }
        if unicode_classes && has_byte_escape(body) {
            return Err(Error::invalid_argument(
                r"PCRE byte escape \C is incompatible with the PHP u modifier",
            ));
        }
        let directives = &body[..leading_directives(body)];
        let utf = unicode_classes || directives.contains("(*UTF)") || directives.contains("(*UTF8)");
        Ok(Self {
            builder,
            body,
            flags,
            unicode_classes,
            extended,
            utf,
        })
    }

    fn compile(&self, retry_after_empty: bool, limits: RegexLimits) -> Result<Regex> {
        let (directives, body) = self.body.split_at(leading_directives(self.body));
        let mut limits = limits;
        for directive in directives.split("(*").skip(1) {
            let Some((name, value)) = directive.trim_end_matches(')').split_once('=') else {
                continue;
            };
            let Ok(value) = value.parse::<u32>() else {
                continue;
            };
            let ceiling = match name {
                "LIMIT_MATCH" => &mut limits.match_limit,
                "LIMIT_DEPTH" | "LIMIT_RECURSION" => &mut limits.depth_limit,
                "LIMIT_HEAP" => &mut limits.heap_kib,
                _ => continue,
            };
            *ceiling = (*ceiling).min(value);
        }
        let mut prefix = directives.to_owned();
        prefix.push_str(&limits.directives());
        if self.unicode_classes {
            prefix.push_str("(*UCP)");
        }
        if retry_after_empty {
            prefix.push_str("(*NOTEMPTY_ATSTART)");
        }
        if !self.flags.is_empty() {
            prefix.push_str("(?");
            prefix.push_str(&self.flags);
            prefix.push(')');
        }
        let rewritten = if (self.unicode_classes || directives.contains("(*UCP)")) && !pcre2_ucp_word_has_mn_and_pc() {
            word::rewrite(body, directives, self.extended, self.utf)
        } else {
            Cow::Borrowed(body)
        };
        if !retry_after_empty {
            // Validate the source before lowering tokens so the rewrite cannot make invalid PCRE valid.
            if matches!(rewritten, Cow::Owned(_)) {
                self.build(&format!("{prefix}{body}"))?;
            }
            return self.build(&format!("{prefix}{rewritten}"));
        }

        // PHP retries a zero-length match anchored at the current offset. The safe binding
        // does not expose per-match options, so use PCRE's start-of-match assertion and verb.
        let anchored = format!(r"{prefix}\G(?:{rewritten}");
        self.build(&format!("{anchored})"))
            .or_else(|_| self.build(&format!("{anchored}\n)")))
            .or_else(|_| self.build(&format!(r"{anchored}\E)")))
    }

    fn build(&self, pattern: &str) -> Result<Regex> {
        let pattern = if self.utf {
            Cow::Borrowed(pattern)
        } else {
            unicode_15_byte_properties(&self.builder, pattern)
        };
        self.builder.build(&pattern).map_err(pcre_error)
    }
}

// A Cargo dependency's checkout config does not select the application's linked PCRE2.
fn pcre2_ucp_word_has_mn_and_pc() -> bool {
    static HAS_MN_AND_PC: OnceLock<bool> = OnceLock::new();
    *HAS_MN_AND_PC.get_or_init(|| {
        RegexBuilder::new().utf(true).build(r"(*UCP)\A\w\z").is_ok_and(|word| {
            ["\u{0301}", "\u{203f}"]
                .iter()
                .all(|text| word.is_match(text.as_bytes()).unwrap_or(false))
        })
    })
}

/// Below U+0100, Unicode 15 has no explicit Script_Extensions entries. Unicode 16 adds
/// U+00B7 to 16 scripts, so those properties need the primary Script value in byte mode.
/// <https://www.unicode.org/Public/16.0.0/ucd/ScriptExtensions.txt>
fn unicode_15_byte_properties<'p>(builder: &RegexBuilder, pattern: &'p str) -> Cow<'p, str> {
    const UNKNOWN_UNICODE_PROPERTY: i32 = 147;
    let mut rewritten = Cow::Borrowed(pattern);
    // Work backwards so offsets in the original pattern remain valid as names change length.
    for (start, _) in pattern.rmatch_indices('\\') {
        let tail = &pattern[start + 1..];
        if !tail.starts_with("p{") && !tail.starts_with("P{") {
            continue;
        }
        let start = start + 3;
        let Some((source_name, _)) = pattern[start..].split_once('}') else {
            continue;
        };
        let Some(name) = byte_script_property(source_name) else {
            continue;
        };
        let range = start..start + source_name.len();

        // Let PCRE distinguish real property escapes from quoted literals, comments and
        // verb arguments. An unknown property is reported immediately after its closing brace.
        let mut probe = rewritten.to_string();
        let marker = "unknownphpcompatproperty";
        probe.replace_range(range.clone(), marker);
        if builder.build(&probe).is_err_and(|error| {
            error.code() == UNKNOWN_UNICODE_PROPERTY && error.offset() == Some(start + marker.len() + 1)
        }) {
            rewritten.to_mut().replace_range(range, &name);
        }
    }
    rewritten
}

fn byte_script_property(name: &str) -> Option<String> {
    let name: String = name
        .chars()
        .filter(|c| !(c.is_ascii_whitespace() || matches!(c, '-' | '_' | '\u{b}')))
        .map(|c| c.to_ascii_lowercase())
        .collect();
    let (negation, name) = name.strip_prefix('^').map_or(("", name.as_str()), |name| ("^", name));
    let script = match name.split_once([':', '=']) {
        Some(("scx" | "scriptextensions", script)) => script,
        Some(_) => return None,
        None => name,
    };
    match script {
        "avst" | "avestan" | "cari" | "carian" | "copt" | "coptic" | "qaac" | "dupl" | "duployan" | "elba"
        | "elbasan" | "geor" | "georgian" | "glag" | "glagolitic" | "gong" | "gunjalagondi" | "goth" | "gothic"
        | "grek" | "greek" | "hani" | "han" | "latn" | "latin" | "lydi" | "lydian" | "mahj" | "mahajani" | "perm"
        | "oldpermic" | "shaw" | "shavian" => Some(format!("{negation}sc:{script}")),
        _ => None,
    }
}

fn has_byte_escape(pattern: &str) -> bool {
    let mut bytes = pattern.bytes();
    let mut quoting = false;
    while let Some(byte) = bytes.next() {
        if byte == b'\\' {
            match bytes.next() {
                Some(b'C') if !quoting => return true,
                Some(b'Q') => quoting = true,
                Some(b'E') => quoting = false,
                _ => {}
            }
        }
    }
    false
}

fn delimit(pattern: &str) -> Result<(&str, &str)> {
    let bytes = pattern.as_bytes();
    let Some(&open) = bytes
        .first()
        .filter(|byte| byte.is_ascii_punctuation() && **byte != b'\\')
    else {
        return Err(Error::invalid_argument(
            "PCRE pattern requires an ASCII punctuation delimiter",
        ));
    };
    let close = match open {
        b'(' => b')',
        b'[' => b']',
        b'{' => b'}',
        b'<' => b'>',
        _ => open,
    };
    let mut escaped = false;
    let mut depth = 1;
    for (index, &byte) in bytes.iter().enumerate().skip(1) {
        if escaped {
            escaped = false;
        } else if byte == b'\\' {
            escaped = true;
        } else if byte == close {
            depth -= 1;
            if depth == 0 {
                return Ok((&pattern[1..index], &pattern[index + 1..]));
            }
        } else if byte == open {
            depth += 1;
        }
    }
    Err(Error::invalid_argument("PCRE pattern has no closing delimiter"))
}

fn leading_directives(pattern: &str) -> usize {
    let mut rest = pattern;
    while let Some((directive, tail)) = rest.strip_prefix("(*").and_then(|s| s.split_once(')')) {
        let name = directive.split('=').next().unwrap_or(directive);
        if !matches!(
            name,
            "UTF"
                | "UTF8"
                | "UCP"
                | "CR"
                | "LF"
                | "CRLF"
                | "ANY"
                | "ANYCRLF"
                | "NUL"
                | "BSR_UNICODE"
                | "BSR_ANYCRLF"
                | "NOTEMPTY"
                | "NOTEMPTY_ATSTART"
                | "NO_AUTO_POSSESS"
                | "NO_DOTSTAR_ANCHOR"
                | "NO_JIT"
                | "NO_START_OPT"
                | "LIMIT_MATCH"
                | "LIMIT_DEPTH"
                | "LIMIT_RECURSION"
                | "LIMIT_HEAP"
        ) {
            break;
        }
        rest = tail;
    }
    pattern.len() - rest.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORDS: &str = "foo élève يوسُف १२३ 42";
    const BOUNDARIES: &str = "يوسُف e\u{0301} q\u{203f}r क\u{093e} w\u{200c}x\u{200d}y";

    fn captures(regex: &Regex, subject: &str) -> Vec<Vec<Option<(usize, usize)>>> {
        let mut result = Vec::new();
        let mut offset = 0;
        let mut hits = regex.capture_locations();
        while let Some(hit) = regex.captures_read_at(&mut hits, subject.as_bytes(), offset).unwrap() {
            result.push((0..hits.len()).map(|i| hits.get(i)).collect());
            offset = hit.end();
            if hit.start() == offset {
                let Some(next) = subject[offset..].chars().next() else {
                    break;
                };
                offset += next.len_utf8();
            }
        }
        result
    }

    #[test]
    fn unicode_word_escape_rewrite_matches_native_pcre2() {
        let cases = [
            (r"~(\w+)~u", WORDS),
            (r"~(\w+)~xu", WORDS),
            (r"~\b\w+\b~u", BOUNDARIES),
            (r"~\B~u", BOUNDARIES),
            (r"~\B~u", ""),
            (r"~[\w]+~xu", WORDS),
            (r"~\W+~u", BOUNDARIES),
            (r"~([\W]+)~u", BOUNDARIES),
            (r"~[[:digit:]\W]+~u", "१_ a\u{0301} 42\n\u{200d}"),
            (r"~[^]\Wq]+~u", "q]_\u{203f}r e\u{0301}"),
            (r"~[]\W-]+~u", "q]_\u{203f}r -\n42"),
            (r"~(?xxsx)[ ^ \W ^^ ]+~u", "q^_\u{203f}r e\u{0301}"),
            (r"~(?<=[\W])\w~u", BOUNDARIES),
            (r"~[\Q]\W\E\w]+~u", "]\\W_ e\u{0301}"),
            (r"~\\w|\Q\w\E|\w+~u", r"\w \\w élève"),
            (r"~\Q\\E\w+~u", "\\e\u{0301}"),
            (r"~\c\\w+~u", "\u{001c}e\u{0301}"),
            (r"~\#\w+(?#\w)~xu", "#e\u{0301}"),
            ("~# unmatched [ ( \\Q \\w\n\\w+~xu", BOUNDARIES),
            ("~(?x:# \\w\n\\w+)(?-x:#\\w+)(?^:#\\w+)~xu", "e\u{0301}#q\u{203f}r#é"),
            ("~(*CRLF)# \\w\n\\W\r\n\\w+~xu", BOUNDARIES),
            ("~(*ANY)# \\w\u{2028}\\w+~xu", BOUNDARIES),
            (r#"~(?C"\w)[#")\w+~u"#, BOUNDARIES),
            (r"~(*MARK:label\w[)\w+~u", BOUNDARIES),
            (r"~(*UTF)(*UCP)(\w+)~", BOUNDARIES),
        ];
        for (pattern, subject) in cases {
            let parsed = ParsedPattern::parse(pattern).unwrap();
            let (directives, body) = parsed.body.split_at(leading_directives(parsed.body));
            let rewritten = word::rewrite(body, directives, parsed.extended, parsed.utf);
            assert_ne!(body, rewritten, "{pattern:?}");

            let rewritten = parsed
                .builder
                .build(&format!("{directives}(*UCP){rewritten}"))
                .unwrap_or_else(|e| panic!("rewritten {pattern:?} did not compile: {e}"));
            let native = parsed.builder.build(&format!("{directives}(*UCP){body}")).unwrap();
            if pcre2_ucp_word_has_mn_and_pc() {
                assert_eq!(captures(&rewritten, subject), captures(&native, subject), "{pattern:?}");
            }
        }
    }

    #[test]
    fn unicode_word_escape_rewrite_leaves_opaque_tokens_alone() {
        let pattern = "\\\\w\\Q\\w\\W\\E # \\w \\Q [\n(?#\\b)(*MARK:\\W)(?C'\\B)')";
        assert!(matches!(word::rewrite(pattern, "", true, true), Cow::Borrowed(_)));
    }

    #[test]
    fn unicode_word_membership_and_boundaries_with_the_linked_engine() {
        for pattern in [r"~(\w+)~u", r"~(\w+)~xu", r"~(*UTF)(*UCP)(\w+)~"] {
            assert_eq!(
                match_all(pattern, WORDS).unwrap(),
                ["foo", "élève", "يوسُف", "१२३", "42"]
            );
        }
        let expected = ["يوسُف", "e\u{0301}", "q\u{203f}r", "क", "w", "x", "y"];
        assert_eq!(match_all(r"~\b\w+\b~u", BOUNDARIES).unwrap(), expected);
        assert_eq!(match_all(r"~[\w]+~xu", BOUNDARIES).unwrap(), expected);
        assert_eq!(match_all(r"~[^\W]+~u", BOUNDARIES).unwrap(), expected);
        assert_eq!(match_all(r"~\B(\x{0301})\b~u", BOUNDARIES).unwrap(), ["\u{0301}"]);
        assert_eq!(match_all(r"~[\W]+~u", "q\u{203f}r\n\u{093e}").unwrap(), ["\n\u{093e}"]);
        assert_eq!(match_all(r"~\b|\w+~u", "e\u{0301}").unwrap(), ["", "e\u{0301}", ""]);
        assert_eq!(match_all(r"~\w+~", "e\u{0301}é").unwrap(), ["e"]);
        assert_eq!(
            match_all(r"~(*UTF)\w+~", BOUNDARIES).unwrap(),
            ["e", "q", "r", "w", "x", "y"]
        );
        assert_eq!(match_all(r"~(*UCP)\w+~", "abc").unwrap(), ["abc"]);
    }
}
