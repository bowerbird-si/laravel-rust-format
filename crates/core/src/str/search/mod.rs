//! Searches, slices and predicates for Laravel 13's `Illuminate\Support\Str`.
//!
//! Behavioral reference: illuminate/support v13.39.0, Str.php (MIT).
//!
//! | Laravel | Rust |
//! | --- | --- |
//! | `after`, `afterLast`, `before`, `beforeLast` | [after], [after_last], [before], [before_last] |
//! | `between`, `betweenFirst` | [between], [between_first] |
//! | `charAt`, `chopStart`, `chopEnd` | [char_at], [chop_start], [chop_end] |
//! | `contains`, `containsAll`, `doesntContain` | [contains], [contains_all], [doesnt_contain] |
//! | `startsWith`, `endsWith` and their negations | [starts_with], [ends_with], [doesnt_start_with], [doesnt_end_with] |
//! | `position`, `substr`, `substrCount`, `substrReplace` | [position], [substr], [substr_count], [substr_replace] |
//! | `take`, `length`, `excerpt` | [take], [length], [excerpt] |
//! | `finish`, `start`, `wrap`, `unwrap` | [finish], [start], [wrap], [unwrap] |
//! | `is`, `isAscii`, `isJson`, `isUrl`, `isUuid`, `isUlid` | [is], [is_ascii], [is_json], [is_url], [is_uuid], [is_ulid] |
//! | `counted`, `parseCallback` | [counted], [parse_callback] |

mod encoding;
mod predicates;
mod single_byte;
mod slices;

pub use predicates::*;
pub use slices::*;

use crate::PhpNumber;

/// Laravel's `Str::after`. An empty or missing delimiter leaves the subject as supplied.
///
/// ```
/// use laravel_rust_format_core::str::after;
/// assert_eq!(after("naïve / 東京 / 京都", " / "), "東京 / 京都");
/// ```
pub fn after<'a>(subject: &'a str, search: &str) -> &'a str {
    subject.split_once(search).map_or(subject, |(_, tail)| tail)
}

/// Laravel's `Str::afterLast`. The last match may overlap an earlier match.
///
/// ```
/// use laravel_rust_format_core::str::after_last;
/// assert_eq!(after_last("あああ!", "ああ"), "!");
/// ```
pub fn after_last<'a>(subject: &'a str, search: &str) -> &'a str {
    if search.is_empty() {
        return subject;
    }
    subject.rsplit_once(search).map_or(subject, |(_, tail)| tail)
}

/// Laravel's `Str::before`. An empty or missing delimiter leaves the subject as supplied.
///
/// ```
/// use laravel_rust_format_core::str::before;
/// assert_eq!(before("été / hiver", ""), "été / hiver");
/// ```
pub fn before<'a>(subject: &'a str, search: &str) -> &'a str {
    if search.is_empty() {
        return subject;
    }
    subject.split_once(search).map_or(subject, |(head, _)| head)
}

/// Laravel's `Str::beforeLast`. The last match may overlap an earlier match.
///
/// ```
/// use laravel_rust_format_core::str::before_last;
/// assert_eq!(before_last("あああ!", "ああ"), "あ");
/// ```
pub fn before_last<'a>(subject: &'a str, search: &str) -> &'a str {
    subject.rsplit_once(search).map_or(subject, |(head, _)| head)
}

/// Laravel's `Str::between`. Searches for the last closing delimiter after the first opening
/// delimiter. If either delimiter is missing, the other can still truncate the subject.
///
/// ```
/// use laravel_rust_format_core::str::between;
/// assert_eq!(between("a[b][c]d", "[", "]"), "b][c");
/// assert_eq!(between("abc]", "[", "]"), "abc");
/// ```
pub fn between<'a>(subject: &'a str, from: &str, to: &str) -> &'a str {
    if from.is_empty() || to.is_empty() {
        return subject;
    }
    before_last(after(subject, from), to)
}

/// Laravel's `Str::betweenFirst`. Uses the first closing delimiter in the remaining text.
///
/// ```
/// use laravel_rust_format_core::str::between_first;
/// assert_eq!(between_first("a[b][c]d", "[", "]"), "b");
/// ```
pub fn between_first<'a>(subject: &'a str, from: &str, to: &str) -> &'a str {
    if from.is_empty() || to.is_empty() {
        return subject;
    }
    before(after(subject, from), to)
}

/// Laravel's `Str::chopStart` for one prefix. Removes at most one copy.
///
/// ```
/// use laravel_rust_format_core::str::chop_start;
/// assert_eq!(chop_start("////path", "//"), "//path");
/// ```
pub fn chop_start<'a>(subject: &'a str, needle: &str) -> &'a str {
    subject.strip_prefix(needle).unwrap_or(subject)
}

