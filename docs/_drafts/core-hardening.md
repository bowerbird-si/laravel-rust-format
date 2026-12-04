# Core formatting budgets and differential checks

Import the resource policy from laravel_rust_format_core::php::Limits. Its default ceilings are 8 MiB of output and 100,000 collection entries. The PHP and Laravel entry points use the same policy.

- PHP number_format_with_limits, str_pad_with_limits, mb_str_pad_with_limits, str_repeat_with_limits, sprintf_with_limits and sprintf_bytes_with_limits.
- Laravel pad_both_with_limits, pad_left_with_limits, pad_right_with_limits and repeat_with_limits in str.
- Limits::pairs_with for Laravel Number::pairs. It checks the number of pairs and their storage size.

The original numeric and padding APIs still follow their PHP size behavior. At an application boundary, supply a budget before formatting untrusted arguments. The byte ceiling includes separators, signs, literals, escapes and other bytes inserted into the result. PHP's finite float sprintf conversions clamp precision to 53 decimal places. String precision only truncates the borrowed input.

PHP array traversal stops after 512 nested arrays. Use php::try_loose_eq if the caller needs the error. The original bool-returning php::loose_eq maps it to false. php::try_owned_value, array_filter, array_values and http_build_query report the same error. Owned PHP values are trees. Custom AsPhpValue implementations can expose reference graphs. Storage identity can short-circuit comparison and the depth check rejects traversals that would keep following a cycle. The serde_json From conversion remains infallible and uses an explicit stack for its acyclic input.

Use str::Pattern::new to compile a delimited PHP PCRE pattern once. Pattern::with_limits accepts a RegexLimits policy. The default allows 16 KiB of pattern text, 8 MiB of subject text, one million PCRE2 match operations per engine call, a depth of 1,000, an 8 MiB PCRE2 match heap and at most 100,000 matches per helper call. The replacement APIs budget every stage of a pattern list and share the match count across stages. Explicit pattern directives can lower the engine ceilings. Only the matcher controls its output buffer. A replacement callback controls its own allocations. Use str::try_is_with or str::try_is_any_with for a fallible wildcard predicate.

## Nightly comparison

With PHP 8.4, Composer, Rust, Python 3 and the Linux timeout/prlimit commands, run these commands from the project root.

    php8.4 "$(command -v composer)" install --no-interaction --working-dir=conformance/php
    python3 conformance/random/prepare.py
    PCRE2_SYS_STATIC=1 nice -n 10 cargo build --locked --release --manifest-path conformance/random/Cargo.toml --target-dir target
    python3 conformance/random/run.py --seed 760084 --count 4000

The default is 200,000 comparisons split across numbers, strings, dates and values. The default seed is the current UTC date in YYYYMMDD form. Use --family to restrict the run. Use --replay with a JSONL file of cases including their group to rerun a finding. Set PHP84 to the PHP 8.4 command and PARITY_WORKER to the compiled Rust worker if they live at different paths. The GitHub Actions job uses the production PHP 8.4/ICU 72 container and Composer lock.

The harness compares tagged outputs including float bits, ordered arrays and exception classes. Its allowlist recognizes known Unicode differences in PCRE2, UTF-8 output boundaries where PHP emits byte strings, and Carbon's mock-clock shift in a folded hour when replaying the effective instant explains the full result. Other mismatches fail the job and print reduced case JSON by group.
