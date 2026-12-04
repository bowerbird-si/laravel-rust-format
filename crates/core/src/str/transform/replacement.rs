use std::collections::HashMap;

use super::casing::lookup;
use super::unicode_data::PCRE_FOLD;
use super::words::portable_ascii_byte;
use crate::{Error, Result};

fn capture(output: &mut String, number: u8, whole: &str, first: Option<&str>) {
    match number {
        0 => output.push_str(whole),
        1 => output.push_str(first.unwrap_or_default()),
        _ => {}
    }
}

pub(super) fn expand_replacement(output: &mut String, replacement: &str, whole: &str, first: Option<&str>) {
    let mut chars = replacement.chars().peekable();
    let digit = |c: char| c.is_ascii_digit().then(|| c as u8 - b'0');
    while let Some(character) = chars.next() {
        if character == '\\'
            && let Some(escaped) = chars.next_if(|next| matches!(next, '\\' | '$'))
        {
            output.push(escaped);
        } else if matches!(character, '$' | '\\')
            && let Some(first_digit) = chars.next_if(|c| c.is_ascii_digit()).and_then(digit)
        {
            let group = chars
                .next_if(|c| c.is_ascii_digit())
                .and_then(digit)
                .map_or(first_digit, |second_digit| first_digit * 10 + second_digit);
            capture(output, group, whole, first);
        } else if character == '$' && chars.peek() == Some(&'{') {
            let mut rest = chars.clone();
            rest.next();
            if let Some(first_digit) = rest.next().and_then(digit) {
                let second_digit = rest.next_if(|c| c.is_ascii_digit()).and_then(digit);
                if rest.next() == Some('}') {
                    let group = second_digit.map_or(first_digit, |second| first_digit * 10 + second);
                    capture(output, group, whole, first);
                    chars = rest;
                    continue;
                }
            }
            output.push(character);
        } else {
            output.push(character);
        }
    }
}

/// Collapses runs of spaces as in Laravel's `Str::deduplicate($string)`.
///
/// ```
/// use laravel_rust_format_core::str::deduplicate;
/// assert_eq!(deduplicate("a    b"), "a b");
/// ```
pub fn deduplicate(value: &str) -> String {
    let mut output = String::with_capacity(value.len());
    let mut last_was_space = false;
    for character in value.chars() {
        if character != ' ' || !last_was_space {
            output.push(character);
        }
        last_was_space = character == ' ';
    }
    output
}

/// Applies Laravel's `Str::deduplicate($string, $characters)` patterns sequentially.
/// For a multiscalar pattern, only its final scalar repeats. An empty pattern produces
/// PHP's regex failure (`None`) if it is the last pattern in the list.
///
/// ```
/// use laravel_rust_format_core::str::deduplicate_with;
/// assert_eq!(deduplicate_with("abbb abab ♥♥", &["ab", "♥"]).as_deref(), Some("ab abab ♥"));
/// ```
pub fn deduplicate_with(value: &str, characters: &[&str]) -> Option<String> {
    let mut current = Some(value.to_owned());
    for &pattern in characters {
        let Some(last) = pattern.chars().next_back() else {
            current = None;
            continue;
        };
        let mut tail = current.as_deref().unwrap_or_default();
        let mut result = String::with_capacity(tail.len());
        while let Some(index) = tail.find(pattern) {
            let after_pattern = index + pattern.len();
            let remaining = tail[after_pattern..].trim_start_matches(last);
            let end = tail.len() - remaining.len();
            result.push_str(&tail[..index]);
            expand_replacement(&mut result, pattern, &tail[index..end], None);
            tail = remaining;
        }
        result.push_str(tail);
        current = Some(result);
    }
    current
}

/// Replaces every literal occurrence as in Laravel's case-sensitive `Str::replace`.
/// An empty search term leaves the string intact.
///
/// ```
/// use laravel_rust_format_core::str::replace;
/// assert_eq!(replace("♥", "*", "♥a♥"), "*a*");
/// ```
pub fn replace(search: &str, replacement: &str, subject: &str) -> String {
    replace_with(search, replacement, subject, true)
}

