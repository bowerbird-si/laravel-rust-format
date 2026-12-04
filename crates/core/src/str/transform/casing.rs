use super::replacement::expand_replacement;
use super::unicode_data::{
    FOLD, FOLD_SIMPLE, LOWER_SIMPLE, LOWERCASE_LETTER, TITLE_KEEP, TITLE_SET, TITLE_SIMPLE, UPPER_SIMPLE,
};
use crate::str::case::{in_ranges, lcfirst, lower, regex_space, title, ucfirst, upper};

pub(super) fn lookup(character: char, table: &[(char, &'static str)]) -> Option<&'static str> {
    table
        .binary_search_by_key(&character, |&(source, _)| source)
        .ok()
        .map(|index| table[index].1)
}

fn mapped(output: &mut String, character: char, table: &[(char, &'static str)]) {
    if let Some(target) = lookup(character, table) {
        output.push_str(target);
    } else {
        output.push(character);
    }
}

/// Converts a string as in Laravel's `Str::camel($value)`. Only the first scalar
/// of the studly result is lowercased, so uppercase acronyms retain their other capitals.
///
/// ```
/// use laravel_rust_format_core::str::camel;
/// assert_eq!(camel("HTML-parser"), "hTMLParser");
/// ```
pub fn camel(value: &str) -> String {
    lcfirst(&studly(value))
}

/// Converts a string as in Laravel's `Str::kebab($value)`. ASCII uppercase letters
/// in an acronym get separate segments.
///
/// ```
/// use laravel_rust_format_core::str::kebab;
/// assert_eq!(kebab("getHTTPResponse"), "get-h-t-t-p-response");
/// ```
pub fn kebab(value: &str) -> String {
    snake_with(value, "-")
}

/// Converts a string as in Laravel's `Str::snake($value)`, with an underscore delimiter.
/// Existing punctuation survives, even when it touches an inserted separator.
///
/// ```
/// use laravel_rust_format_core::str::snake;
/// assert_eq!(snake("foo-Bar"), "foo-_bar");
/// ```
pub fn snake(value: &str) -> String {
    snake_with(value, "_")
}

/// Converts a string as in Laravel's `Str::snake($value, $delimiter)`.
/// The delimiter participates in PHP's regex replacement syntax and is lowercased with the result.
///
/// ```
/// use laravel_rust_format_core::str::snake_with;
/// assert_eq!(snake_with("blueGreen", "X"), "bluexgreen");
/// assert_eq!(snake_with("AbC", "2"), "ac");
/// ```
pub fn snake_with(value: &str, delimiter: &str) -> String {
    if value.bytes().all(|byte| byte.is_ascii_lowercase()) {
        return value.into();
    }

    // Laravel uses PHP's native ucwords here, before removing Unicode whitespace.
    let mut previous_is_separator = true;
    let mut words = String::with_capacity(value.len());
    for character in value.chars() {
        if !regex_space(character) {
            words.push(if previous_is_separator {
                character.to_ascii_uppercase()
            } else {
                character
            });
        }
        previous_is_separator = is_native_separator(character);
    }

    let replacement = format!("$1{delimiter}");
    let mut output = String::with_capacity(words.len());
    let mut characters = words.char_indices().peekable();
    while let Some((offset, character)) = characters.next() {
        if characters.peek().is_some_and(|&(_, next)| next.is_ascii_uppercase()) {
            let group = &words[offset..offset + character.len_utf8()];
            expand_replacement(&mut output, &replacement, group, Some(group));
        } else {
            output.push(character);
        }
    }
    lower(&output)
}

fn is_native_separator(character: char) -> bool {
    matches!(character, ' ' | '\t'..='\r')
}

/// Converts a string as in Laravel's `Str::studly($value)`, preserving acronym capitals.
///
/// ```
/// use laravel_rust_format_core::str::studly;
/// assert_eq!(studly("étoile-XML_parser"), "ÉtoileXMLParser");
/// ```
pub fn studly(value: &str) -> String {
    studly_with(value, false)
}

/// Converts a string as in Laravel's `Str::studly($value, $normalize)`.
/// Normalization lowercases only entire tokens made of ASCII capitals before capitalizing them.
///
/// ```
/// use laravel_rust_format_core::str::studly_with;
/// assert_eq!(studly_with("XML HTTP2 ÉLAN", true), "XmlHTTP2ÉLAN");
/// ```
pub fn studly_with(value: &str, normalize: bool) -> String {
    value
        .split(|character| matches!(character, '-' | '_') || regex_space(character))
        .filter(|word| !word.is_empty())
        .map(|word| {
            if normalize && word.bytes().all(|byte| byte.is_ascii_uppercase()) {
                ucfirst(&lower(word))
            } else {
                ucfirst(word)
            }
        })
        .collect()
}

/// Converts a string as in Laravel's `Str::pascal($value)`, an alias of `Str::studly`.
///
/// ```
/// use laravel_rust_format_core::str::pascal;
/// assert_eq!(pascal("some_status"), "SomeStatus");
/// ```
pub fn pascal(value: &str) -> String {
    studly(value)
}

/// Converts a string as in Laravel's `Str::pascal($value, $normalize)`.
/// With normalization enabled, standalone ASCII acronyms become titlecase words.
///
/// ```
/// use laravel_rust_format_core::str::pascal_with;
/// assert_eq!(pascal_with("XML_parser", true), "XmlParser");
/// ```
pub fn pascal_with(value: &str, normalize: bool) -> String {
    studly_with(value, normalize)
}

/// The eight `MB_CASE_*` modes accepted by Laravel's `Str::convertCase`.
/// Simple modes map each scalar to at most one scalar.
///
/// ```
/// use laravel_rust_format_core::str::{CaseMode, convert_case_with};
/// assert_eq!(convert_case_with("Straße", CaseMode::UpperSimple), "STRAßE");
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CaseMode {
    /// PHP `MB_CASE_UPPER`. Expands letters such as ß to SS.
    Upper,
    /// PHP `MB_CASE_LOWER`. Uses context for Greek sigma.
    Lower,
    /// PHP `MB_CASE_TITLE`. Applies mbstring's cased and case-ignorable word boundaries.
    Title,
    /// PHP `MB_CASE_FOLD`, the default. Expands letters and unifies both forms of sigma.
    #[default]
    Fold,
    /// PHP `MB_CASE_UPPER_SIMPLE`. Keeps ß intact.
    UpperSimple,
    /// PHP `MB_CASE_LOWER_SIMPLE`. Maps capital sigma to σ in every position.
    LowerSimple,
    /// PHP `MB_CASE_TITLE_SIMPLE`. Keeps the title boundary rules with single-scalar mappings.
    TitleSimple,
    /// PHP `MB_CASE_FOLD_SIMPLE`. Folds capital sharp S to ß and keeps ß intact.
    FoldSimple,
}

/// Folds UTF-8 text as in Laravel's default `Str::convertCase($string)`.
///
/// ```
/// use laravel_rust_format_core::str::convert_case;
/// assert_eq!(convert_case("Straße Σς"), "strasse σσ");
/// ```
pub fn convert_case(value: &str) -> String {
    convert_case_with(value, CaseMode::Fold)
}

/// Converts UTF-8 text as in Laravel's `Str::convertCase($string, $mode)`.
///
/// ```
/// use laravel_rust_format_core::str::{CaseMode, convert_case_with};
/// assert_eq!(convert_case_with("AΣ ǆEMAL", CaseMode::TitleSimple), "Aσ ǅemal");
/// ```
pub fn convert_case_with(value: &str, mode: CaseMode) -> String {
    let table = match mode {
        CaseMode::Upper => return upper(value),
        CaseMode::Lower => return lower(value),
        CaseMode::Title => return title(value),
        CaseMode::UpperSimple => UPPER_SIMPLE,
        CaseMode::LowerSimple => LOWER_SIMPLE,
        CaseMode::Fold => FOLD,
        CaseMode::FoldSimple => FOLD_SIMPLE,
        CaseMode::TitleSimple => {
            let mut output = String::with_capacity(value.len());
            let mut previous_is_cased = false;
            for character in value.chars() {
                let table = if previous_is_cased { LOWER_SIMPLE } else { TITLE_SIMPLE };
                mapped(&mut output, character, table);
                if !in_ranges(character, TITLE_KEEP) {
                    previous_is_cased = in_ranges(character, TITLE_SET);
                }
            }
            return output;
        }
    };

    let mut output = String::with_capacity(value.len());
    for character in value.chars() {
        mapped(&mut output, character, table);
    }
    output
}

/// Capitalizes words as in Laravel's `Str::ucwords($string)`.
/// Only lowercase letters at the start or after a default ASCII separator are uppercased.
///
/// ```
/// use laravel_rust_format_core::str::ucwords;
/// assert_eq!(ucwords("ß élan\u{a0}suite"), "SS Élan\u{a0}suite");
/// ```
pub fn ucwords(value: &str) -> String {
    capitalize_words(value, " \t\r\n\x0c\x0b")
}

/// Capitalizes words as in Laravel's `Str::ucwords($string, $separators)`.
/// The separators are individual Unicode scalars. An empty set yields PHP's regex failure (`None`).
///
/// ```
/// use laravel_rust_format_core::str::ucwords_with;
/// assert_eq!(ucwords_with("α—β γ", "—").as_deref(), Some("Α—Β γ"));
/// assert_eq!(ucwords_with("α", ""), None);
/// ```
pub fn ucwords_with(value: &str, separators: &str) -> Option<String> {
    (!separators.is_empty()).then(|| capitalize_words(value, separators))
}

fn capitalize_words(value: &str, separators: &str) -> String {
    let mut boundary = true;
    let mut output = String::with_capacity(value.len());
    for (offset, character) in value.char_indices() {
        if boundary && in_ranges(character, LOWERCASE_LETTER) {
            output.push_str(&upper(&value[offset..offset + character.len_utf8()]));
            boundary = false;
        } else {
            output.push(character);
            boundary = separators.contains(character);
        }
    }
    output
}

/// Returns each whitespace-delimited word's first scalar as in Laravel's `Str::initials($value)`.
///
/// ```
/// use laravel_rust_format_core::str::initials;
/// assert_eq!(initials("élan\u{a0}ßeta 🐦bird"), "éß🐦");
/// ```
pub fn initials(value: &str) -> String {
    initials_with(value, false)
}

/// Returns initials as in Laravel's `Str::initials($value, $capitalize)`.
/// Capitalization uses the full uppercase mapping, so one initial may expand.
///
/// ```
/// use laravel_rust_format_core::str::initials_with;
/// assert_eq!(initials_with("élan ßeta", true), "ÉSS");
/// ```
pub fn initials_with(value: &str, capitalize: bool) -> String {
    let initials: String = value
        .split(regex_space)
        .filter_map(|word| word.chars().next())
        .collect();
    if capitalize { upper(&initials) } else { initials }
}

fn minor_word(word: &str) -> bool {
    matches!(
        word,
        "and"
            | "as"
            | "but"
            | "for"
            | "if"
            | "nor"
            | "or"
            | "so"
            | "yet"
            | "a"
            | "an"
            | "the"
            | "at"
            | "by"
            | "in"
            | "of"
            | "off"
            | "on"
            | "per"
            | "to"
            | "up"
            | "via"
            | "et"
            | "ou"
            | "un"
            | "une"
            | "la"
            | "le"
            | "les"
            | "de"
            | "du"
            | "des"
            | "par"
            | "à"
    )
}

fn append_apa_word(output: &mut String, word: &str, force: bool) {
    if !force && minor_word(word) {
        output.push_str(word);
    } else if let Some(first) = word.chars().next() {
        let (initial, tail) = word.split_at(first.len_utf8());
        output.push_str(&upper(initial));
        output.push_str(tail);
    }
}

/// Applies Laravel's `Str::apa($value)` title case, including its French minor words.
/// A hyphenated word applies the minor-word rule to each part, even at the start of the title.
///
/// ```
/// use laravel_rust_format_core::str::apa;
/// assert_eq!(apa("the rise of AI: an up-to-date guide"), "The Rise of Ai: An up-to-Date Guide");
/// ```
pub fn apa(value: &str) -> String {
    if value.trim_matches([' ', '\n', '\r', '\t', '\x0b', '\0']).is_empty() {
        return value.into();
    }
    let mut output = String::with_capacity(value.len());
    for word in value.split(regex_space).filter(|word| !word.is_empty()) {
        let capitalize = output.is_empty() || output.ends_with(['.', '!', '?', ':', '—', ',']);
        if !output.is_empty() {
            output.push(' ');
        }
        let word = lower(word);
        if word.contains('-') {
            for (position, part) in word.split('-').enumerate() {
                if position != 0 {
                    output.push('-');
                }
                append_apa_word(&mut output, part, false);
            }
        } else {
            append_apa_word(&mut output, &word, capitalize);
        }
    }
    output
}
