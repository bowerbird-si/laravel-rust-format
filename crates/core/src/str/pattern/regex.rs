use crate::{Error, Result};
use pcre2::bytes::{CaptureLocations, Regex, RegexBuilder};
use std::borrow::Cow;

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
    let pattern = Pattern::parse(pattern)?;
    let regex = pattern.compile(false)?;
    let mut locations = regex.capture_locations();
    let Some(found) = regex
        .captures_read(&mut locations, subject.as_bytes())
        .map_err(pcre_error)?
    else {
        return Ok("");
    };
    if let Some((start, end)) = locations.get(1) {
        return capture_text(subject.as_bytes(), start, end);
    }
    if (2..locations.len()).any(|index| locations.get(index).is_some()) {
        return Ok("");
    }
    capture_text(subject.as_bytes(), found.start(), found.end())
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
    for pattern in patterns.into().as_slice() {
        let regex = Pattern::parse(pattern)?.compile(false)?;
        if regex.is_match(value.as_bytes()).map_err(pcre_error)? {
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
    let pattern = Pattern::parse(pattern)?;
    let mut output = Vec::new();
    pattern.walk(subject.as_bytes(), |captures| {
        output.push(captures.get(usize::from(captures.locations.len() > 1))?.unwrap_or(""));
        Ok(true)
    })?;
    Ok(output)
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
    replace_sequence(patterns.into(), subject, limit, |_, captures, output| {
        expand_replacement(replacement, captures, output);
        Ok(())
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
    replace_sequence(patterns.into(), subject, limit, |index, captures, output| {
        expand_replacement(replacements.get(index).copied().unwrap_or(""), captures, output);
        Ok(())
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
    replace_sequence(patterns.into(), subject, limit, |_, captures, output| {
        output.extend_from_slice(replacement(captures)?.as_bytes());
        Ok(())
    })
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

fn replace_sequence(
    patterns: Patterns<'_>,
    subject: &str,
    limit: i64,
    mut replacement: impl FnMut(usize, &MatchCaptures<'_, '_>, &mut Vec<u8>) -> Result<()>,
) -> Result<String> {
    let mut current = Cow::Borrowed(subject.as_bytes());
    for (index, pattern) in patterns.as_slice().iter().enumerate() {
        let pattern = Pattern::parse(pattern)?;
        if limit == 0 {
            pattern.compile(false)?;
            continue;
        }
        let mut output = Vec::new();
        let mut copied = 0;
        let mut remaining = limit;
        pattern.walk(&current, |captures| {
            let (start, end) = captures.locations.get(0).expect("matched");
            let preceding = current
                .get(copied..start)
                .ok_or_else(|| Error::unsupported("PCRE returned an overlapping replacement range"))?;
            output.extend_from_slice(preceding);
            replacement(index, captures, &mut output)?;
            copied = end;
            if remaining > 0 {
                remaining -= 1;
            }
            Ok(remaining != 0)
        })?;
        output.extend_from_slice(&current[copied..]);
        current = Cow::Owned(output);
    }
    String::from_utf8(current.into_owned()).map_err(|_| Error::unsupported("PCRE replacement is not valid UTF-8"))
}

fn expand_replacement(replacement: &str, captures: &MatchCaptures<'_, '_>, output: &mut Vec<u8>) {
    let mut rest = replacement;
    while let Some(index) = rest.find(['$', '\\']) {
        let (literal, tokens) = rest.split_at(index);
        output.extend_from_slice(literal.as_bytes());
        let marker = tokens.as_bytes()[0] as char;
        rest = &tokens[1..];
        if marker == '\\' && rest.starts_with(['\\', '$']) {
            output.push(rest.as_bytes()[0]);
            rest = &rest[1..];
        } else if let Some((index, tail)) = numeric_reference(rest, marker) {
            if let Some((start, end)) = captures.locations.get(index) {
                output.extend_from_slice(&captures.subject[start..end]);
            }
            rest = tail;
        } else {
            output.push(marker as u8);
        }
    }
    output.extend_from_slice(rest.as_bytes());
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

fn pcre_error(error: pcre2::Error) -> Error {
    Error::invalid_argument(error.to_string())
}

struct Pattern<'p> {
    builder: RegexBuilder,
    body: &'p str,
    flags: String,
    unicode_classes: bool,
    utf: bool,
}

impl<'p> Pattern<'p> {
    fn parse(pattern: &'p str) -> Result<Self> {
        let pattern = pattern.trim_start_matches(|c: char| c.is_ascii_whitespace() || c == '\u{b}');
        let (body, modifiers) = delimit(pattern)?;
        let mut builder = RegexBuilder::new();
        let mut flags = String::new();
        let mut unicode_classes = false;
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
            utf,
        })
    }

    fn compile(&self, retry_after_empty: bool) -> Result<Regex> {
        if self.flags.is_empty() && !self.unicode_classes && !retry_after_empty {
            return self.build(self.body);
        }
        let (directives, body) = self.body.split_at(leading_directives(self.body));
        let mut prefix = directives.to_owned();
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
        if !retry_after_empty {
            return self.build(&format!("{prefix}{body}"));
        }

        // PHP retries a zero-length match anchored at the current offset. The safe binding
        // does not expose per-match options, so use PCRE's start-of-match assertion and verb.
        let anchored = format!(r"{prefix}\G(?:{body}");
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

    fn walk<'s>(
        &self,
        subject: &'s [u8],
        mut on_match: impl FnMut(&MatchCaptures<'s, '_>) -> Result<bool>,
    ) -> Result<()> {
        let regex = self.compile(false)?;
        let mut locations = regex.capture_locations();
        let mut retry_regex = None;
        let mut offset = 0;
        let mut retry = false;
        loop {
            let active: (&Regex, &mut CaptureLocations) = if retry {
                if retry_regex.is_none() {
                    let regex = self.compile(true)?;
                    let locations = regex.capture_locations();
                    retry_regex = Some((regex, locations));
                }
                let (regex, locations) = retry_regex.as_mut().expect("compiled above");
                (regex, locations)
            } else {
                (&regex, &mut locations)
            };
            let (regex, locations) = active;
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
