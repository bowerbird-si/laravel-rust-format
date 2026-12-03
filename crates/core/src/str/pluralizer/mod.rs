//! English inflection from Laravel 13's `Illuminate\Support\Pluralizer` and Doctrine Inflector 2.1.1 (MIT).
//!
//! | PHP | Rust |
//! | --- | --- |
//! | `Str::plural($value, $count)` | [`plural`] |
//! | `Str::plural($value)` | [`pluralize`] |
//! | `Str::singular($value)` | [`singular`] |
//! | `Str::pluralStudly($value, $count)` | [`plural_studly`] |
//! | `Str::pluralPascal($value, $count)` | [`plural_pascal`] |
//!
//! These functions use the PHP framework's default English rules.

mod generated;

use std::ops::Range;

use crate::PhpNumber;

use generated::{
    IRREGULAR_PLURALS, IRREGULAR_SINGULARS, LARAVEL_UNCOUNTABLE, LOWERCASE_CHANGES, PLURAL_RULES, PLURAL_UNINFLECTED,
    SINGULAR_RULES, SINGULAR_UNINFLECTED, UPPERCASE_CHANGES,
};

/// Returns the English plural as in Laravel's `Str::plural($value, $count)`.
///
/// PHP leaves the argument as supplied when the absolute count truncates to 1, including
/// `-1` and `1.5`. For a PHP array or countable argument, pass its length. For Laravel's
/// `prependCount` (`3 cities`), use [`plural_with_count`].
///
/// Laravel for Rust's own `Str::plural` uses the `pluralizer` crate. The two inflectors
/// differ in their treatment of words such as `money`, `data`, `media`, and `octopus`
/// across pluralization and singularization.
///
/// ```
/// use laravel_rust_format_core::str::plural;
///
/// assert_eq!(plural("city", 2), "cities");
/// assert_eq!(plural("city", -1.5), "city");
/// assert_eq!(plural("cities", 1), "cities");
/// ```
pub fn plural(value: &str, count: impl Into<PhpNumber>) -> String {
    if (1.0..2.0).contains(&count.into().as_f64().abs())
        || !has_plural_ending(value)
        || LARAVEL_UNCOUNTABLE.iter().any(|word| word.eq_ignore_ascii_case(value))
    {
        return value.to_owned();
    }

    inflect(value, PLURAL_UNINFLECTED, IRREGULAR_PLURALS, PLURAL_RULES)
}

/// The count and its plural, as in Laravel's `Str::plural($value, $count, prependCount: true)`.
///
/// The count is formatted with [`crate::number::format`] (`Number::format`, English), so
/// thousands get separators and fractions keep up to three digits.
///
/// ```
/// use laravel_rust_format_core::str::plural_with_count;
///
/// assert_eq!(plural_with_count("city", 3), "3 cities");
/// assert_eq!(plural_with_count("city", 1), "1 city");
/// assert_eq!(plural_with_count("source", 1234), "1,234 sources");
/// ```
pub fn plural_with_count(value: &str, count: impl Into<PhpNumber>) -> String {
    let count = count.into();
    format!("{} {}", crate::number::format(count), plural(value, count))
}

/// Returns the English plural using the default count of 2, as in Laravel's `Str::plural($value)`.
///
/// ```
/// use laravel_rust_format_core::str::pluralize;
///
/// assert_eq!(pluralize("octopus"), "octopuses");
/// assert_eq!(pluralize("money"), "money");
/// ```
pub fn pluralize(value: &str) -> String {
    plural(value, 2)
}

/// Returns the English singular as in Laravel's `Str::singular($value)`.
///
/// ```
/// use laravel_rust_format_core::str::singular;
///
/// assert_eq!(singular("CHILDREN"), "CHILD");
/// assert_eq!(singular("media"), "medium");
/// assert_eq!(singular("data"), "data");
/// ```
pub fn singular(value: &str) -> String {
    inflect(value, SINGULAR_UNINFLECTED, IRREGULAR_SINGULARS, SINGULAR_RULES)
}

