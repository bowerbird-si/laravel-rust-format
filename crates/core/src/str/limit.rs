//! Truncation for Laravel 13's Illuminate\Support\Str.
//!
//! Behavioral reference: illuminate/support v13.39.0, Str.php (MIT).
//!
//! | PHP | Rust |
//! | --- | --- |
//! | Str::limit | [limit], [limit_with], [Limit] |
//! | Str::words | [words], [words_with] |

use super::case::{WIDE, in_ranges, regex_space};

const DEFAULT_END: &str = "...";

/// Truncates with PHP Laravel's Str::limit defaults, using mbstring display width.
/// Wide and fullwidth Unicode scalars count as two. All others count as one, including
/// controls, combining marks, and joiners. Laravel for Rust's own Str::limit counts
/// characters, so a limit of 2 on "東京" keeps both characters there.
///
/// ~~~
/// use laravel_rust_format_core::str::limit;
/// assert_eq!(limit("東京は素晴らしい都市です", 6), "東京は...");
/// assert_eq!(limit("東京", 2), "東...");
/// assert_eq!(limit("Lisbon is great ", 10), "Lisbon is...");
/// ~~~
pub fn limit(value: &str, limit: usize) -> String {
    Limit::new(limit).apply(value)
}

/// Truncates by display width like PHP Laravel's Str::limit with a custom ending.
/// The ending is appended outside the width budget.
///
/// ~~~
/// use laravel_rust_format_core::str::limit_with;
/// assert_eq!(limit_with("東京は", 4, "…"), "東京…");
/// ~~~
pub fn limit_with(value: &str, limit: usize, end: &str) -> String {
    Limit::new(limit).end(end).apply(value)
}

/// Options for PHP Laravel's Str::limit, including its preserveWords argument.
///
/// ~~~
/// use laravel_rust_format_core::str::Limit;
/// assert_eq!(Limit::new(8).end("…").preserve_words().apply("<b>Visit Lisbon</b>"), "Visit…");
/// ~~~
#[derive(Debug, Clone, Copy)]
pub struct Limit<'a> {
    width: usize,
    end: &'a str,
    preserve_words: bool,
}

impl<'a> Limit<'a> {
    /// Sets the display-width budget for Str::limit with the default ending.
    ///
    /// ~~~
    /// use laravel_rust_format_core::str::Limit;
    /// assert_eq!(Limit::new(2).apply("京都"), "京...");
    /// ~~~
    pub fn new(limit: usize) -> Self {
        Self {
            width: limit,
            end: DEFAULT_END,
            preserve_words: false,
        }
    }

    /// Sets the text appended by Str::limit after truncation.
    ///
    /// ~~~
    /// use laravel_rust_format_core::str::Limit;
    /// assert_eq!(Limit::new(3).end("").apply("Kyoto"), "Kyo");
    /// ~~~
    #[must_use]
    pub fn end(mut self, end: &'a str) -> Self {
        self.end = end;
        self
    }

    /// Enables Str::limit's preserveWords mode. On truncation, Laravel strips tags,
    /// collapses CR/LF runs, and tries to stop at a word boundary. If the prefix
    /// contains no eligible boundary, it can still end within a word.
    ///
    /// ~~~
    /// use laravel_rust_format_core::str::Limit;
    /// assert_eq!(Limit::new(8).preserve_words().apply("Visit Lisbon"), "Visit...");
    /// ~~~
    #[must_use]
    pub fn preserve_words(mut self) -> Self {
        self.preserve_words = true;
        self
    }