/// Laravel's `Str::chopStart` for a slice of prefixes. The first matching nonempty prefix wins.
///
/// ```
/// use laravel_rust_format_core::str::chop_start_any;
/// assert_eq!(chop_start_any("αβγ", &["", "α", "αβ"]), "βγ");
/// ```
pub fn chop_start_any<'a>(subject: &'a str, needles: &[&str]) -> &'a str {
    needles
        .iter()
        .filter(|n| !n.is_empty())
        .find_map(|n| subject.strip_prefix(n))
        .unwrap_or(subject)
}

/// Laravel's `Str::chopEnd` for one suffix. Removes at most one copy.
///
/// ```
/// use laravel_rust_format_core::str::chop_end;
/// assert_eq!(chop_end("ééé", "é"), "éé");
/// ```
pub fn chop_end<'a>(subject: &'a str, needle: &str) -> &'a str {
    subject.strip_suffix(needle).unwrap_or(subject)
}

/// Laravel's `Str::chopEnd` for a slice of suffixes. The first matching nonempty suffix wins.
///
/// ```
/// use laravel_rust_format_core::str::chop_end_any;
/// assert_eq!(chop_end_any("αβγ", &["", "γ", "βγ"]), "αβ");
/// ```
pub fn chop_end_any<'a>(subject: &'a str, needles: &[&str]) -> &'a str {
    needles
        .iter()
        .filter(|n| !n.is_empty())
        .find_map(|n| subject.strip_suffix(n))
        .unwrap_or(subject)
}

/// Laravel's `Str::contains` for one needle. An empty needle never matches.
///
/// ```
/// use laravel_rust_format_core::str::contains;
/// assert!(contains("café", "fé"));
/// assert!(!contains("café", ""));
/// ```
pub fn contains(haystack: &str, needle: &str) -> bool {
    !needle.is_empty() && haystack.contains(needle)
}

/// Laravel's `Str::contains` with its `ignoreCase` argument. Case-insensitive searches
/// lowercase the whole haystack and needle separately with PHP mbstring rules.
///
/// ```
/// use laravel_rust_format_core::str::contains_with;
/// assert!(contains_with("İ", "i\u{307}", true));
/// assert!(!contains_with("Straße", "STRASSE", true));
/// ```
pub fn contains_with(haystack: &str, needle: &str, ignore_case: bool) -> bool {
    contains_any_with(haystack, &[needle], ignore_case)
}

/// Laravel's `Str::contains` with a slice of needles.
///
/// ```
/// use laravel_rust_format_core::str::contains_any;
/// assert!(contains_any("café", &["tea", "fé"]));
/// ```
pub fn contains_any(haystack: &str, needles: &[&str]) -> bool {
    contains_any_with(haystack, needles, false)
}

/// Laravel's `Str::contains` with a slice of needles and its `ignoreCase` argument.
///
/// ```
/// use laravel_rust_format_core::str::contains_any_with;
/// assert!(contains_any_with("CAFÉ", &["tea", "fé"], true));
/// ```
pub fn contains_any_with(haystack: &str, needles: &[&str], ignore_case: bool) -> bool {
    let (haystack, matches) = contains_matcher(haystack, ignore_case);
    needles.iter().any(|needle| matches(&haystack, needle))
}

/// Laravel's `Str::containsAll`. An empty slice returns false.
///
/// ```
/// use laravel_rust_format_core::str::contains_all;
/// assert!(contains_all("café", &["ca", "fé"]));
/// assert!(!contains_all("café", &[]));
/// ```
pub fn contains_all(haystack: &str, needles: &[&str]) -> bool {
    contains_all_with(haystack, needles, false)
}

/// Laravel's `Str::containsAll` with its `ignoreCase` argument.
///
/// ```
/// use laravel_rust_format_core::str::contains_all_with;
/// assert!(contains_all_with("CAFÉ", &["ca", "fé"], true));
/// ```
pub fn contains_all_with(haystack: &str, needles: &[&str], ignore_case: bool) -> bool {
    let (haystack, matches) = contains_matcher(haystack, ignore_case);
    !needles.is_empty() && needles.iter().all(|needle| matches(&haystack, needle))
}

fn contains_matcher(haystack: &str, ignore_case: bool) -> (std::borrow::Cow<'_, str>, impl Fn(&str, &str) -> bool) {
    let haystack = if ignore_case {
        super::lower(haystack).into()
    } else {
        haystack.into()
    };
    (haystack, move |haystack, needle| {
        if ignore_case {
            contains(haystack, &super::lower(needle))
        } else {
            contains(haystack, needle)
        }
    })
}