/// Inflects the final segment as in Laravel's `Str::pluralStudly($value, $count)`.
///
/// As in Laravel, an ASCII capital after any character except a newline begins a new
/// segment, including within an acronym. Use 2 for the PHP default count.
///
/// ```
/// use laravel_rust_format_core::str::plural_studly;
///
/// assert_eq!(plural_studly("blogPost", 2), "blogPosts");
/// assert_eq!(plural_studly("BlogPost", 1), "BlogPost");
/// ```
pub fn plural_studly(value: &str, count: impl Into<PhpNumber>) -> String {
    let split = value
        .as_bytes()
        .windows(2)
        .rposition(|pair| pair[0] != b'\n' && pair[1].is_ascii_uppercase())
        .map_or(0, |index| index + 1);
    let (prefix, last) = value.split_at(split);
    format!("{prefix}{}", plural(last, count))
}

/// Inflects the final segment as in Laravel's `Str::pluralPascal($value, $count)`.
///
/// This PHP method delegates to `Str::pluralStudly`. Use 2 for the PHP default count.
///
/// ```
/// use laravel_rust_format_core::str::plural_pascal;
///
/// assert_eq!(plural_pascal("StepChild", 2), "StepChildren");
/// ```
pub fn plural_pascal(value: &str, count: impl Into<PhpNumber>) -> String {
    plural_studly(value, count)
}

fn has_plural_ending(value: &str) -> bool {
    let value = value.strip_suffix('\n').unwrap_or(value);
    !value.contains('\n')
        && value
            .chars()
            .next_back()
            .is_some_and(|last| last.is_ascii_alphanumeric() || matches!(last, '\u{80}'..='\u{ffff}'))
}