    /// Applies Str::limit with the selected arguments. A fitting input is returned verbatim.
    ///
    /// ~~~
    /// use laravel_rust_format_core::str::Limit;
    /// assert_eq!(Limit::new(9).preserve_words().apply("<b>hi</b>"), "<b>hi</b>");
    /// ~~~
    pub fn apply(self, value: &str) -> String {
        let prefix = width_prefix(value, self.width);
        if prefix.len() == value.len() {
            return value.to_owned();
        }

        if !self.preserve_words {
            return with_end(prefix, self.end);
        }

        let cleaned = strip_tags_and_collapse_lines(value);
        let cleaned = cleaned.trim_matches(php_trim);
        let prefix = width_prefix(cleaned, self.width).trim_end_matches(php_trim);

        // Laravel checks the character at the original numeric limit rather than
        // the first excluded character by display width.
        let prefix = if cleaned.chars().nth(self.width) == Some(' ') {
            prefix
        } else {
            prefix.rsplit_once(ascii_space).map_or(prefix, |(left, _)| left)
        };
        format!("{prefix}{}", self.end)
    }
}

/// Keeps up to the requested word count, like PHP Laravel's Str::words.
/// Whitespace delimits words. Punctuation inside a token stays with that token.
///
/// ~~~
/// use laravel_rust_format_core::str::words;
/// assert_eq!(words("one, two three", 2), "one, two...");
/// ~~~
pub fn words(value: &str, words: usize) -> String {
    words_with(value, words, DEFAULT_END)
}

/// Keeps up to the requested word count, like PHP Laravel's Str::words with a custom ending.
/// A zero count leaves the value intact, as does a count above PCRE's quantifier limit of 65,535.
///
/// ~~~
/// use laravel_rust_format_core::str::words_with;
/// assert_eq!(words_with("Visit Lisbon soon", 2, "…"), "Visit Lisbon…");
/// assert_eq!(words_with("Visit Lisbon soon", 0, "…"), "Visit Lisbon soon");
/// ~~~
pub fn words_with(value: &str, words: usize, end: &str) -> String {
    if u16::try_from(words).is_err() || words == 0 {
        return value.to_owned();
    }

    let cut = value
        .char_indices()
        .scan(true, |previous_is_space, (index, c)| {
            let is_space = regex_space(c);
            let at_word_start = *previous_is_space && !is_space;
            *previous_is_space = is_space;
            Some((index, at_word_start))
        })
        .filter(|&(_, start)| start)
        .nth(words);
    match cut {
        Some((index, _)) => with_end(&value[..index], end),
        None => value.to_owned(),
    }
}

fn width_prefix(value: &str, mut width: usize) -> &str {
    for (index, character) in value.char_indices() {
        let columns = 1 + usize::from(in_ranges(character, WIDE));
        let Some(remaining) = width.checked_sub(columns) else {
            return &value[..index];
        };
        width = remaining;
    }
    value
}

fn with_end(value: &str, end: &str) -> String {
    let value = value.trim_end_matches(php_trim);
    format!("{value}{end}")
}

fn php_trim(character: char) -> bool {
    matches!(character, '\0' | '\t' | '\n' | '\x0b' | '\r' | ' ')
}

fn ascii_space(character: char) -> bool {
    matches!(character, '\t'..='\r' | ' ')
}

// PHP strip_tags recognizes raw angle brackets, including quoted attribute values,
// comments, and processing instructions. It also removes NULs from the text.
fn strip_tags_and_collapse_lines(value: &str) -> String {
    let mut output = String::with_capacity(value.len());
    let mut cursor = 0;
    let mut in_line_break = false;
    let mut open_brackets = 0;
    let mut xml = false;
    let bytes = value.as_bytes();
    while cursor < bytes.len() {
        match bytes[cursor] {
            b'<' if !next_is_space(bytes, cursor) => {
                cursor = tag_end(bytes, cursor, &mut open_brackets, &mut xml);
            }
            b'>' if open_brackets != 0 => {
                open_brackets -= 1;
                cursor += 1;
            }
            0 => cursor += 1,
            b'\r' | b'\n' => {
                if !in_line_break {
                    output.push(' ');
                }
                in_line_break = true;
                cursor += 1;
            }
            _ => {
                let character = value[cursor..].chars().next().expect("text at cursor");
                output.push(character);
                in_line_break = false;
                cursor += character.len_utf8();
            }
        }
    }
    output
}

