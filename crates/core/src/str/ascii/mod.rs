//! Laravel's ASCII conversion and URL slugs.
//!
//! | PHP | Rust |
//! | --- | --- |
//! | `Str::ascii($value)` | [`ascii`] |
//! | `Str::ascii($value, $language)` | [`ascii_with`] |
//! | `Str::slug($title)` | [`slug`] |
//! | `Str::slug($title, $separator)` | [`slug_with`] |
//! | `Str::slug($title, $separator, $language, $dictionary)` | [`Slug`] |
//!
//! Laravel for Rust's own slug helper keeps accents (`café`). Laravel PHP's default
//! slug transliterates them (`cafe`) and drops unmapped CJK characters in English.

mod tables;

const DEFAULT_DICTIONARY: &[(&str, &str)] = &[("@", "at")];

/// Laravel's `Str::ascii($value)`, using English and the Portable ASCII maps.
///
/// Case is preserved. Unmapped characters, including CJK ideographs, are dropped.
///
/// ```
/// use laravel_rust_format_core::str::ascii;
///
/// assert_eq!(ascii("Ünïcödé Straße"), "Unicode Strasse");
/// assert_eq!(ascii("Привет мир 你好"), "Privet mir ");
/// ```
pub fn ascii(value: &str) -> String {
    ascii_with(value, "en")
}

/// Laravel's `Str::ascii($value, $language)`, with language-specific replacements.
///
/// Language codes are case insensitive. Codes without a language map use Portable
/// ASCII's additional transliteration banks, which include CJK mappings.
///
/// ```
/// use laravel_rust_format_core::str::ascii_with;
///
/// assert_eq!(ascii_with("Ärger", "DE-DE"), "Aerger");
/// assert_eq!(ascii_with("你好", "zh"), "Ni Hao ");
/// ```
pub fn ascii_with(value: &str, language: &str) -> String {
    if value.bytes().all(is_printable) {
        return value.to_owned();
    }

    let mapped = if value.is_ascii() && value.len() > 64 {
        value.to_owned()
    } else {
        let language = normalize_language(language);
        let known = language_map(&language).is_some();
        let overrides = language_map(&normalize_language(&language)).unwrap_or_default();
        let mapped = if value.is_ascii() {
            value.to_owned()
        } else {
            replace_ascii(value, overrides)
        };
        if known { mapped } else { fallback_transliterate(&mapped) }
    };

    let mut ascii = String::with_capacity(mapped.len());
    let mut bytes = mapped.bytes().peekable();
    while let Some(byte) = bytes.next() {
        match byte {
            b'\r' => {
                if bytes.peek() == Some(&b'\n') {
                    bytes.next();
                }
                ascii.push(' ');
            }
            b'\n' | b'\t' => ascii.push(' '),
            b'\x10' | b'\x13' | b' '..=b'~' => ascii.push(char::from(byte)),
            _ => {}
        }
    }
    ascii
}

fn is_printable(byte: u8) -> bool {
    matches!(byte, b' '..=b'~')
}

fn is_printable_char(character: char) -> bool {
    character.is_ascii() && is_printable(character as u8)
}

fn normalize_language(language: &str) -> String {
    // Match Portable ASCII's unanchored ([a-z]+)_\1, with a greedy first group.
    let normalized = language.to_ascii_lowercase().replace('-', "_");
    let mut rest = normalized.as_str();
    let mut language = String::with_capacity(rest.len());
    while !rest.is_empty() {
        let letters = rest.bytes().take_while(u8::is_ascii_lowercase).count();
        if letters == 0 {
            let Some(character) = rest.chars().next() else { break };
            language.push(character);
            rest = &rest[character.len_utf8()..];
            continue;
        }

        let (run, after) = rest.split_at(letters);
        language.push_str(run);
        if let Some(next) = after.strip_prefix('_')
            && let Some(suffix) =
                (0..run.len()).find_map(|start| next.starts_with(&run[start..]).then_some(&run[start..]))
        {
            rest = &next[suffix.len()..];
        } else {
            rest = after;
        }
    }

    language
}

type Replacements = [(&'static str, &'static str)];

fn language_map(language: &str) -> Option<&'static Replacements> {
    let index = tables::LANGUAGES
        .binary_search_by_key(&language, |&(code, _, _)| code)
        .ok()?;
    let (_, start, end) = tables::LANGUAGES[index];
    Some(&tables::OVERRIDES[start..end])
}