/// Applies `Str::replace($search, $replace, $subject, $caseSensitive)`.
/// When ignoring case, ASCII searches fold ASCII only. Other searches use PCRE-style
/// single-scalar equivalents, so ß cannot match two letters.
///
/// ```
/// use laravel_rust_format_core::str::replace_with;
/// assert_eq!(replace_with("é", "*", "É é E", false), "* * E");
/// ```
pub fn replace_with(search: &str, replacement: &str, subject: &str, case_sensitive: bool) -> String {
    if search.is_empty() {
        return subject.into();
    }
    if case_sensitive {
        return subject.replace(search, replacement);
    }

    fn fold(character: char) -> char {
        lookup(character, PCRE_FOLD)
            .and_then(|mapped| mapped.chars().next())
            .unwrap_or(character)
    }

    if search.bytes().all(portable_ascii_byte) {
        let folded_search = search.to_ascii_lowercase();
        let folded_subject = subject.to_ascii_lowercase();
        let matches = folded_subject
            .match_indices(&folded_search)
            .map(|(start, term)| (start, start + term.len()));
        return replace_ranges(subject, replacement, matches);
    }

    let folded_search: String = search.chars().map(fold).collect();
    let mut folded_subject = String::with_capacity(subject.len());
    let mut boundaries = Vec::new();
    for (offset, character) in subject.char_indices() {
        boundaries.push((folded_subject.len(), offset));
        folded_subject.push(fold(character));
    }
    boundaries.push((folded_subject.len(), subject.len()));

    let original_offset = |folded_offset| {
        let position = boundaries
            .binary_search_by_key(&folded_offset, |&(folded, _)| folded)
            .ok()?;
        Some(boundaries[position].1)
    };
    let matches = folded_subject
        .match_indices(&folded_search)
        .filter_map(|(start, term)| Some((original_offset(start)?, original_offset(start + term.len())?)));
    replace_ranges(subject, replacement, matches)
}

fn replace_ranges(subject: &str, replacement: &str, ranges: impl Iterator<Item = (usize, usize)>) -> String {
    let mut output = String::with_capacity(subject.len());
    let mut copied = 0;
    for (start, end) in ranges {
        output.push_str(&subject[copied..start]);
        output.push_str(replacement);
        copied = end;
    }
    output.push_str(&subject[copied..]);
    output
}

/// Replacement arguments for the list form of Laravel's `Str::replace`.
///
/// ```
/// use laravel_rust_format_core::str::{Replacements, replace_many};
/// assert_eq!(replace_many(&["a", "b"], Replacements::Each(&["x"]), "a b", true), "x ");
/// ```
#[derive(Clone, Copy, Debug)]
pub enum Replacements<'a> {
    /// Apply one replacement to every search term.
    All(&'a str),
    /// Pair terms with replacements in order. Missing entries mean the empty string.
    Each(&'a [&'a str]),
}

/// Applies the array form of Laravel's `Str::replace` in order.
/// Each term sees the output of the previous replacement.
///
/// ```
/// use laravel_rust_format_core::str::{replace_many, Replacements};
/// assert_eq!(replace_many(&["a", "b"], Replacements::Each(&["b", "c"]), "aba", true), "ccc");
/// ```
pub fn replace_many(search: &[&str], replacements: Replacements<'_>, subject: &str, case_sensitive: bool) -> String {
    let mut output = subject.to_owned();
    for (index, &term) in search.iter().enumerate() {
        let replacement = match replacements {
            Replacements::All(replacement) => replacement,
            Replacements::Each(replacements) => replacements.get(index).copied().unwrap_or_default(),
        };
        output = replace_with(term, replacement, &output, case_sensitive);
    }
    output
}

/// Replaces each occurrence in turn as in Laravel's `Str::replaceArray`.
/// A null or missing replacement preserves that occurrence of the search term.
///
/// ```
/// use laravel_rust_format_core::str::replace_array;
/// assert_eq!(replace_array("?", &[Some("yes"), None], "? or ? or ?").unwrap(), "yes or ? or ?");
/// ```
pub fn replace_array(search: &str, replacements: &[Option<&str>], subject: &str) -> Result<String> {
    if search.is_empty() {
        return Err(Error::invalid_argument(
            "explode(): Argument #1 ($separator) cannot be empty",
        ));
    }
    let mut segments = subject.split(search);
    let mut output = segments.next().unwrap_or_default().to_owned();
    for (position, segment) in segments.enumerate() {
        output.push_str(replacements.get(position).copied().flatten().unwrap_or(search));
        output.push_str(segment);
    }
    Ok(output)
}