/// Laravel's `Str::doesntContain` for one needle. An empty needle never matches.
///
/// ```
/// use laravel_rust_format_core::str::doesnt_contain;
/// assert!(doesnt_contain("café", ""));
/// ```
pub fn doesnt_contain(haystack: &str, needle: &str) -> bool {
    !contains(haystack, needle)
}

/// Laravel's `Str::doesntContain` with its `ignoreCase` argument.
///
/// ```
/// use laravel_rust_format_core::str::doesnt_contain_with;
/// assert!(!doesnt_contain_with("CAFÉ", "fé", true));
/// ```
pub fn doesnt_contain_with(haystack: &str, needle: &str, ignore_case: bool) -> bool {
    !contains_with(haystack, needle, ignore_case)
}

/// Laravel's `Str::doesntContain` with a slice of needles.
///
/// ```
/// use laravel_rust_format_core::str::doesnt_contain_any;
/// assert!(doesnt_contain_any("café", &["tea", ""]));
/// ```
pub fn doesnt_contain_any(haystack: &str, needles: &[&str]) -> bool {
    !contains_any(haystack, needles)
}

/// Laravel's `Str::doesntContain` with a slice of needles and its `ignoreCase` argument.
///
/// ```
/// use laravel_rust_format_core::str::doesnt_contain_any_with;
/// assert!(!doesnt_contain_any_with("CAFÉ", &["tea", "fé"], true));
/// ```
pub fn doesnt_contain_any_with(haystack: &str, needles: &[&str], ignore_case: bool) -> bool {
    !contains_any_with(haystack, needles, ignore_case)
}

/// Laravel's `Str::startsWith` for one prefix. An empty prefix never matches.
///
/// ```
/// use laravel_rust_format_core::str::starts_with;
/// assert!(!starts_with("hello", ""));
/// ```
pub fn starts_with(haystack: &str, needle: &str) -> bool {
    !needle.is_empty() && haystack.starts_with(needle)
}

/// Laravel's `Str::startsWith` for a slice of prefixes.
///
/// ```
/// use laravel_rust_format_core::str::starts_with_any;
/// assert!(starts_with_any("été", &["", "é"]));
/// ```
pub fn starts_with_any(haystack: &str, needles: &[&str]) -> bool {
    needles.iter().any(|needle| starts_with(haystack, needle))
}

/// Laravel's `Str::doesntStartWith` for one prefix.
///
/// ```
/// use laravel_rust_format_core::str::doesnt_start_with;
/// assert!(doesnt_start_with("hello", ""));
/// ```
pub fn doesnt_start_with(haystack: &str, needle: &str) -> bool {
    !starts_with(haystack, needle)
}

/// Laravel's `Str::doesntStartWith` for a slice of prefixes.
///
/// ```
/// use laravel_rust_format_core::str::doesnt_start_with_any;
/// assert!(doesnt_start_with_any("été", &["", "h"]));
/// ```
pub fn doesnt_start_with_any(haystack: &str, needles: &[&str]) -> bool {
    !starts_with_any(haystack, needles)
}

/// Laravel's `Str::endsWith` for one suffix. An empty suffix never matches.
///
/// ```
/// use laravel_rust_format_core::str::ends_with;
/// assert!(!ends_with("hello", ""));
/// ```
pub fn ends_with(haystack: &str, needle: &str) -> bool {
    !needle.is_empty() && haystack.ends_with(needle)
}

/// Laravel's `Str::endsWith` for a slice of suffixes.
///
/// ```
/// use laravel_rust_format_core::str::ends_with_any;
/// assert!(ends_with_any("été", &["", "é"]));
/// ```
pub fn ends_with_any(haystack: &str, needles: &[&str]) -> bool {
    needles.iter().any(|needle| ends_with(haystack, needle))
}

/// Laravel's `Str::doesntEndWith` for one suffix.
///
/// ```
/// use laravel_rust_format_core::str::doesnt_end_with;
/// assert!(doesnt_end_with("hello", ""));
/// ```
pub fn doesnt_end_with(haystack: &str, needle: &str) -> bool {
    !ends_with(haystack, needle)
}

/// Laravel's `Str::doesntEndWith` for a slice of suffixes.
///
/// ```
/// use laravel_rust_format_core::str::doesnt_end_with_any;
/// assert!(doesnt_end_with_any("été", &["", "r"]));
/// ```
pub fn doesnt_end_with_any(haystack: &str, needles: &[&str]) -> bool {
    !ends_with_any(haystack, needles)
}