fn lookup(map: &Replacements, key: &str) -> Option<&'static str> {
    let index = map.binary_search_by_key(&key, |&(original, _)| original).ok()?;
    Some(map[index].1)
}

fn replace_ascii(value: &str, overrides: &Replacements) -> String {
    let full_map = value.len() > 64
        || (value
            .chars()
            .filter(|&character| !is_printable_char(character))
            .take(2)
            .count()
            >= 2
            && value
                .chars()
                .zip(value.chars().skip(1))
                .any(|(first, second)| first.is_ascii_alphabetic() && matches!(second, '\u{0300}'..='\u{036f}')));

    // The short path only considers multi-character keys made of non-printable-ASCII
    // characters, unless a Latin letter followed by a combining mark enables the full map.
    let mut rest = value;
    let mut mapped = String::with_capacity(value.len());
    while let Some(first) = rest.chars().next() {
        let mut replacement = None;
        if full_map || !is_printable_char(first) {
            for (start, character) in rest.char_indices().take(tables::MAX_KEY_CHARS) {
                if !full_map && is_printable_char(character) {
                    break;
                }
                let end = start + character.len_utf8();
                let key = &rest[..end];
                if let Some(value) = lookup(overrides, key).or_else(|| lookup(tables::GLOBAL, key)) {
                    replacement = Some((end, value));
                }
            }
        }
        if let Some((end, text)) = replacement {
            mapped.push_str(text);
            rest = &rest[end..];
        } else {
            mapped.push(first);
            rest = &rest[first.len_utf8()..];
        }
    }
    mapped
}

fn fallback_transliterate(value: &str) -> String {
    if value
        .bytes()
        .all(|byte| matches!(byte, b'\t' | b'\n' | b'\r' | b'\x10' | b'\x13') || is_printable(byte))
    {
        return value.to_owned();
    }

    // The main map already applied Portable ASCII's whitespace and Word punctuation
    // replacements. The fallback's cleaning step also removes bidi and non-basic ASCII controls.
    let mut mapped = String::with_capacity(value.len());
    for character in value.chars() {
        match character {
            '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' => {}
            '\t' | '\n' | '\r' | ' '..='~' => mapped.push(character),
            other if other.is_ascii() => {}
            other => {
                if let Some(replacement) = fallback_character(other) {
                    mapped.push_str(replacement);
                } else {
                    mapped.push(other);
                }
            }
        }
    }
    mapped
}

fn fallback_character(character: char) -> Option<&'static str> {
    let code = u32::from(character);
    let bank = tables::BANK_IDS.binary_search(&((code >> 8) as u16)).ok()?;
    let index = usize::from(tables::BANK_ENTRIES[bank * 256 + (code as usize & 255)]);
    if index == 0 {
        return None;
    }
    let span = tables::FALLBACK_SPANS[index] as usize;
    let start = span >> 8;
    Some(&tables::FALLBACK_TEXT[start..start + (span & 255)])
}

/// Laravel's `Str::slug($title)`, with `-`, English transliteration and `@` → `at`.
///
/// Laravel for Rust's slug helper keeps accents. Laravel PHP transliterates them and
/// drops unmapped CJK ideographs with the default English language.
///
/// ```
/// use laravel_rust_format_core::str::slug;
///
/// assert_eq!(slug("Café Mañana & Co."), "cafe-manana-co");
/// assert_eq!(slug("info@example"), "info-at-example");
/// assert_eq!(slug("北京"), "");
/// ```
pub fn slug(title: &str) -> String {
    Slug::new().apply(title)
}

/// Laravel's `Str::slug($title, $separator)`, keeping English and the default dictionary.
///
/// Laravel interprets each character in a multi-character separator as a separator
/// character, then replaces each run with the full separator.
///
/// ```
/// use laravel_rust_format_core::str::slug_with;
///
/// assert_eq!(slug_with("São Tomé and Príncipe", "_"), "sao_tome_and_principe");
/// assert_eq!(slug_with("  one::two — three  ", "::"), "one::two::three");
/// ```
pub fn slug_with(title: &str, separator: &str) -> String {
    Slug::new().separator(separator).apply(title)
}

