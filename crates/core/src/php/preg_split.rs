//! PHP regular expression splitting on byte strings.
//!
//! | PHP | Rust |
//! | --- | --- |
//! | `preg_split($pattern, $subject)` | [`preg_split`] |
//! | `preg_split($pattern, $subject, $limit, $flags)` | [`preg_split_with`], [`preg_split_with_limits`] |

use crate::{
    Result,
    str::{Pattern, RegexLimits, SplitOptions, SplitPart},
};

/// PHP's `PREG_SPLIT_NO_EMPTY` flag. Skips empty fields and delimiter captures.
///
/// ```
/// use laravel_rust_format_core::{php::{PREG_SPLIT_NO_EMPTY, preg_split_with}, str::{SplitOptions, SplitPart}};
/// let options = SplitOptions::new(-1, PREG_SPLIT_NO_EMPTY);
/// assert_eq!(preg_split_with("/,/", ",a,", options).unwrap(), [SplitPart::Text(&b"a"[..])]);
/// ```
pub const PREG_SPLIT_NO_EMPTY: i64 = 1;

/// PHP's `PREG_SPLIT_DELIM_CAPTURE` flag. Includes captured groups from delimiters.
///
/// ```
/// use laravel_rust_format_core::{php::{PREG_SPLIT_DELIM_CAPTURE, preg_split_with}, str::{SplitOptions, SplitPart}};
/// let options = SplitOptions::new(-1, PREG_SPLIT_DELIM_CAPTURE);
/// assert_eq!(preg_split_with("/(,)/", "a,b", options).unwrap(),
///     [SplitPart::Text(&b"a"[..]), SplitPart::Text(&b","[..]), SplitPart::Text(&b"b"[..])]);
/// ```
pub const PREG_SPLIT_DELIM_CAPTURE: i64 = 2;

/// PHP's `PREG_SPLIT_OFFSET_CAPTURE` flag. Adds each item's byte offset.
///
/// ```
/// use laravel_rust_format_core::{php::{PREG_SPLIT_OFFSET_CAPTURE, preg_split_with}, str::{SplitOptions, SplitPart}};
/// let options = SplitOptions::new(-1, PREG_SPLIT_OFFSET_CAPTURE);
/// assert_eq!(preg_split_with("/,/", "a,b", options).unwrap(),
///     [SplitPart::Offset(&b"a"[..], 0), SplitPart::Offset(&b"b"[..], 2)]);
/// ```
pub const PREG_SPLIT_OFFSET_CAPTURE: i64 = 4;

/// PHP's `preg_split($pattern, $subject)` with its default options and the default
/// regex policy. Returns raw bytes because a byte-mode regex can cut a UTF-8 character.
///
/// ```
/// use laravel_rust_format_core::{php::preg_split, str::SplitPart};
/// assert_eq!(preg_split("//", "é").unwrap(),
///     [SplitPart::Text(&b""[..]), SplitPart::Text(&[0xc3]), SplitPart::Text(&[0xa9]), SplitPart::Text(&b""[..])]);
/// ```
pub fn preg_split<'s>(pattern: &str, subject: &'s (impl AsRef<[u8]> + ?Sized)) -> Result<Vec<SplitPart<&'s [u8]>>> {
    preg_split_with(pattern, subject, SplitOptions::default())
}

/// PHP's `preg_split` with explicit split options and the default regex policy.
///
/// ```
/// use laravel_rust_format_core::{php::preg_split_with, str::{SplitOptions, SplitPart}};
/// assert_eq!(preg_split_with("/,/u", "é,a", SplitOptions::new(1, 4)).unwrap(),
///     [SplitPart::Offset("é,a".as_bytes(), 0)]);
/// ```
pub fn preg_split_with<'s>(
    pattern: &str,
    subject: &'s (impl AsRef<[u8]> + ?Sized),
    options: SplitOptions,
) -> Result<Vec<SplitPart<&'s [u8]>>> {
    preg_split_with_limits(pattern, subject.as_ref(), options, RegexLimits::default())
}

/// PHP's `preg_split` with a byte subject and an explicit resource policy.
///
/// ```
/// use laravel_rust_format_core::{php::preg_split_with_limits, str::{RegexLimits, SplitOptions}};
/// let limits = RegexLimits { max_matches: 1, ..RegexLimits::default() };
/// assert!(preg_split_with_limits("/,/", b",,", SplitOptions::default(), limits).is_err());
/// ```
pub fn preg_split_with_limits<'s>(
    pattern: &str,
    subject: &'s [u8],
    options: SplitOptions,
    limits: RegexLimits,
) -> Result<Vec<SplitPart<&'s [u8]>>> {
    Pattern::with_limits(pattern, limits)?.split_bytes(subject, options)
}