fn next_is_space(bytes: &[u8], index: usize) -> bool {
    matches!(bytes.get(index + 1), Some(b'\t'..=b'\r' | b' '))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Markup {
    Tag,
    Declaration,
    Instruction,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Quote {
    None,
    Single,
    Double,
    DoubleWithApostrophe,
    ClosedDoubleWithApostrophe,
}

impl Quote {
    fn transition(self, delimiter: u8, markup: Markup) -> Self {
        match (self, delimiter) {
            (Self::None, b'\'') => Self::Single,
            (Self::None, b'"') => Self::Double,
            (Self::Single, b'\'') | (Self::Double, b'"') => Self::None,
            // Unlike attributes, processing instructions track an apostrophe
            // inside double quotes when deciding whether ?> ends the block.
            (Self::Double, b'\'') if markup == Markup::Instruction => Self::DoubleWithApostrophe,
            (Self::DoubleWithApostrophe, b'"') => Self::ClosedDoubleWithApostrophe,
            (Self::ClosedDoubleWithApostrophe, b'"') => Self::DoubleWithApostrophe,
            (Self::ClosedDoubleWithApostrophe, b'\'') => Self::Single,
            _ => self,
        }
    }
}

fn tag_end(bytes: &[u8], start: usize, open_brackets: &mut usize, in_xml: &mut bool) -> usize {
    let mut markup = Markup::Tag;
    let mut parentheses = 0_i64;
    let mut quote = Quote::None;

    for index in start + 1..bytes.len() {
        let byte = bytes[index];
        let previous = bytes[index - 1];
        match byte {
            b'\'' | b'"' if markup == Markup::Tag || previous != b'\\' => {
                quote = quote.transition(byte, markup);
            }
            b'<' if markup == Markup::Tag && quote == Quote::None && !next_is_space(bytes, index) => {
                *open_brackets += 1;
            }
            b'?' if markup != Markup::Declaration && previous == b'<' => {
                // A leading XML declaration follows processing-instruction rules.
                let xml = index > 1
                    && bytes
                        .get(index + 1..index + 4)
                        .is_some_and(|s| s.eq_ignore_ascii_case(b"xml"));
                if xml {
                    *in_xml = true;
                    markup = Markup::Tag;
                } else {
                    markup = Markup::Instruction;
                }
            }
            b'!' if markup == Markup::Tag && previous == b'<' => {
                markup = Markup::Declaration;
            }
            b'-' if markup == Markup::Declaration && previous == b'!' && bytes.get(index + 1) == Some(&b'-') => {
                if quote != Quote::None {
                    return bytes.len();
                }
                return bytes[index..]
                    .windows(3)
                    .position(|part| part == b"-->")
                    .map_or(bytes.len(), |offset| index + offset + 3);
            }
            b'd' | b'D' if markup == Markup::Declaration => {
                if bytes
                    .get(index..index + 7)
                    .is_some_and(|s| s.eq_ignore_ascii_case(b"doctype"))
                {
                    markup = Markup::Tag;
                }
            }
            b'(' if markup == Markup::Instruction && quote == Quote::None => parentheses += 1,
            b')' if markup == Markup::Instruction && quote == Quote::None => parentheses -= 1,
            b'>' if *open_brackets != 0 => *open_brackets -= 1,
            b'>' if *in_xml && markup == Markup::Tag && previous == b'-' => {}
            b'>' if quote == Quote::None && markup != Markup::Instruction => {
                if markup == Markup::Tag {
                    *in_xml = false;
                }
                return index + 1;
            }
            b'>' if markup == Markup::Instruction && previous == b'?' && quote == Quote::None && parentheses == 0 => {
                return index + 1;
            }
            _ => {}
        }
    }

    bytes.len()
}