/// Options for Laravel's `Str::slug($title, $separator, $language, $dictionary)`.
///
/// The defaults are `-`, English transliteration, and `@` → `at`.
///
/// ```
/// use laravel_rust_format_core::str::Slug;
///
/// let slugger = Slug::new().separator("_").language(None).dictionary([("&", "and")]);
/// assert_eq!(slugger.apply("Café & 北京"), "café_and_北京");
/// ```
#[derive(Clone, Debug)]
pub struct Slug<'a> {
    separator: &'a str,
    language: Option<&'a str>,
    dictionary: Option<Vec<(&'a str, &'a str)>>,
}

impl<'a> Slug<'a> {
    /// Start with the defaults of Laravel's `Str::slug($title)`.
    ///
    /// ```
    /// use laravel_rust_format_core::str::Slug;
    ///
    /// assert_eq!(Slug::new().apply("Tromsø"), "tromso");
    /// ```
    pub const fn new() -> Self {
        Self {
            separator: "-",
            language: Some("en"),
            dictionary: None,
        }
    }

    /// Set the `$separator` argument of Laravel's `Str::slug`.
    ///
    /// ```
    /// use laravel_rust_format_core::str::Slug;
    ///
    /// assert_eq!(Slug::new().separator("_").apply("a--b @ c"), "a_b_at_c");
    /// ```
    #[must_use]
    pub const fn separator(mut self, separator: &'a str) -> Self {
        self.separator = separator;
        self
    }

    /// Set the `$language` argument of Laravel's `Str::slug`.
    ///
    /// `None`, `Some("")`, and `Some("0")` skip transliteration, following PHP's truthiness.
    ///
    /// ```
    /// use laravel_rust_format_core::str::Slug;
    ///
    /// assert_eq!(Slug::new().language(Some("de")).apply("Ärger"), "aerger");
    /// assert_eq!(Slug::new().language(None).apply("CAFÉ"), "café");
    /// ```
    #[must_use]
    pub const fn language(mut self, language: Option<&'a str>) -> Self {
        self.language = language;
        self
    }

    /// Set the entire `$dictionary` argument of Laravel's `Str::slug`.
    ///
    /// Each match is case sensitive and is replaced in insertion order. Each replacement
    /// is surrounded by the separator before the next dictionary entry is applied.
    ///
    /// ```
    /// use laravel_rust_format_core::str::Slug;
    ///
    /// assert_eq!(Slug::new().dictionary([("&", "and")]).apply("tea & coffee @ home"), "tea-and-coffee-home");
    /// ```
    #[must_use]
    pub fn dictionary(mut self, dictionary: impl IntoIterator<Item = (&'a str, &'a str)>) -> Self {
        let mut entries: Vec<(&str, &str)> = Vec::new();
        for (from, to) in dictionary {
            if let Some((_, existing)) = entries.iter_mut().find(|(key, _)| *key == from) {
                *existing = to;
            } else {
                entries.push((from, to));
            }
        }
        self.dictionary = Some(entries);
        self
    }

    /// Run Laravel's `Str::slug` with these options.
    ///
    /// PHP trims separator bytes from both ends of the result. If a custom separator
    /// splits a UTF-8 character at an edge, Rust represents the invalid bytes with `�`.
    ///
    /// ```
    /// use laravel_rust_format_core::str::Slug;
    ///
    /// assert_eq!(Slug::new().separator("::").apply("--Straße :: Office--"), "strasse::office");
    /// ```
    pub fn apply(&self, title: &str) -> String {
        if self.dictionary.is_none() && matches!(self.separator, "-" | "_") && title.is_ascii() {
            let transliterate = self.language.is_some_and(|language| !matches!(language, "" | "0"));
            return ascii_slug(title, self.separator, transliterate);
        }
        let title = match self.language {
            Some(language) if !matches!(language, "" | "0") => ascii_with(title, language),
            _ => title.to_owned(),
        };

        let separator = self.separator;
        let flip = if separator == "-" { '_' } else { '-' };
        let mut title = replace_runs(&title, |character| character == flip, separator);
        for &(from, to) in self.dictionary.as_deref().unwrap_or(DEFAULT_DICTIONARY) {
            if !from.is_empty() {
                title = title.replace(from, &format!("{separator}{to}{separator}"));
            }
        }

        let is_separator = |character| separator.contains(character) || in_ranges(character, tables::WHITESPACE);
        let mut title = super::lower(&title);
        title.retain(|character| is_separator(character) || in_ranges(character, tables::LETTERS_AND_NUMBERS));
        let title = replace_runs(&title, is_separator, separator);
        trim_separator(&title, separator)
    }
}