/// Laravel's `Str::finish`. Condenses repeated trailing copies of the cap into one.
///
/// ```
/// use laravel_rust_format_core::str::finish;
/// assert_eq!(finish("path///", "/"), "path/");
/// ```
pub fn finish(value: &str, cap: &str) -> String {
    if cap.is_empty() {
        return value.into();
    }
    let body = value.trim_end_matches(cap);
    if value.len() - body.len() < cap.len().saturating_mul(2) {
        return if body.len() == value.len() {
            [value, cap].concat()
        } else {
            value.into()
        };
    }
    // PCRE's $ also matches before a final LF. If the run there starts
    // earlier than the run at the absolute end, PHP removes that run.
    if let Some(line) = value.strip_suffix('\n') {
        let line_body = line.trim_end_matches(cap);
        if line_body.len() < body.len() && line_body.len() < line.len() {
            return [line_body, "\n", cap].concat();
        }
    }
    [body, cap].concat()
}

/// Laravel's `Str::start`. Condenses repeated leading copies of the prefix into one.
///
/// ```
/// use laravel_rust_format_core::str::start;
/// assert_eq!(start("////path", "//"), "//path");
/// ```
pub fn start(value: &str, prefix: &str) -> String {
    if prefix.is_empty() {
        return value.into();
    }
    [prefix, value.trim_start_matches(prefix)].concat()
}

/// Laravel's `Str::wrap` with the same delimiter on both sides.
///
/// ```
/// use laravel_rust_format_core::str::wrap;
/// assert_eq!(wrap("hello", "★"), "★hello★");
/// ```
pub fn wrap(value: &str, before: &str) -> String {
    wrap_with(value, before, before)
}

/// Laravel's `Str::wrap` with both delimiters supplied. An empty delimiter adds nothing.
///
/// ```
/// use laravel_rust_format_core::str::wrap_with;
/// assert_eq!(wrap_with("hello", "[", "]"), "[hello]");
/// ```
pub fn wrap_with(value: &str, before: &str, after: &str) -> String {
    [before, value, after].concat()
}

/// Laravel's `Str::unwrap` with the same delimiter on both sides. A one-sided match
/// is enough to remove that delimiter.
///
/// ```
/// use laravel_rust_format_core::str::unwrap;
/// assert_eq!(unwrap("★hello", "★"), "hello");
/// ```
pub fn unwrap<'a>(value: &'a str, before: &str) -> &'a str {
    unwrap_with(value, before, before)
}

/// Laravel's `Str::unwrap` with both delimiters supplied. Removes the left delimiter first.
///
/// ```
/// use laravel_rust_format_core::str::unwrap_with;
/// assert_eq!(unwrap_with("[[hello]]", "[", "]"), "[hello]");
/// ```
pub fn unwrap_with<'a>(value: &'a str, before: &str, after: &str) -> &'a str {
    chop_end(chop_start(value, before), after)
}

/// Laravel's `Str::counted` in the English locale. For a PHP countable argument,
/// pass its length as the count.
///
/// ```
/// use laravel_rust_format_core::str::counted;
/// assert_eq!(counted("city", 1200), "1,200 cities");
/// ```
pub fn counted(value: &str, count: impl Into<PhpNumber>) -> String {
    super::plural_with_count(value, count)
}

/// Laravel's `Str::parseCallback` with the default method of `null`.
///
/// ```
/// use laravel_rust_format_core::str::parse_callback;
/// assert_eq!(parse_callback("Controller@show"), ("Controller", Some("show")));
/// ```
pub fn parse_callback(callback: &str) -> (&str, Option<&str>) {
    parse_callback_with(callback, None)
}

/// Laravel's `Str::parseCallback` with a fallback method. PHP anonymous class names
/// contain an at-sign and a NUL. Their method separator is the last at-sign.
///
/// ```
/// use laravel_rust_format_core::str::parse_callback_with;
/// assert_eq!(parse_callback_with("Model@anonymous\0/file", Some("run")),
///            ("Model@anonymous\0/file", Some("run")));
/// ```
pub fn parse_callback_with<'a>(callback: &'a str, default: Option<&'a str>) -> (&'a str, Option<&'a str>) {
    let split = if callback.contains("@anonymous\0") {
        callback.rsplit_once('@').filter(|(class, _)| class.contains('@'))
    } else {
        callback.split_once('@')
    };
    split.map_or((callback, default), |(class, method)| (class, Some(method)))
}
