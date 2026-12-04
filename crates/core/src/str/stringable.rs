//! Laravel 13.39.0 `Illuminate\Support\Stringable` (MIT).
//!
//! | Laravel call | Rust |
//! | --- | --- |
//! | `Str::of($text)`, `str($text)` | [`of(text)`](of) |
//! | `$string->trim()->lower()->slug()` | `of(text).trim().lower().slug()` |
//! | `$string->toString()`, `$string->value()`, `(string) $string` | `into_string()`, `as_str()`, `Display` |
//! | `$string->scan($format)` | `of(text).scan(format)?` |
//! | `$string->split($pattern, $limit, $flags)` | `of(text).split_with(pattern, SplitOptions::new(limit, flags))?` |
//! | `$string->split(2)` | `of(text).split_chars(2)?` |

use std::{borrow::Cow, fmt};

use super::{self as str, Limit, Pattern, Patterns, Replacements, Slug, SplitOptions, SplitPart};
use crate::{
    Error, PhpNumber, Result,
    php::{self, AsPhpValue, PhpValue},
    value::{php_numeric_whitespace, radix_prefix, signed_magnitude},
};

/// Laravel's fluent `Illuminate\Support\Stringable` for UTF-8 text.
///
/// Transformations consume the wrapper and return it for chaining. Slicing methods keep
/// borrowed input borrowed and can reuse the allocation for owned input. Predicates
/// and collection methods borrow the wrapper, and fallible methods return [`Result`].
///
/// | Laravel method omitted | Rust alternative or reason |
/// | --- | --- |
/// | `basename`, `dirname`, `classBasename` | No matching package helper for PHP path or class names |
/// | `toHtmlString` | HTML trust is a renderer concern |
/// | `hash`, `encrypt`, `decrypt` | No framework cryptography integration in the core |
/// | `dump`, `dd` | Use Rust's `dbg!` or application diagnostics |
/// | `tap` | Borrow with `as_str()` and call a side-effecting function directly |
/// | `toDate` | Use [`crate::carbon`] with explicit parsing and time-zone policy |
/// | `toUri` | No URI helper in the core |
/// | `jsonSerialize` | Use `as_str()` and the application's serializer |
/// | `offsetExists`, `offsetGet` | Use `char_at` for scalar indexes or `as_str().as_bytes().get()` for PHP byte indexes |
/// | `offsetSet`, `offsetUnset` | PHP mutable byte indexing has no fluent UTF-8 equivalent |
/// | `__get` | Use explicit Rust method calls |
/// | `macro`, `mixin`, `hasMacro`, `flushMacros`, `__call`, `__callStatic` | PHP's runtime method registry has no static Rust equivalent |
///
/// ```
/// use laravel_rust_format_core::str::of;
/// assert_eq!(of("  Café Guide ").trim().slug().append(&[".html"]).into_string(), "cafe-guide.html");
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct Stringable<'a>(Cow<'a, str>);

/// Wraps Laravel's `Str::of($value)` or `str($value)` for a Rust string.
/// Borrowed strings, owned strings and [`Cow`] convert without copying.
///
/// ```
/// use laravel_rust_format_core::str::of;
/// use std::borrow::Cow;
/// assert_eq!(of("café").upper().as_str(), "CAFÉ");
/// assert_eq!(of(String::from("a")).into_string(), "a");
/// assert_eq!(of(Cow::Borrowed("b")).as_str(), "b");
/// ```
pub fn of<'a>(value: impl Into<Cow<'a, str>>) -> Stringable<'a> {
    Stringable(value.into())
}

impl<'a> From<&'a str> for Stringable<'a> {
    fn from(value: &'a str) -> Self {
        of(value)
    }
}

impl<'a> From<String> for Stringable<'a> {
    fn from(value: String) -> Self {
        of(value)
    }
}

impl<'a> From<Cow<'a, str>> for Stringable<'a> {
    fn from(value: Cow<'a, str>) -> Self {
        of(value)
    }
}

impl<'a> From<Stringable<'a>> for Cow<'a, str> {
    fn from(value: Stringable<'a>) -> Self {
        value.0
    }
}

impl From<Stringable<'_>> for String {
    fn from(value: Stringable<'_>) -> Self {
        value.into_string()
    }
}

impl AsRef<str> for Stringable<'_> {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl fmt::Display for Stringable<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

macro_rules! example {
    ($laravel:literal, $expression:literal, $expected:literal) => {
        concat!(
            "Laravel's `Stringable::",
            $laravel,
            "`.\n\n",
            "```\nuse laravel_rust_format_core::str::of;\nassert_eq!(",
            $expression,
            ", ",
            $expected,
            ");\n```"
        )
    };
}

macro_rules! fluent {
    ($name:ident ($($arg:ident: $ty:ty),*) => $laravel:literal, $expression:literal, $expected:literal) => {
        #[doc = example!($laravel, $expression, $expected)]
        pub fn $name(self, $($arg: $ty),*) -> Self {
            of(str::$name(self.as_str(), $($arg),*))
        }
    };
}

macro_rules! slice {
    ($name:ident ($($arg:ident: $ty:ty),*) => $laravel:literal, $expression:literal, $expected:literal) => {
        #[doc = example!($laravel, $expression, $expected)]
        pub fn $name(self, $($arg: $ty),*) -> Self {
            self.select(|value| str::$name(value, $($arg),*))
        }
    };
}

macro_rules! fallible {
    ($name:ident ($($arg:ident: $ty:ty),*) => $laravel:literal, $expression:literal, $expected:literal) => {
        #[doc = example!($laravel, $expression, $expected)]
        pub fn $name(self, $($arg: $ty),*) -> Result<Self> {
            str::$name(self.as_str(), $($arg),*).map(of)
        }
    };
}

macro_rules! query {
    ($name:ident ($($arg:ident: $ty:ty),*) -> $ret:ty => $laravel:literal, $expression:literal, $expected:literal) => {
        #[doc = example!($laravel, $expression, $expected)]
        pub fn $name(&self, $($arg: $ty),*) -> $ret {
            str::$name(self.as_str(), $($arg),*)
        }
    };
}

