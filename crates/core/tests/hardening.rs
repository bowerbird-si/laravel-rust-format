//! Formatting budgets, untrusted inputs and boundary cases.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use laravel_rust_format_core::{
    ErrorKind,
    php::{self, AsPhpValue, Limits, Pad, PhpKeyRef, PhpKind, PhpValue},
    str::{self, Pattern, RegexLimits},
};

#[test]
fn formatting_limits_count_bytes_and_all_output_fragments() {
    let limits = Limits::new(8, 2);
    let kind = ErrorKind::LimitExceeded;
    assert_eq!(
        php::number_format_with_limits(0, i32::MAX, ".", ",", limits)
            .unwrap_err()
            .kind(),
        kind
    );
    assert_eq!(
        php::str_pad_with_limits("a", i64::MAX, ".", Pad::Left, limits)
            .unwrap_err()
            .kind(),
        kind
    );
    assert_eq!(
        php::mb_str_pad_with_limits("a", 3, "🦋", Pad::Both, limits)
            .unwrap_err()
            .kind(),
        kind
    );
    assert_eq!(str::repeat_with_limits("🦋", 2, limits).unwrap(), "🦋🦋");
    assert_eq!(str::repeat_with_limits("🦋", 3, limits).unwrap_err().kind(), kind);
    assert_eq!(
        php::sprintf_with_limits("%*s", &[PhpValue::Int(100_000), PhpValue::Null], limits)
            .unwrap_err()
            .kind(),
        kind
    );
    assert_eq!(
        php::sprintf_with_limits("%6s%%end", &["hello"], limits)
            .unwrap_err()
            .kind(),
        kind
    );
    assert_eq!(php::sprintf_with_limits("%.1s", &["abcdefghijk"], limits).unwrap(), "a");
    assert_eq!(Limits::new(1024, 2).pairs_with(10, 5, 0, 1).unwrap_err().kind(), kind);
    assert_eq!(Limits::new(1, 5).pairs_with(10, 5, 0, 1).unwrap_err().kind(), kind);
}

// A custom host can present a graph even though PhpValue's owned arrays are trees.
struct Cycle;

impl AsPhpValue for Cycle {
    type Element = Cycle;

    fn kind(&self) -> PhpKind<'_> {
        PhpKind::Array(1)
    }

    fn entries(&self) -> impl Iterator<Item = (PhpKeyRef<'_>, &Self)> {
        std::iter::once((PhpKeyRef::String("nested"), self))
    }
}

#[test]
fn cyclic_host_value_hits_traversal_bounds() {
    let kind = ErrorKind::LimitExceeded;
    assert_eq!(php::try_loose_eq(&Cycle, &Cycle).unwrap_err().kind(), kind);
    assert!(!php::loose_eq(&Cycle, &Cycle));
    assert_eq!(php::try_owned_value(&Cycle).unwrap_err().kind(), kind);
    assert_eq!(php::array_filter(&Cycle).unwrap_err().kind(), kind);
    assert_eq!(php::array_values(&Cycle).unwrap_err().kind(), kind);
    assert_eq!(php::http_build_query(&Cycle).unwrap_err().kind(), kind);
}

#[test]
fn prepared_pattern_reuses_empty_match_retry_and_enforces_budgets() {
    let limits = RegexLimits {
        max_matches: 3,
        output: Limits::new(8, 3),
        max_subject_bytes: 10,
        ..RegexLimits::default()
    };
    let pattern = Pattern::with_limits("/(?:|a)/", limits).unwrap();
    assert_eq!(pattern.match_all("a").unwrap(), ["", "a", ""]);
    assert_eq!(pattern.match_all("a").unwrap(), ["", "a", ""]);
    assert_eq!(pattern.match_all("ab").unwrap_err().kind(), ErrorKind::LimitExceeded);
    assert_eq!(
        pattern.is_match("abcdefghijkl").unwrap_err().kind(),
        ErrorKind::LimitExceeded
    );
    assert_eq!(
        pattern.replace("XYZ", "a", -1).unwrap_err().kind(),
        ErrorKind::LimitExceeded
    );
    assert_eq!(pattern.replace("XYZ", "a", 1).unwrap(), "XYZa");
    let expensive = Pattern::with_limits(
        "/(*LIMIT_MATCH=10000000)(*NO_START_OPT)(*NO_AUTO_POSSESS)^(a+)+$/",
        RegexLimits {
            match_limit: 10,
            ..RegexLimits::default()
        },
    )
    .unwrap();
    assert_eq!(
        expensive.is_match("aaaaaaaaaaaaaaaaa!").unwrap_err().kind(),
        ErrorKind::LimitExceeded
    );
    let long_pattern = "a".repeat(RegexLimits::default().max_pattern_bytes + 1);
    assert_eq!(
        str::try_is_with(&long_pattern, "", false).unwrap_err().kind(),
        ErrorKind::LimitExceeded
    );
}

#[test]
fn ascii_slug_matches_the_generic_pipeline_for_every_ascii_byte() {
    for separator in ["-", "_"] {
        for language in [None, Some("en"), Some("unknown")] {
            let fast = str::Slug::new().separator(separator).language(language);
            let generic = fast.clone().dictionary([("@", "at")]);
            let input: String = (0u8..=127).map(|byte| format!("A{byte}{}", char::from(byte))).collect();
            assert_eq!(fast.apply(&input), generic.apply(&input));
        }
    }
}