/// Replaces the first literal occurrence as in Laravel's `Str::replaceFirst`.
///
/// ```
/// use laravel_rust_format_core::str::replace_first;
/// assert_eq!(replace_first("é", "E", "éé"), "Eé");
/// ```
pub fn replace_first(search: &str, replacement: &str, subject: &str) -> String {
    if search.is_empty() {
        subject.into()
    } else {
        subject.replacen(search, replacement, 1)
    }
}

/// Replaces the last literal occurrence as in Laravel's `Str::replaceLast`.
/// Overlapping occurrences are considered from the end.
///
/// ```
/// use laravel_rust_format_core::str::replace_last;
/// assert_eq!(replace_last("aa", "Z", "aaa"), "aZ");
/// ```
pub fn replace_last(search: &str, replacement: &str, subject: &str) -> String {
    if search.is_empty() {
        return subject.into();
    }
    let Some(offset) = subject.rfind(search) else {
        return subject.into();
    };
    format!(
        "{}{replacement}{}",
        &subject[..offset],
        &subject[offset + search.len()..]
    )
}

/// Applies Laravel's `Str::replaceStart` to a matching nonempty prefix.
///
/// ```
/// use laravel_rust_format_core::str::replace_start;
/// assert_eq!(replace_start("/", "→", "//home"), "→/home");
/// ```
pub fn replace_start(search: &str, replacement: &str, subject: &str) -> String {
    if !search.is_empty()
        && let Some(tail) = subject.strip_prefix(search)
    {
        return format!("{replacement}{tail}");
    }
    subject.into()
}

/// Applies Laravel's `Str::replaceEnd` to a matching nonempty suffix.
///
/// ```
/// use laravel_rust_format_core::str::replace_end;
/// assert_eq!(replace_end(".txt", ".md", "a.txt.txt"), "a.txt.md");
/// ```
pub fn replace_end(search: &str, replacement: &str, subject: &str) -> String {
    if !search.is_empty()
        && let Some(head) = subject.strip_suffix(search)
    {
        return format!("{head}{replacement}");
    }
    subject.into()
}

/// Removes a literal string as in Laravel's case-sensitive `Str::remove`.
///
/// ```
/// use laravel_rust_format_core::str::remove;
/// assert_eq!(remove("É", "Éé"), "é");
/// ```
pub fn remove(search: &str, subject: &str) -> String {
    replace(search, "", subject)
}

/// Removes terms in order as in Laravel's `Str::remove($search, $subject, $caseSensitive)`.
///
/// ```
/// use laravel_rust_format_core::str::remove_with;
/// assert_eq!(remove_with(&["é", "!"], "Élan!", false), "lan");
/// ```
pub fn remove_with(searches: &[&str], subject: &str, case_sensitive: bool) -> String {
    replace_many(searches, Replacements::All(""), subject, case_sensitive)
}

/// Applies Laravel's `Str::swap`, giving the longest matching term priority at each position.
/// Replacement text is emitted directly, and duplicate keys use their last supplied value.
///
/// ```
/// use laravel_rust_format_core::str::swap;
/// assert_eq!(swap(&[("a", "b"), ("aa", "a"), ("b", "c")], "aaab"), "abc");
/// ```
pub fn swap(map: &[(&str, &str)], subject: &str) -> String {
    let terms: HashMap<_, _> = map.iter().copied().filter(|(key, _)| !key.is_empty()).collect();
    let mut lengths: Vec<_> = terms.keys().map(|key| key.len()).collect();
    lengths.sort_unstable_by(|a, b| b.cmp(a));
    lengths.dedup();

    let mut output = String::with_capacity(subject.len());
    let mut tail = subject;
    while !tail.is_empty() {
        let term = lengths.iter().find_map(|&size| {
            let prefix = tail.get(..size)?;
            terms.get(prefix).map(|&replacement| (size, replacement))
        });
        if let Some((size, replacement)) = term {
            output.push_str(replacement);
            tail = &tail[size..];
        } else if let Some(first) = tail.chars().next() {
            output.push(first);
            tail = &tail[first.len_utf8()..];
        }
    }
    output
}