macro_rules! replace {
    ($name:ident => $laravel:literal, $expression:literal, $expected:literal) => {
        #[doc = example!($laravel, $expression, $expected)]
        pub fn $name(self, search: &str, replacement: &str) -> Self {
            of(str::$name(search, replacement, self.as_str()))
        }
    };
}

macro_rules! conditional {
    ($name:ident, $predicate:ident ($($arg:ident: $ty:ty),*) => $laravel:literal, $expression:literal, $expected:literal) => {
        #[doc = example!($laravel, $expression, $expected)]
        pub fn $name(self, $($arg: $ty,)* callback: impl FnOnce(Self) -> Self) -> Self {
            let condition = self.$predicate($($arg),*);
            self.when(condition, callback)
        }
    };
}

impl<'a> Stringable<'a> {
    /// Borrows the value returned by Laravel's `Stringable::value()`.
    ///
    /// ```
    /// use laravel_rust_format_core::str::of;
    /// assert_eq!(of("hello").as_str(), "hello");
    /// ```
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Returns Laravel's `Stringable::toString()` as owned text. Moves an owned value out.
    ///
    /// ```
    /// use laravel_rust_format_core::str::of;
    /// assert_eq!(of("très bien").into_string(), String::from("très bien"));
    /// ```
    pub fn into_string(self) -> String {
        self.0.into_owned()
    }

