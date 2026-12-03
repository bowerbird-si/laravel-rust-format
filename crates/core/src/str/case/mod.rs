//! Case conversion for Laravel 13's Illuminate\Support\Str.
//!
//! Behavioral reference: illuminate/support v13.39.0, Str.php (MIT).
//!
//! | PHP | Rust |
//! | --- | --- |
//! | Str::upper, Str::lower | [upper], [lower] |
//! | Str::ucfirst, Str::lcfirst | [ucfirst], [lcfirst] |
//! | Str::title, Str::headline | [title], [headline] |
//! | Str::ucsplit | [ucsplit] |

mod tables;

pub(super) use tables::WIDE;

pub(super) fn in_ranges(character: char, ranges: &[(u32, u32)]) -> bool {
    let point = u32::from(character);
    let next = ranges.partition_point(|&(_, end)| end < point);
    ranges.get(next).is_some_and(|&(start, _)| start <= point)
}

fn mapping(character: char, table: &[(char, &'static str)]) -> Option<&'static str> {
    table
        .binary_search_by_key(&character, |&(source, _)| source)
        .ok()
        .map(|index| table[index].1)
}

fn append_mapping(output: &mut String, character: char, target: Option<&str>) {
    if let Some(target) = target {
        output.push_str(target);
    } else {
        output.push(character);
    }
}

fn title_mapping(character: char) -> Option<&'static str> {
    mapping(character, tables::TITLE_OVERRIDES).or_else(|| mapping(character, tables::UPPER))
}

fn is_cased(character: char) -> bool {
    in_ranges(character, tables::CASED)
}

fn is_case_ignorable(character: char) -> bool {
    in_ranges(character, tables::CASE_IGNORABLE)
}

// mbstring handles sigma context in blocks of 64 scalars. The oldest
// lookbehind scalar and additional input beyond the current block are tested
// for Cased even when they are also Case_Ignorable.
const CASE_BLOCK: usize = 64;

fn final_sigma(before: &str, after: &str, position: usize) -> bool {
    let cased_before = before
        .chars()
        .rev()
        .take(CASE_BLOCK)
        .enumerate()
        .find(|&(distance, character)| distance == CASE_BLOCK - 1 || !is_case_ignorable(character))
        .is_some_and(|(_, character)| is_cased(character));
    cased_before
        && !after
            .chars()
            .enumerate()
            .find(|&(distance, character)| {
                !is_case_ignorable(character)
                    || (distance >= CASE_BLOCK - 1 - position % CASE_BLOCK && is_cased(character))
            })
            .is_some_and(|(_, character)| is_cased(character))
}

fn lower_or_title(value: &str, title: bool) -> String {
    let mut output = String::with_capacity(value.len());
    let mut previous_is_cased = false;
    for (position, (offset, character)) in value.char_indices().enumerate() {
        let target = if title && !previous_is_cased {
            title_mapping(character)
        } else if character == 'Σ' && final_sigma(&value[..offset], &value[offset + character.len_utf8()..], position)
        {
            Some("ς")
        } else {
            mapping(character, tables::LOWER)
        };
        append_mapping(&mut output, character, target);
        if title && !is_case_ignorable(character) {
            previous_is_cased = is_cased(character);
        }
    }
    output
}

fn map_first(value: &str, convert: impl FnOnce(char) -> Option<&'static str>) -> String {
    let mut characters = value.chars();
    let mut output = String::with_capacity(value.len());
    if let Some(first) = characters.next() {
        append_mapping(&mut output, first, convert(first));
        output.push_str(characters.as_str());
    }
    output
}

/// Uppercases a string like PHP Laravel's Str::upper, using PHP 8.4's Unicode 16 data.
/// A single character can expand into several characters.
///
/// ~~~
/// use laravel_rust_format_core::str::upper;
/// assert_eq!(upper("Straße ﬁ"), "STRASSE FI");
/// ~~~
pub fn upper(value: &str) -> String {
    let mut output = String::with_capacity(value.len());
    for character in value.chars() {
        append_mapping(&mut output, character, mapping(character, tables::UPPER));
    }
    output
}

/// Lowercases a string like PHP Laravel's Str::lower, using PHP 8.4's Unicode 16 data.
/// The Greek capital sigma maps to a final sigma in context, and dotted capital I expands.
///
/// ~~~
/// use laravel_rust_format_core::str::lower;
/// assert_eq!(lower("ΟΣ ΟΣΑ İ"), "ος οσα i\u{307}");
/// ~~~
pub fn lower(value: &str) -> String {
    lower_or_title(value, false)
}

/// Converts a string to PHP Laravel's Str::title case using mbstring's Unicode rules.
/// A digit can start a new titlecased segment, and digraphs use their titlecase forms.
/// Laravel for Rust's own Str::title uses Rust uppercase mappings and keeps letters
/// after digits within the same word.
///
/// ~~~
/// use laravel_rust_format_core::str::title;
/// assert_eq!(title("O'NEIL'S MCDONALD-SMITH, ǆEMAL 1st"), "O'neil's Mcdonald-Smith, ǅemal 1St");
/// ~~~
pub fn title(value: &str) -> String {
    lower_or_title(value, true)
}

/// Titlecases the first Unicode scalar, like PHP Laravel's Str::ucfirst.
/// The remaining text is copied verbatim.
///
/// ~~~
/// use laravel_rust_format_core::str::ucfirst;
/// assert_eq!(ucfirst("élan"), "Élan");
/// assert_eq!(ucfirst("ße"), "Sse");
/// ~~~
pub fn ucfirst(value: &str) -> String {
    map_first(value, title_mapping)
}

/// Lowercases the first Unicode scalar, like PHP Laravel's Str::lcfirst.
/// The first scalar can expand and the remaining text is copied verbatim.
///
/// ~~~
/// use laravel_rust_format_core::str::lcfirst;
/// assert_eq!(lcfirst("İSTANBUL"), "i\u{307}STANBUL");
/// ~~~
pub fn lcfirst(value: &str) -> String {
    map_first(value, |character| mapping(character, tables::LOWER))
}

/// Splits just before each Unicode uppercase letter, like PHP Laravel's Str::ucsplit.
/// Each uppercase letter in an acronym starts a segment. The slices borrow from the input.
/// The uppercase category follows bundled PCRE2 10.44 in PHP 8.4, which uses Unicode 15.
///
/// ~~~
/// use laravel_rust_format_core::str::ucsplit;
/// assert_eq!(ucsplit("aLElan"), ["a", "L", "Elan"]);
/// ~~~
pub fn ucsplit(value: &str) -> Vec<&str> {
    let mut pieces = Vec::new();
    let mut start = 0;
    for (index, character) in value.char_indices() {
        if index != 0 && in_ranges(character, tables::UPPERCASE_LETTER) {
            pieces.push(&value[start..index]);
            start = index;
        }
    }
    if !value.is_empty() {
        pieces.push(&value[start..]);
    }
    pieces
}

// PHP's PCRE \s in UTF mode includes Unicode whitespace plus Mongolian vowel separator.
pub(super) fn regex_space(character: char) -> bool {
    matches!(
        character,
        '\t'..='\r'
            | ' '
            | '\u{85}'
            | '\u{a0}'
            | '\u{1680}'
            | '\u{180e}'
            | '\u{2000}'..='\u{200a}'
            | '\u{2028}'..='\u{2029}'
            | '\u{202f}'
            | '\u{205f}'
            | '\u{3000}'
    )
}

/// Formats a label like PHP Laravel's Str::headline.
/// A multiword label is split at whitespace. A single token is split at uppercase letters,
/// which also splits consecutive capitals. Hyphens and underscores become spaces.
///
/// ~~~
/// use laravel_rust_format_core::str::headline;
/// assert_eq!(headline("EU-blue card"), "Eu Blue Card");
/// assert_eq!(headline("emailNotificationSent"), "Email Notification Sent");
/// assert_eq!(headline("laravel_p_h_p_framework"), "Laravel P H P Framework");
/// ~~~
pub fn headline(value: &str) -> String {
    let mut parts: Vec<_> = value.split(regex_space).filter(|part| !part.is_empty()).collect();
    if let [part] = parts.as_slice() {
        parts = ucsplit(part);
    }

    let mut output = String::with_capacity(value.len());
    for part in parts {
        // PHP array_filter drops the string "0" along with empty pieces.
        for word in title(part)
            .split(['-', '_', ' '])
            .filter(|word| !matches!(*word, "" | "0"))
        {
            if !output.is_empty() {
                output.push(' ');
            }
            output.push_str(word);
        }
    }
    output
}