#[derive(Clone, Copy)]
enum Uninflected {
    Exact(&'static str),
    WordPrefix(&'static str),
    LineSuffix(&'static str),
}

impl Uninflected {
    fn matches(self, word: &str) -> bool {
        match self {
            Self::Exact(exact) => word == exact,
            Self::WordPrefix(suffix) => word.strip_suffix(suffix).is_some_and(|prefix| {
                !prefix.is_empty() && prefix.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
            }),
            Self::LineSuffix(suffix) => word.ends_with(suffix) && !word.contains('\n'),
        }
    }
}

fn inflect(value: &str, uninflected: &[Uninflected], irregular: &[(&str, &str)], rules: &[Rule]) -> String {
    if value.is_empty() {
        return String::new();
    }

    let lower = value.to_ascii_lowercase();
    let line = lower.strip_suffix('\n').unwrap_or(&lower);
    if uninflected.iter().any(|pattern| pattern.matches(line)) {
        return value.to_owned();
    }

    if let Ok(index) = irregular.binary_search_by_key(&lower.as_str(), |&(from, _)| from) {
        let mut result = irregular[index].1.to_owned();
        if value.as_bytes()[0].is_ascii_uppercase() {
            capitalize_first(&mut result);
        }
        return match_case(result, value);
    }

    for rule in rules {
        if let Some(result) = rule.replace(value.as_bytes(), lower.as_bytes()) {
            return match_case(result, value);
        }
    }

    value.to_owned()
}

fn capitalize_first(value: &mut str) {
    if let Some(first) = value.get_mut(..1) {
        first.make_ascii_uppercase();
    }
}

fn match_case(mut result: String, comparison: &str) -> String {
    // All introduced characters are ASCII. Any copied Unicode characters already have the
    // requested case whenever PHP's mb_strtolower or mb_strtoupper matches the input.
    if comparison.chars().any(|c| changes_case(c, LOWERCASE_CHANGES)) {
        if !comparison.chars().any(|c| changes_case(c, UPPERCASE_CHANGES)) {
            result.make_ascii_uppercase();
        } else if !comparison.as_bytes()[0].is_ascii_lowercase() {
            capitalize_first(&mut result);
        }
    }
    // If ucfirst would change the comparison, ucwords would too.
    result
}

fn changes_case(c: char, ranges: &[(u32, u32, u32)]) -> bool {
    let c = c as u32;
    let index = ranges.partition_point(|&(_, end, _)| end < c);
    ranges
        .get(index)
        .is_some_and(|&(start, _, stride)| c >= start && (c - start).is_multiple_of(stride))
}

enum LeadingByte {
    None,
    OneOf(&'static [u8]),
    Except(&'static [u8]),
}

enum Piece {
    Copy(usize, usize),
    Text(&'static [u8]),
}

// Doctrine's regular rules are ordered. Each path is one fixed-width alternative,
// optionally with a leading byte class and a start anchor.
struct Path {
    at_start: bool,
    leading: LeadingByte,
    literal: &'static [u8],
    replacement: &'static [Piece],
}

impl Path {
    fn width(&self) -> usize {
        self.literal.len() + usize::from(!matches!(self.leading, LeadingByte::None))
    }

    fn matches(&self, word: &[u8], start: usize) -> bool {
        if self.at_start && start != 0 {
            return false;
        }
        let Some(matched) = word.get(start..start + self.width()) else {
            return false;
        };
        match self.leading {
            LeadingByte::None => matched == self.literal,
            LeadingByte::OneOf(bytes) => bytes.contains(&matched[0]) && matched[1..] == *self.literal,
            LeadingByte::Except(bytes) => !bytes.contains(&matched[0]) && matched[1..] == *self.literal,
        }
    }
}

enum Position {
    Anywhere,
    End,
    LineEnd,
    EndUnless(&'static [u8]),
    EndWithRepeated(&'static [u8]),
}

struct Rule {
    position: Position,
    paths: &'static [Path],
}

impl Rule {
    fn replace(&self, original: &[u8], lower: &[u8]) -> Option<String> {
        let (mut matched, mut path) = self.find(lower, 0)?;
        let mut result = Vec::with_capacity(original.len() + 2);
        let mut copied_until = 0;
        loop {
            result.extend_from_slice(&original[copied_until..matched.start]);
            for piece in path.replacement {
                match *piece {
                    Piece::Copy(start, end) => {
                        result.extend_from_slice(&original[matched.start + start..matched.start + end])
                    }
                    Piece::Text(bytes) => result.extend_from_slice(bytes),
                }
            }
            copied_until = matched.end;
            let next = if matched.is_empty() {
                matched.end + 1
            } else {
                matched.end
            };
            let Some(found) = self.find(lower, next) else {
                break;
            };
            (matched, path) = found;
        }
        result.extend_from_slice(&original[copied_until..]);
        // The byte-oriented PHP regexes can capture the last byte of a UTF-8 character.
        // Every such capture is written back in place, preserving that character.
        Some(String::from_utf8(result).expect("inflection preserves UTF-8"))
    }

    fn find(&self, word: &[u8], from: usize) -> Option<(Range<usize>, &Path)> {
        if matches!(self.position, Position::Anywhere) {
            for start in from..=word.len() {
                for path in self.paths {
                    if path.matches(word, start) {
                        return Some((start..start + path.width(), path));
                    }
                }
            }
            return None;
        }

        // PCRE's dollar anchor also matches immediately before one final LF.
        let line = word.strip_suffix(b"\n").unwrap_or(word);
        for end in line.len()..=word.len() {
            let prefix = &word[..end];
            let candidate = match self.position {
                Position::LineEnd if prefix.contains(&b'\n') => continue,
                Position::EndUnless(suffix) if prefix.ends_with(suffix) => continue,
                Position::EndWithRepeated(suffix) => {
                    let mut candidate = prefix;
                    while let Some(shorter) = candidate.strip_suffix(suffix) {
                        candidate = shorter;
                    }
                    candidate
                }
                _ => prefix,
            };

            let found = self
                .paths
                .iter()
                .filter_map(|path| {
                    let start = candidate.len().checked_sub(path.width())?;
                    (start >= from && path.matches(candidate, start)).then_some((start..end, path))
                })
                .min_by_key(|(range, _)| range.start);
            if found.is_some() {
                return found;
            }
        }
        None
    }
}