    fn select(self, transform: impl for<'s> FnOnce(&'s str) -> &'s str) -> Self {
        self.try_select(|value| Ok::<_, std::convert::Infallible>(transform(value)))
            .unwrap_or_else(|never| match never {})
    }

    fn try_select<E>(
        self,
        transform: impl for<'s> FnOnce(&'s str) -> std::result::Result<&'s str, E>,
    ) -> std::result::Result<Self, E> {
        match self.0 {
            Cow::Borrowed(value) => transform(value).map(of),
            Cow::Owned(mut value) => {
                let piece = transform(&value)?;
                let len = piece.len();
                // Only substring selectors call this. An empty view may have a static address.
                let start = if len == 0 {
                    0
                } else {
                    piece.as_ptr() as usize - value.as_ptr() as usize
                };
                value.truncate(start + len);
                value.replace_range(..start, "");
                Ok(of(value))
            }
        }
    }

    fn select_bytes(self, transform: impl for<'s> FnOnce(&'s [u8]) -> &'s [u8]) -> Result<Self> {
        self.try_select(|value| checked_text(transform(value.as_bytes())))
    }

    slice!(after(search: &str) => "after", r#"of("a:b").after(":").as_str()"#, r#""b""#);
    slice!(after_last(search: &str) => "afterLast", r#"of("a:b:c").after_last(":").as_str()"#, r#""c""#);
    slice!(before(search: &str) => "before", r#"of("a:b").before(":").as_str()"#, r#""a""#);
    slice!(before_last(search: &str) => "beforeLast", r#"of("a:b:c").before_last(":").as_str()"#, r#""a:b""#);
    slice!(between(from: &str, to: &str) => "between", r#"of("[a][b]").between("[", "]").as_str()"#, r#""a][b""#);
    slice!(between_first(from: &str, to: &str) => "betweenFirst", r#"of("[a][b]").between_first("[", "]").as_str()"#, r#""a""#);
    slice!(chop_start(needle: &str) => "chopStart", r#"of("--a").chop_start("-").as_str()"#, r#""-a""#);
    slice!(chop_start_any(needles: &[&str]) => "chopStart", r#"of("--a").chop_start_any(&["/", "--"]).as_str()"#, r#""a""#);
    slice!(chop_end(needle: &str) => "chopEnd", r#"of("a--").chop_end("-").as_str()"#, r#""a-""#);
    slice!(chop_end_any(needles: &[&str]) => "chopEnd", r#"of("a--").chop_end_any(&["/", "--"]).as_str()"#, r#""a""#);
    slice!(trim() => "trim", r#"of(" a ").trim().as_str()"#, r#""a""#);
    slice!(ltrim() => "ltrim", r#"of(" a ").ltrim().as_str()"#, r#""a ""#);
    slice!(rtrim() => "rtrim", r#"of(" a ").rtrim().as_str()"#, r#"" a""#);
    slice!(take(limit: i64) => "take", r#"of("abé").take(-2).as_str()"#, r#""bé""#);
    slice!(substr(start: i64) => "substr", r#"of("abé").substr(1).as_str()"#, r#""bé""#);
    slice!(substr_with(start: i64, count: Option<i64>) => "substr", r#"of("abé").substr_with(1, Some(1)).as_str()"#, r#""b""#);
    slice!(unwrap(before: &str) => "unwrap", r#"of("*a*").unwrap("*").as_str()"#, r#""a""#);
    slice!(unwrap_with(before: &str, after: &str) => "unwrap", r#"of("(a)").unwrap_with("(", ")").as_str()"#, r#""a""#);

    fluent!(ascii() => "ascii", r#"of("été").ascii().as_str()"#, r#""ete""#);
    fluent!(ascii_with(language: &str) => "ascii", r#"of("ä").ascii_with("de").as_str()"#, r#""ae""#);
    fluent!(apa() => "apa", r#"of("the art of rust").apa().as_str()"#, r#""The Art of Rust""#);
    fluent!(camel() => "camel", r#"of("foo_bar").camel().as_str()"#, r#""fooBar""#);
    fluent!(convert_case() => "convertCase", r#"of("ß").convert_case().as_str()"#, r#""ss""#);
    fluent!(convert_case_with(mode: str::CaseMode) => "convertCase", r#"of("Ab").convert_case_with(laravel_rust_format_core::str::CaseMode::Upper).as_str()"#, r#""AB""#);
    fluent!(counted(count: impl Into<PhpNumber>) => "counted", r#"of("book").counted(2).as_str()"#, r#""2 books""#);
    fluent!(deduplicate() => "deduplicate", r#"of("a   b").deduplicate().as_str()"#, r#""a b""#);
    fluent!(finish(cap: &str) => "finish", r#"of("a//").finish("/").as_str()"#, r#""a/""#);
    fluent!(headline() => "headline", r#"of("helloWorld").headline().as_str()"#, r#""Hello World""#);
    fluent!(initials() => "initials", r#"of("jane doe").initials().as_str()"#, r#""jd""#);
    fluent!(initials_with(capitalize: bool) => "initials", r#"of("jane doe").initials_with(true).as_str()"#, r#""JD""#);
    fluent!(kebab() => "kebab", r#"of("fooBar").kebab().as_str()"#, r#""foo-bar""#);
    fluent!(lcfirst() => "lcfirst", r#"of("Été").lcfirst().as_str()"#, r#""été""#);
    fluent!(limit(width: usize) => "limit", r#"of("abcdef").limit(3).as_str()"#, r#""abc...""#);
    fluent!(lower() => "lower", r#"of("É").lower().as_str()"#, r#""é""#);
    fluent!(numbers() => "numbers", r#"of("a12b").numbers().as_str()"#, r#""12""#);
    fluent!(pascal() => "pascal", r#"of("foo_bar").pascal().as_str()"#, r#""FooBar""#);
    fluent!(pascal_with(normalize: bool) => "pascal", r#"of("FOO_BAR").pascal_with(true).as_str()"#, r#""FooBar""#);
    fluent!(plural_pascal(count: impl Into<PhpNumber>) => "pluralPascal", r#"of("BlogPost").plural_pascal(2).as_str()"#, r#""BlogPosts""#);
    fluent!(plural_studly(count: impl Into<PhpNumber>) => "pluralStudly", r#"of("BlogPost").plural_studly(2).as_str()"#, r#""BlogPosts""#);
    fluent!(plural_with_count(count: impl Into<PhpNumber>) => "plural", r#"of("book").plural_with_count(2).as_str()"#, r#""2 books""#);
    fluent!(reverse() => "reverse", r#"of("abé").reverse().as_str()"#, r#""éba""#);
    fluent!(singular() => "singular", r#"of("books").singular().as_str()"#, r#""book""#);
    fluent!(slug() => "slug", r#"of("Été @ Paris").slug().as_str()"#, r#""ete-at-paris""#);
    fluent!(snake() => "snake", r#"of("fooBar").snake().as_str()"#, r#""foo_bar""#);
    fluent!(snake_with(delimiter: &str) => "snake", r#"of("fooBar").snake_with(".").as_str()"#, r#""foo.bar""#);
    fluent!(squish() => "squish", r#"of(" a   b ").squish().as_str()"#, r#""a b""#);
    fluent!(start(prefix: &str) => "start", r#"of("//a").start("/").as_str()"#, r#""/a""#);
    fluent!(studly() => "studly", r#"of("foo_bar").studly().as_str()"#, r#""FooBar""#);
    fluent!(studly_with(normalize: bool) => "studly", r#"of("FOO_BAR").studly_with(true).as_str()"#, r#""FooBar""#);
    fluent!(substr_replace(replacement: &str) => "substrReplace", r#"of("cat").substr_replace("dog").as_str()"#, r#""dog""#);
    fluent!(substr_replace_with(replacement: &str, offset: i64, count: Option<i64>) => "substrReplace", r#"of("cat").substr_replace_with("u", 1, Some(1)).as_str()"#, r#""cut""#);
    fluent!(title() => "title", r#"of("foo bar").title().as_str()"#, r#""Foo Bar""#);
    fluent!(to_base64() => "toBase64", r#"of("foo").to_base64().as_str()"#, r#""Zm9v""#);
    fluent!(transliterate() => "transliterate", r#"of("été").transliterate().as_str()"#, r#""ete""#);
    fluent!(transliterate_with(unknown: Option<&str>) => "transliterate", r#"of("a🦋b").transliterate_with(Some("!")).as_str()"#, r#""a!b""#);
    fluent!(ucfirst() => "ucfirst", r#"of("été").ucfirst().as_str()"#, r#""Été""#);
    fluent!(ucwords() => "ucwords", r#"of("é b").ucwords().as_str()"#, r#""É B""#);
    fluent!(upper() => "upper", r#"of("é").upper().as_str()"#, r#""É""#);
    fluent!(words(count: usize) => "words", r#"of("one two").words(1).as_str()"#, r#""one...""#);
    fluent!(words_with(count: usize, end: &str) => "words", r#"of("one two").words_with(1, "!").as_str()"#, r#""one!""#);
    fluent!(wrap(before: &str) => "wrap", r#"of("a").wrap("*").as_str()"#, r#""*a*""#);
    fluent!(wrap_with(before: &str, after: &str) => "wrap", r#"of("a").wrap_with("(", ")").as_str()"#, r#""(a)""#);

    #[cfg(feature = "markdown")]
    fluent!(markdown() => "markdown", r#"of("**bold**").markdown().as_str()"#, r#""<p><strong>bold</strong></p>\n""#);
    #[cfg(feature = "markdown")]
    fluent!(markdown_with(options: &str::MarkdownOptions<'_>) => "markdown", r#"of("**bold**").markdown_with(&Default::default()).as_str()"#, r#""<p><strong>bold</strong></p>\n""#);
    #[cfg(feature = "markdown")]
    fluent!(inline_markdown() => "inlineMarkdown", r#"of("**bold**").inline_markdown().as_str()"#, r#""<strong>bold</strong>\n""#);
    #[cfg(feature = "markdown")]
    fluent!(inline_markdown_with(options: &str::MarkdownOptions<'_>) => "inlineMarkdown", r#"of("**bold**").inline_markdown_with(&Default::default()).as_str()"#, r#""<strong>bold</strong>\n""#);

    fluent!(append(parts: &[impl AsPhpValue]) => "append", r#"of("item-").append(&[42]).as_str()"#, r#""item-42""#);
    fluent!(prepend(parts: &[impl AsPhpValue]) => "prepend", r#"of(" items").prepend(&[42]).as_str()"#, r#""42 items""#);
    fallible!(mask(character: &str, index: i64) => "mask", r#"of("1234").mask("*", 2).unwrap().as_str()"#, r#""12**""#);
    fallible!(mask_with(character: &str, index: i64, count: Option<i64>) => "mask", r#"of("1234").mask_with("*", 2, Some(1)).unwrap().as_str()"#, r#""12*4""#);
    fallible!(pad_both(length: i64) => "padBoth", r#"of("a").pad_both(3).unwrap().as_str()"#, r#"" a ""#);
    fallible!(pad_both_with(length: i64, pad: &str) => "padBoth", r#"of("a").pad_both_with(3, "-").unwrap().as_str()"#, r#""-a-""#);
    fallible!(pad_left(length: i64) => "padLeft", r#"of("a").pad_left(3).unwrap().as_str()"#, r#""  a""#);
    fallible!(pad_left_with(length: i64, pad: &str) => "padLeft", r#"of("a").pad_left_with(3, "0").unwrap().as_str()"#, r#""00a""#);
    fallible!(pad_right(length: i64) => "padRight", r#"of("a").pad_right(3).unwrap().as_str()"#, r#""a  ""#);
    fallible!(pad_right_with(length: i64, pad: &str) => "padRight", r#"of("a").pad_right_with(3, "-").unwrap().as_str()"#, r#""a--""#);
    fallible!(repeat(times: i64) => "repeat", r#"of("ab").repeat(2).unwrap().as_str()"#, r#""abab""#);
    fallible!(word_wrap() => "wordWrap", r#"of("a b").word_wrap().unwrap().as_str()"#, r#""a b""#);
    fallible!(word_wrap_with(width: i64, line_break: &str, cut: bool) => "wordWrap", r#"of("a b").word_wrap_with(1, "|", false).unwrap().as_str()"#, r#""a|b""#);

    replace!(replace => "replace", r#"of("aaa").replace("a", "b").as_str()"#, r#""bbb""#);
    replace!(replace_first => "replaceFirst", r#"of("aaa").replace_first("a", "b").as_str()"#, r#""baa""#);
    replace!(replace_last => "replaceLast", r#"of("aaa").replace_last("a", "b").as_str()"#, r#""aab""#);
    replace!(replace_start => "replaceStart", r#"of("aba").replace_start("a", "b").as_str()"#, r#""bba""#);
    replace!(replace_end => "replaceEnd", r#"of("aba").replace_end("a", "b").as_str()"#, r#""abb""#);

    query!(char_at(index: i64) -> Option<&str> => "charAt", r#"of("aé").char_at(-1)"#, r#"Some("é")"#);
    query!(contains(needle: &str) -> bool => "contains", r#"of("ab").contains("a")"#, "true");
    query!(contains_any(needles: &[&str]) -> bool => "contains", r#"of("ab").contains_any(&["z", "a"])"#, "true");
    query!(contains_with(needle: &str, ignore_case: bool) -> bool => "contains", r#"of("AB").contains_with("a", true)"#, "true");
    query!(contains_any_with(needles: &[&str], ignore_case: bool) -> bool => "contains", r#"of("AB").contains_any_with(&["a"], true)"#, "true");
    query!(contains_all(needles: &[&str]) -> bool => "containsAll", r#"of("ab").contains_all(&["a", "b"])"#, "true");
    query!(contains_all_with(needles: &[&str], ignore_case: bool) -> bool => "containsAll", r#"of("AB").contains_all_with(&["a", "b"], true)"#, "true");
    query!(doesnt_contain(needle: &str) -> bool => "doesntContain", r#"of("ab").doesnt_contain("z")"#, "true");
    query!(doesnt_contain_any(needles: &[&str]) -> bool => "doesntContain", r#"of("ab").doesnt_contain_any(&["y", "z"])"#, "true");
    query!(doesnt_contain_with(needle: &str, ignore_case: bool) -> bool => "doesntContain", r#"of("AB").doesnt_contain_with("a", true)"#, "false");
    query!(doesnt_contain_any_with(needles: &[&str], ignore_case: bool) -> bool => "doesntContain", r#"of("AB").doesnt_contain_any_with(&["a"], true)"#, "false");
    query!(starts_with(needle: &str) -> bool => "startsWith", r#"of("ab").starts_with("a")"#, "true");
    query!(starts_with_any(needles: &[&str]) -> bool => "startsWith", r#"of("ab").starts_with_any(&["z", "a"])"#, "true");
    query!(doesnt_start_with(needle: &str) -> bool => "doesntStartWith", r#"of("ab").doesnt_start_with("b")"#, "true");
    query!(doesnt_start_with_any(needles: &[&str]) -> bool => "doesntStartWith", r#"of("ab").doesnt_start_with_any(&["z", "b"])"#, "true");
    query!(ends_with(needle: &str) -> bool => "endsWith", r#"of("ab").ends_with("b")"#, "true");
    query!(ends_with_any(needles: &[&str]) -> bool => "endsWith", r#"of("ab").ends_with_any(&["z", "b"])"#, "true");
    query!(doesnt_end_with(needle: &str) -> bool => "doesntEndWith", r#"of("ab").doesnt_end_with("a")"#, "true");
    query!(doesnt_end_with_any(needles: &[&str]) -> bool => "doesntEndWith", r#"of("ab").doesnt_end_with_any(&["z", "a"])"#, "true");
    query!(is_ascii() -> bool => "isAscii", r#"of("é").is_ascii()"#, "false");
    query!(is_json() -> bool => "isJson", r#"of("null").is_json()"#, "true");
    query!(is_url() -> bool => "isUrl", r#"of("https://example.test/").is_url()"#, "true");
    query!(is_url_with(protocols: &[&str]) -> bool => "isUrl", r#"of("https://example.test/").is_url_with(&["http"])"#, "false");
    query!(is_uuid() -> bool => "isUuid", r#"of("x").is_uuid()"#, "false");
    query!(is_ulid() -> bool => "isUlid", r#"of("x").is_ulid()"#, "false");
    query!(length() -> usize => "length", r#"of("é").length()"#, "1");
    query!(length_with(encoding: &str) -> Result<usize> => "length", r#"of("é").length_with("UTF-8").unwrap()"#, "1");
    query!(position(needle: &str) -> Option<usize> => "position", r#"of("é b").position("b")"#, "Some(2)");
    query!(position_with(needle: &str, offset: i64, encoding: Option<&str>) -> Result<Option<usize>> => "position", r#"of("a a").position_with("a", 1, None).unwrap()"#, "Some(2)");
    query!(substr_count(needle: &str) -> Result<usize> => "substrCount", r#"of("aaa").substr_count("a").unwrap()"#, "3");
    query!(substr_count_with(needle: &str, offset: i64, count: Option<i64>) -> Result<usize> => "substrCount", r#"of("aaa").substr_count_with("a", 1, Some(1)).unwrap()"#, "1");
    query!(parse_callback() -> (&str, Option<&str>) => "parseCallback", r#"of("Controller@show").parse_callback()"#, r#"("Controller", Some("show"))"#);
    query!(ucsplit() -> Vec<&str> => "ucsplit", r#"of("FooBar").ucsplit()"#, r#"["Foo", "Bar"]"#);
    query!(word_count() -> usize => "wordCount", r#"of("one two").word_count()"#, "2");
    query!(word_count_with(characters: &[u8]) -> usize => "wordCount", r#"of("one 2").word_count_with(b"0..9")"#, "2");
    query!(excerpt(phrase: &str) -> Option<String> => "excerpt", r#"of("long text").excerpt("text").as_deref()"#, r#"Some("long text")"#);
    query!(excerpt_with(phrase: &str, radius: impl Into<PhpNumber>, omission: &str) -> Option<String> => "excerpt", r#"of("a b c").excerpt_with("b", 0, "!").as_deref()"#, r#"Some("!b!")"#);
    query!(scan(format: &str) -> Result<Vec<PhpValue>> => "scan", r#"of("42").scan("%d").unwrap()"#, "[laravel_rust_format_core::php::PhpValue::Int(42)]");
}

impl<'a> Stringable<'a> {
    #[doc = example!("limit", r#"of("abcdef").limit_with(laravel_rust_format_core::str::Limit::new(2).end("!")).as_str()"#, r#""ab!""#)]
    pub fn limit_with(self, limit: Limit<'_>) -> Self {
        of(limit.apply(self.as_str()))
    }

    #[doc = example!("slug", r#"of("Été à Paris").slug_with(laravel_rust_format_core::str::Slug::new().separator("_")).as_str()"#, r#""ete_a_paris""#)]
    pub fn slug_with(self, slug: Slug<'_>) -> Self {
        of(slug.apply(self.as_str()))
    }

    #[doc = example!("plural", r#"of("book").plural().as_str()"#, r#""books""#)]
    pub fn plural(self) -> Self {
        of(str::pluralize(self.as_str()))
    }

    #[doc = example!("plural", r#"of("book").plural_for(1).as_str()"#, r#""book""#)]
    pub fn plural_for(self, count: impl Into<PhpNumber>) -> Self {
        of(str::plural(self.as_str(), count))
    }

    #[doc = example!("trim", r#"of("--a--").trim_with(b"-").unwrap().as_str()"#, r#""a""#)]
    pub fn trim_with(self, characters: &[u8]) -> Result<Self> {
        self.select_bytes(|value| str::trim_with(value, characters))
    }

    #[doc = example!("ltrim", r#"of("--a--").ltrim_with(b"-").unwrap().as_str()"#, r#""a--""#)]
    pub fn ltrim_with(self, characters: &[u8]) -> Result<Self> {
        self.select_bytes(|value| str::ltrim_with(value, characters))
    }

    #[doc = example!("rtrim", r#"of("--a--").rtrim_with(b"-").unwrap().as_str()"#, r#""--a""#)]
    pub fn rtrim_with(self, characters: &[u8]) -> Result<Self> {
        self.select_bytes(|value| str::rtrim_with(value, characters))
    }

    #[doc = example!("substr", r#"of("abc").substr_encoded(1, None, "UTF-8").unwrap().as_str()"#, r#""bc""#)]
    pub fn substr_encoded(self, start: i64, count: Option<i64>, encoding: &str) -> Result<Self> {
        if encoding.eq_ignore_ascii_case("UTF-8") {
            return Ok(self.substr_with(start, count));
        }
        let bytes = str::substr_encoded(self.as_str(), start, count, encoding)?;
        Ok(of(checked_text(&bytes)?.to_owned()))
    }

    #[doc = example!("deduplicate", r#"of("a--b").deduplicate_with(&["-"]).unwrap().as_str()"#, r#""a-b""#)]
    pub fn deduplicate_with(self, characters: &[&str]) -> Result<Self> {
        str::deduplicate_with(self.as_str(), characters)
            .map(of)
            .ok_or_else(|| Error::invalid_argument("invalid deduplication pattern"))
    }

    #[doc = example!("ucwords", r#"of("é—b").ucwords_with("—").unwrap().as_str()"#, r#""É—B""#)]
    pub fn ucwords_with(self, separators: &str) -> Result<Self> {
        str::ucwords_with(self.as_str(), separators)
            .map(of)
            .ok_or_else(|| Error::invalid_argument("invalid word separator"))
    }

    #[doc = example!("newLine", r#"of("a").new_line().unwrap().as_str()"#, r#""a\n""#)]
    pub fn new_line(self) -> Result<Self> {
        self.new_line_with(1)
    }

    #[doc = example!("newLine", r#"of("a").new_line_with(2).unwrap().as_str()"#, r#""a\n\n""#)]
    pub fn new_line_with(self, count: i64) -> Result<Self> {
        let newline = php::str_repeat_with_limits("\n", count, php::Limits::default())?;
        Ok(self.append(&[newline]))
    }

    #[doc = example!("stripTags", r#"of("<b>hi</b>").strip_tags().as_str()"#, r#""hi""#)]
    pub fn strip_tags(self) -> Self {
        self.strip_tags_with(&PhpValue::Null)
    }

    #[doc = example!("stripTags", r#"of("<b>hi</b><i>x</i>").strip_tags_with("<b>").as_str()"#, r#""<b>hi</b>x""#)]
    pub fn strip_tags_with(self, allowed: &(impl AsPhpValue + ?Sized)) -> Self {
        of(php::strip_tags(self.as_str(), allowed))
    }

    #[doc = example!("transliterate", r#"of("É").transliterate_strict(Some("?"), |text| Ok(text.to_owned())).unwrap().as_str()"#, r#""E""#)]
    pub fn transliterate_strict(
        self,
        unknown: Option<&str>,
        intl: impl FnOnce(&str) -> Result<String>,
    ) -> Result<Self> {
        str::transliterate_strict(self.as_str(), unknown, intl).map(of)
    }

    #[doc = example!("fromBase64", r#"of("Zm9v").from_base64().unwrap().as_str()"#, r#""foo""#)]
    pub fn from_base64(self) -> Result<Self> {
        self.from_base64_with(false)
    }

    #[doc = example!("fromBase64", r#"of("!").from_base64_with(true).unwrap().as_str()"#, r#""""#)]
    pub fn from_base64_with(self, strict: bool) -> Result<Self> {
        // Laravel passes base64_decode's false result to its string constructor.
        let bytes = str::from_base64_with(self.as_str(), strict).unwrap_or_default();
        String::from_utf8(bytes)
            .map(of)
            .map_err(|_| Error::unsupported("decoded base64 is not valid UTF-8"))
    }

    #[doc = example!("replace", r#"of("Aa").replace_with("a", "b", false).as_str()"#, r#""bb""#)]
    pub fn replace_with(self, search: &str, replacement: &str, case_sensitive: bool) -> Self {
        of(str::replace_with(search, replacement, self.as_str(), case_sensitive))
    }

    #[doc = example!("replace", r#"of("ab").replace_many(&["a", "b"], laravel_rust_format_core::str::Replacements::All("x"), true).as_str()"#, r#""xx""#)]
    pub fn replace_many(self, search: &[&str], replacements: Replacements<'_>, case_sensitive: bool) -> Self {
        of(str::replace_many(search, replacements, self.as_str(), case_sensitive))
    }

    #[doc = example!("replaceArray", r#"of("?/?").replace_array("?", &[Some("one"), Some("two")]).unwrap().as_str()"#, r#""one/two""#)]
    pub fn replace_array(self, search: &str, replacements: &[Option<&str>]) -> Result<Self> {
        str::replace_array(search, replacements, self.as_str()).map(of)
    }

    #[doc = example!("replaceMatches", r#"of("a32").replace_matches("/[0-9]+/", "*").unwrap().as_str()"#, r#""a*""#)]
    pub fn replace_matches<'p>(self, patterns: impl Into<Patterns<'p>>, replacement: &str) -> Result<Self> {
        self.replace_matches_with_limit(patterns, replacement, -1)
    }

    #[doc = example!("replaceMatches", r#"of("aaa").replace_matches_with_limit("/a/", "b", 1).unwrap().as_str()"#, r#""baa""#)]
    pub fn replace_matches_with_limit<'p>(
        self,
        patterns: impl Into<Patterns<'p>>,
        replacement: &str,
        limit: i64,
    ) -> Result<Self> {
        str::replace_matches_with_limit(patterns, replacement, self.as_str(), limit).map(of)
    }

    #[doc = example!("replaceMatches", r#"of("ab").replace_matches_many(&["/a/", "/b/"], &["c", "d"], -1).unwrap().as_str()"#, r#""cd""#)]
    pub fn replace_matches_many(self, patterns: &[&str], replacements: &[&str], limit: i64) -> Result<Self> {
        str::replace_matches_many(patterns, replacements, self.as_str(), limit).map(of)
    }

    #[doc = example!("replaceMatches", r#"of("ab").replace_matches_with("/./", -1, |hit| Ok(hit.get(0)?.unwrap().to_uppercase())).unwrap().as_str()"#, r#""AB""#)]
    pub fn replace_matches_with<'p>(
        self,
        patterns: impl Into<Patterns<'p>>,
        limit: i64,
        replacement: impl FnMut(&str::MatchCaptures<'_, '_>) -> Result<String>,
    ) -> Result<Self> {
        str::replace_matches_with(patterns, self.as_str(), limit, replacement).map(of)
    }

    #[doc = example!("match", r#"of("id:42").match_first("/[0-9]+/").unwrap().as_str()"#, r#""42""#)]
    pub fn match_first(self, pattern: &str) -> Result<Self> {
        let pattern = Pattern::new(pattern)?;
        self.try_select(|value| pattern.match_first(value))
    }

    #[doc = example!("matchAll", r#"of("ab").match_all("/./").unwrap()"#, r#"["a", "b"]"#)]
    pub fn match_all(&self, pattern: &str) -> Result<Vec<&str>> {
        str::match_all(pattern, self.as_str())
    }

    #[doc = example!("isMatch", r#"of("ab").is_match(&["/^z/", "/b$/"]).unwrap()"#, "true")]
    pub fn is_match<'p>(&self, patterns: impl Into<Patterns<'p>>) -> Result<bool> {
        str::is_match(patterns, self.as_str())
    }

    #[doc = example!("test", r#"of("ab").test("/b$/").unwrap()"#, "true")]
    pub fn test<'p>(&self, patterns: impl Into<Patterns<'p>>) -> Result<bool> {
        self.is_match(patterns)
    }

    #[doc = example!("is", r#"of("foo.bar").is("*.bar")"#, "true")]
    pub fn is(&self, pattern: &str) -> bool {
        str::is(pattern, self.as_str())
    }

    #[doc = example!("is", r#"of("FOO").is_with("f*", true)"#, "true")]
    pub fn is_with(&self, pattern: &str, ignore_case: bool) -> bool {
        str::is_with(pattern, self.as_str(), ignore_case)
    }

    #[doc = example!("is", r#"of("foo").is_any(&["z*", "f*"])"#, "true")]
    pub fn is_any(&self, patterns: &[&str]) -> bool {
        self.is_any_with(patterns, false)
    }

    #[doc = example!("is", r#"of("FOO").is_any_with(&["z*", "f*"], true)"#, "true")]
    pub fn is_any_with(&self, patterns: &[&str], ignore_case: bool) -> bool {
        str::is_any_with(patterns, self.as_str(), ignore_case)
    }

    #[doc = example!("isUuid", r#"of("not a uuid").is_uuid_with(laravel_rust_format_core::str::UuidVersion::Number(4))"#, "false")]
    pub fn is_uuid_with(&self, version: str::UuidVersion) -> bool {
        str::is_uuid_with(self.as_str(), version)
    }

    #[doc = example!("parseCallback", r#"of("Controller").parse_callback_with(Some("show"))"#, r#"("Controller", Some("show"))"#)]
    pub fn parse_callback_with<'s>(&'s self, default: Option<&'s str>) -> (&'s str, Option<&'s str>) {
        str::parse_callback_with(self.as_str(), default)
    }

    #[doc = example!("remove", r#"of("ababa").remove("b").as_str()"#, r#""aaa""#)]
    pub fn remove(self, search: &str) -> Self {
        of(str::remove(search, self.as_str()))
    }

    #[doc = example!("remove", r#"of("aBc").remove_with(&["b"], false).as_str()"#, r#""ac""#)]
    pub fn remove_with(self, searches: &[&str], case_sensitive: bool) -> Self {
        of(str::remove_with(searches, self.as_str(), case_sensitive))
    }

    #[doc = example!("swap", r#"of("a / b").swap(&[("a", "b"), ("b", "a")]).as_str()"#, r#""b / a""#)]
    pub fn swap(self, map: &[(&str, &str)]) -> Self {
        of(str::swap(map, self.as_str()))
    }

    #[doc = example!("exactly", r#"of("01").exactly("1")"#, "false")]
    pub fn exactly(&self, value: impl AsRef<str>) -> bool {
        self.as_str() == value.as_ref()
    }

    #[doc = example!("isEmpty", r#"of("").is_empty()"#, "true")]
    pub fn is_empty(&self) -> bool {
        self.as_str().is_empty()
    }

    #[doc = example!("isNotEmpty", r#"of("0").is_not_empty()"#, "true")]
    pub fn is_not_empty(&self) -> bool {
        !self.is_empty()
    }

    /// Calls a closure with this value as Laravel's `Stringable::pipe` does.
    /// The closure's text result is wrapped so the chain can continue.
    ///
    /// ```
    /// use laravel_rust_format_core::str::of;
    /// assert_eq!(of(" é ").trim().pipe(|text| format!("[{text}]")).upper().as_str(), "[É]");
    /// ```
    pub fn pipe<T: Into<Self>>(self, callback: impl FnOnce(Self) -> T) -> Self {
        callback(self).into()
    }

    /// Applies a transform if the condition is true, as in Laravel's `Stringable::when`.
    /// Use a Rust `if` for Laravel's fallback callback or higher-order proxy forms.
    ///
    /// ```
    /// use laravel_rust_format_core::str::of;
    /// assert_eq!(of("hello").when(true, |s| s.upper()).as_str(), "HELLO");
    /// ```
    pub fn when(self, condition: bool, callback: impl FnOnce(Self) -> Self) -> Self {
        if condition { callback(self) } else { self }
    }

    #[doc = example!("unless", r#"of("a").unless(true, |s| s.upper()).as_str()"#, r#""a""#)]
    pub fn unless(self, condition: bool, callback: impl FnOnce(Self) -> Self) -> Self {
        self.when(!condition, callback)
    }

    conditional!(when_contains, contains(needle: &str) => "whenContains", r#"of("ab").when_contains("a", |s| s.upper()).as_str()"#, r#""AB""#);
    conditional!(when_contains_all, contains_all(needles: &[&str]) => "whenContainsAll", r#"of("ab").when_contains_all(&["a", "b"], |s| s.upper()).as_str()"#, r#""AB""#);
    conditional!(when_empty, is_empty() => "whenEmpty", r#"of("").when_empty(|s| s.append(&["a"])).as_str()"#, r#""a""#);
    conditional!(when_not_empty, is_not_empty() => "whenNotEmpty", r#"of("a").when_not_empty(|s| s.upper()).as_str()"#, r#""A""#);
    conditional!(when_ends_with, ends_with(needle: &str) => "whenEndsWith", r#"of("ab").when_ends_with("b", |s| s.upper()).as_str()"#, r#""AB""#);
    conditional!(when_doesnt_end_with, doesnt_end_with(needle: &str) => "whenDoesntEndWith", r#"of("ab").when_doesnt_end_with("a", |s| s.upper()).as_str()"#, r#""AB""#);
    conditional!(when_exactly, exactly(value: impl AsRef<str>) => "whenExactly", r#"of("a").when_exactly("a", |s| s.upper()).as_str()"#, r#""A""#);
    conditional!(when_is, is(pattern: &str) => "whenIs", r#"of("ab").when_is("a*", |s| s.upper()).as_str()"#, r#""AB""#);
    conditional!(when_is_ascii, is_ascii() => "whenIsAscii", r#"of("a").when_is_ascii(|s| s.upper()).as_str()"#, r#""A""#);
    conditional!(when_is_uuid, is_uuid() => "whenIsUuid", r#"of("x").when_is_uuid(|s| s.upper()).as_str()"#, r#""x""#);
    conditional!(when_is_ulid, is_ulid() => "whenIsUlid", r#"of("x").when_is_ulid(|s| s.upper()).as_str()"#, r#""x""#);
    conditional!(when_starts_with, starts_with(needle: &str) => "whenStartsWith", r#"of("ab").when_starts_with("a", |s| s.upper()).as_str()"#, r#""AB""#);
    conditional!(when_doesnt_start_with, doesnt_start_with(needle: &str) => "whenDoesntStartWith", r#"of("ab").when_doesnt_start_with("z", |s| s.upper()).as_str()"#, r#""AB""#);

    #[doc = example!("whenNotExactly", r#"of("a").when_not_exactly("b", |s| s.upper()).as_str()"#, r#""A""#)]
    pub fn when_not_exactly(self, value: impl AsRef<str>, callback: impl FnOnce(Self) -> Self) -> Self {
        let condition = self.exactly(value);
        self.unless(condition, callback)
    }

    #[doc = example!("whenTest", r#"of("a").when_test("/a/", |s| s.upper()).unwrap().as_str()"#, r#""A""#)]
    pub fn when_test<'p>(self, patterns: impl Into<Patterns<'p>>, callback: impl FnOnce(Self) -> Self) -> Result<Self> {
        let condition = self.test(patterns)?;
        Ok(self.when(condition, callback))
    }

    #[doc = example!("explode", r#"of("a::b").explode("::").unwrap()"#, r#"["a", "b"]"#)]
    pub fn explode(&self, delimiter: &str) -> Result<Vec<&str>> {
        self.explode_with(delimiter, i64::MAX)
    }

    #[doc = example!("explode", r#"of("a:b:c").explode_with(":", 2).unwrap()"#, r#"["a", "b:c"]"#)]
    pub fn explode_with(&self, delimiter: &str, limit: i64) -> Result<Vec<&str>> {
        php::explode(delimiter, self.as_str(), limit)
    }

    /// Runs Laravel's `Stringable::split($pattern)` with a delimited regex.
    /// Use `split_chars` for Laravel's integer pattern overload.
    ///
    /// ```
    /// use laravel_rust_format_core::str::{of, SplitPart};
    /// assert_eq!(of("a, b").split("/, */").unwrap(), [SplitPart::Text("a"), SplitPart::Text("b")]);
    /// ```
    pub fn split(&self, pattern: &str) -> Result<Vec<SplitPart<&str>>> {
        self.split_with(pattern, SplitOptions::default())
    }

    #[doc = example!("split", r#"of("a,b,c").split_with("/,/", laravel_rust_format_core::str::SplitOptions::new(2, 4)).unwrap()"#,
        r#"[laravel_rust_format_core::str::SplitPart::Offset("a", 0), laravel_rust_format_core::str::SplitPart::Offset("b,c", 2)]"#)]
    pub fn split_with(&self, pattern: &str, options: SplitOptions) -> Result<Vec<SplitPart<&str>>> {
        Pattern::new(pattern)?.split_with(self.as_str(), options)
    }

    #[doc = example!("split", r#"of("東京駅").split_chars(2).unwrap()"#, r#"["東京", "駅"]"#)]
    pub fn split_chars(&self, length: i64) -> Result<Vec<&str>> {
        php::mb_str_split(self.as_str(), length)
    }

    #[doc = example!("toInteger", r#"of(" 1e3 units").to_integer()"#, "1000")]
    pub fn to_integer(&self) -> i64 {
        php::intval(self.as_str())
    }

    /// Laravel's `Stringable::toInteger($base)`. Base 0 recognizes `0x`/hex,
    /// `0b`/binary and a leading zero for octal. Invalid bases return zero.
    ///
    /// ```
    /// use laravel_rust_format_core::str::of;
    /// assert_eq!(of(" -0xFF").to_integer_with_base(0), -255);
    /// assert_eq!(of("1e3").to_integer_with_base(16), 483);
    /// ```
    pub fn to_integer_with_base(&self, base: i64) -> i64 {
        if base == 10 {
            return self.to_integer();
        }
        let base = base as i32;
        let text = self.as_str().trim_start_matches(php_numeric_whitespace);
        let negative = text.starts_with('-');
        let mut digits = text.strip_prefix(['-', '+']).unwrap_or(text).as_bytes();
        let base = match (base, digits) {
            (0 | 16, [b'0', b'x' | b'X', tail @ ..]) => {
                digits = tail;
                16
            }
            (0 | 2, [b'0', b'b' | b'B', tail @ ..]) => {
                digits = tail;
                2
            }
            (0, [b'0', ..]) => 8,
            (0, _) => 10,
            (base @ 2..=36, _) => base as u32,
            _ => return 0,
        };
        signed_magnitude(radix_prefix(digits, base).1, negative)
    }

    #[doc = example!("toFloat", r#"of("12.5kg").to_float()"#, "12.5")]
    pub fn to_float(&self) -> f64 {
        php::floatval(self.as_str())
    }

    #[doc = example!("toBoolean", r#"of(" YES ").to_boolean()"#, "true")]
    pub fn to_boolean(&self) -> bool {
        to_boolean(self.as_str())
    }
}

/// Laravel's `Stringable::toBoolean()`, using PHP's boolean validation rules.
/// The true tokens are `1`, `true`, `on` and `yes`, case-insensitive. PHP strips
/// space, tab, LF, CR and vertical tab from the ends.
///
/// ```
/// use laravel_rust_format_core::{php::boolval, str::to_boolean};
/// assert!(to_boolean("  On\t"));
/// assert!(!to_boolean("false"));
/// assert!(boolval("false"));
/// ```
pub fn to_boolean(value: &str) -> bool {
    let value = value.trim_matches([' ', '\t', '\n', '\r', '\x0b']);
    ["1", "true", "on", "yes"]
        .into_iter()
        .any(|token| value.eq_ignore_ascii_case(token))
}

fn checked_text(value: &[u8]) -> Result<&str> {
    std::str::from_utf8(value).map_err(|_| Error::unsupported("string operation split a UTF-8 character"))
}