fn ascii_slug(title: &str, separator: &str, transliterate: bool) -> String {
    let mut output = String::with_capacity(title.len());
    let mut needs_separator = false;
    for byte in title.bytes() {
        match byte {
            b'@' => {
                if !output.is_empty() {
                    output.push_str(separator);
                }
                output.push_str("at");
                needs_separator = true;
            }
            b'-' | b'_' | b' ' | b'\t' | b'\n' | b'\r' => needs_separator = true,
            0x0b | 0x0c if !transliterate => needs_separator = true,
            byte if byte.is_ascii_alphanumeric() => {
                if needs_separator && !output.is_empty() {
                    output.push_str(separator);
                }
                output.push(char::from(byte.to_ascii_lowercase()));
                needs_separator = false;
            }
            _ => {}
        }
    }
    output
}

impl Default for Slug<'_> {
    /// The defaults of Laravel's `Str::slug($title)`.
    ///
    /// ```
    /// use laravel_rust_format_core::str::Slug;
    ///
    /// assert_eq!(Slug::default().apply("Home & Office"), "home-office");
    /// ```
    fn default() -> Self {
        Self::new()
    }
}

fn in_ranges(character: char, ranges: &[(u32, u32)]) -> bool {
    let code = u32::from(character);
    let index = ranges.partition_point(|&(_, end)| end < code);
    ranges.get(index).is_some_and(|&(start, _)| start <= code)
}

fn replace_runs(value: &str, is_match: impl Fn(char) -> bool, separator: &str) -> String {
    let mut output = String::with_capacity(value.len());
    let mut run_start = None;
    for (index, character) in value.char_indices() {
        if is_match(character) {
            run_start.get_or_insert(index);
        } else {
            if let Some(start) = run_start.take() {
                push_separator(&mut output, separator, &value[start..index]);
            }
            output.push(character);
        }
    }
    if let Some(start) = run_start {
        push_separator(&mut output, separator, &value[start..]);
    }
    output
}

fn push_separator(output: &mut String, mut separator: &str, matched: &str) {
    // Both preg_replace patterns have a group zero (the matched run) and no captures.
    while let Some(index) = separator.find(['$', '\\']) {
        output.push_str(&separator[..index]);
        let introducer = separator.as_bytes()[index];
        separator = &separator[index + 1..];
        if introducer == b'\\' && separator.starts_with(['\\', '$']) {
            output.push(char::from(separator.as_bytes()[0]));
            separator = &separator[1..];
            continue;
        }

        let delimited = introducer == b'$' && separator.starts_with('{');
        let digits = if delimited { &separator[1..] } else { separator };
        let digit_count = digits.bytes().take(2).take_while(u8::is_ascii_digit).count();
        let closes = !delimited || digits.as_bytes().get(digit_count) == Some(&b'}');
        if digit_count != 0 && closes {
            if digits.as_bytes()[..digit_count].iter().all(|&digit| digit == b'0') {
                output.push_str(matched);
            }
            separator = &digits[digit_count + usize::from(delimited)..];
        } else {
            output.push(char::from(introducer));
        }
    }
    output.push_str(separator);
}

fn trim_separator(value: &str, separator: &str) -> String {
    let mut mask = [false; 256];
    let mut bytes = separator.as_bytes();
    while let [first, rest @ ..] = bytes {
        if let [b'.', b'.', last, tail @ ..] = rest
            && first <= last
        {
            mask[usize::from(*first)..=usize::from(*last)].fill(true);
            bytes = tail;
        } else {
            mask[usize::from(*first)] = true;
            bytes = rest;
        }
    }

    let bytes = value.as_bytes();
    let is_kept = |&byte: &u8| !mask[usize::from(byte)];
    let Some(start) = bytes.iter().position(is_kept) else {
        return String::new();
    };
    let end = bytes.iter().rposition(is_kept).map_or(start, |end| end + 1);
    String::from_utf8_lossy(&bytes[start..end]).into_owned()
}
