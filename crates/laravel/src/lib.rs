//! PHP and Laravel formatting for Laravel for Rust applications. The Rust functions
//! are re-exported from [`core`], and the service provider makes them available in MiniJinja
//! templates. Human-readable numbers and Carbon differences use English.
//!
//! # Install
//!
//! ```sh
//! cargo add laravel-rust-format
//! ```
//!
//! Register the provider in your application builder:
//!
//! ```
//! use laravel::Application;
//! use laravel_rust_format::FormattingServiceProvider;
//!
//! let _builder = Application::configure().with_providers(|providers| {
//!     providers.add(FormattingServiceProvider);
//! });
//! ```
//!
//! This enables the filters when your application renders HTML with the framework's MiniJinja
//! engine. For a standalone environment, call the `register_filters` function with a
//! [`FormattingConfig`]. Disable default features to use the provider and Rust API without
//! enabling MiniJinja.
//!
//! # Configuration
//!
//! | Environment variable | Default | Effect |
//! | --- | --- | --- |
//! | `FORMATTING_CURRENCY` | `USD` | Default currency for `number_currency`. The provider validates it against the ISO 4217 current currency and funds list at boot. |
//! | `FORMATTING_TIMEZONE` | `UTC` | Display timezone for Jiff `Timestamp` values serialized with a `Z` suffix. The provider validates the timezone at boot. |
//!
//! # Filter reference
//!
//! Pass optional arguments positionally in the order shown, or by name. `none` denotes an
//! omitted argument unless otherwise specified.
//!
//! | Filter or function | Arguments | PHP or Laravel equivalent | Example → output |
//! | --- | --- | --- | --- |
//! | `number_format` | `decimals=0, dec_point=".", thousands_sep=","` | `number_format()` | `1234.5 \| number_format(2)` → `1,234.50` |
//! | `php_round` | `precision=0` | `round()`, half away from zero | `3.5 \| php_round` → `4` |
//! | `php_echo` | | `echo $number` | `1.0e20 \| php_echo` → `1.0E+20` |
//! | `ucfirst` | | `ucfirst()` | `"apple" \| ucfirst` → `Apple` |
//! | `php_lcfirst` | | `lcfirst()` | `"Apple" \| php_lcfirst` → `apple` |
//! | `php_ucwords` | `separators=none` | `ucwords()` | `"red-apple" \| php_ucwords("-")` → `Red-Apple` |
//! | `php_strtolower` | | `strtolower()` | `"ÉTÉ" \| php_strtolower` → `ÉtÉ` |
//! | `php_strtoupper` | | `strtoupper()` | `"été" \| php_strtoupper` → `éTé` |
//! | `str_limit` | `limit=100, end="...", preserve_words=false` | `Str::limit()` | `"hello" \| str_limit(3)` → `hel...` |
//! | `str_words` | `words=100, end="..."` | `Str::words()` | `"one two three" \| str_words(2)` → `one two...` |
//! | `str_slug` | `separator="-", language="en"` | `Str::slug()` | `"Café Noir" \| str_slug` → `cafe-noir` |
//! | `str_ascii` | `language="en"` | `Str::ascii()` | `"café" \| str_ascii` → `cafe` |
//! | `str_title` | | `Str::title()` | `"red apple" \| str_title` → `Red Apple` |
//! | `str_headline` | | `Str::headline()` | `"first_name" \| str_headline` → `First Name` |
//! | `str_ucfirst` | | `Str::ucfirst()` | `"été" \| str_ucfirst` → `Été` |
//! | `str_lcfirst` | | `Str::lcfirst()` | `"Été" \| str_lcfirst` → `été` |
//! | `str_upper` | | `Str::upper()` | `"été" \| str_upper` → `ÉTÉ` |
//! | `str_lower` | | `Str::lower()` | `"ÉTÉ" \| str_lower` → `été` |
//! | `str_plural` | `count=2, prepend_count=false` | `Str::plural()` | `"city" \| str_plural(3, true)` → `3 cities` |
//! | `str_singular` | | `Str::singular()` | `"cities" \| str_singular` → `city` |
//! | `plural(word, count)` | Both required | `Str::plural()` without prepending the count | `plural("city", 3)` → `cities` |
//! | `number_format_intl` | `precision=none, max_precision=none` | `Number::format()` | `2.5 \| number_format_intl(0)` → `2` |
//! | `number_file_size` | `precision=0, max_precision=none` | `Number::fileSize()` | `1536 \| number_file_size(1)` → `1.5 KB` |
//! | `number_percentage` | `precision=0, max_precision=none` | `Number::percentage()` | `2.5 \| number_percentage(1)` → `2.5%` |
//! | `number_currency` | `code=config.currency, precision=none` | `Number::currency()` | `42 \| number_currency("EUR")` → `€42.00` |
//! | `number_abbreviate` | `precision=0, max_precision=none` | `Number::abbreviate()` | `1500 \| number_abbreviate(1)` → `1.5K` |
//! | `number_for_humans` | `precision=0, max_precision=none, abbreviate=false` | `Number::forHumans()` | `1500 \| number_for_humans(1)` → `1.5 thousand` |
//! | `number_ordinal` | | `Number::ordinal()` | `21 \| number_ordinal` → `21st` |
//! | `carbon_format` | `format` (required, PHP date letters) | `Carbon::format()` | `"2026-12-03" \| carbon_format("D, M j")` → `Thu, Dec 3` |
//! | `carbon_iso8601` | | `Carbon::toIso8601String()` | `"2026-12-03" \| carbon_iso8601` → `2026-12-03T00:00:00+00:00` |
//! | `carbon_iso_string` | | `Carbon::toISOString()` | `"2026-12-03" \| carbon_iso_string` → `2026-12-03T00:00:00.000000Z` |
//! | `carbon_date_string` | | `Carbon::toDateString()` | `"2026-12-03T16:30:00+01:00" \| carbon_date_string` → `2026-12-03` |
//! | `diff_for_humans` | `other=none, short=false, parts=1, join=false, just_now=false`. See below for keyword options. | `Carbon::diffForHumans()` | `"2026-12-02" \| diff_for_humans("2026-12-03")` → `1 day before` |
//!
//! When both precisions are supplied, `max_precision` wins and removes trailing zeros.
//! For `str_slug`, explicitly passing `language=none` disables transliteration.
//! `php_round` returns a template integer when the rounded value is whole and fits in an
//! `i64`. Use `php_echo` to print a float with PHP's number-to-string rules.
//!
//! ## Relative dates
//!
//! Pass `other` for “before” and “after” wording. Omitting it uses `laravel::now()` for
//! “ago” and “from now”, including the test clock set by `travel` or `freeze_time`.
//! A standalone environment needs an explicit `other`.
//!
//! | Keyword | Default | Effect |
//! | --- | --- | --- |
//! | `syntax` | `"auto"` | Override the wording with `"absolute"`, `"relative_to_now"`, or `"relative_to_other"`. |
//! | `short`, `parts` | `false`, `1` | Use abbreviated units or show more than one unit. |
//! | `join`, `last_glue` | `false`, `none` | `join=true` uses English conjunctions. Pass a string for custom glue and optionally a second string in `last_glue` for the final pair. |
//! | `minimum_unit`, `skip` | `none`, `[]` | Limit the smallest displayed unit or skip a list of units. |
//! | `a_unit` | `false` | Use an article such as “an hour” for a single unit. |
//! | `options` | `0` | Carbon's flags as a bit mask. The boolean flags below add to it. |
//! | `just_now`, `no_zero_diff` | `false` | Use “just now” when equal to the clock or replace a zero difference with one unit. |
//! | `one_day_words`, `two_day_words` | `false` | Enable weekday-relative wording such as “yesterday” and “after tomorrow”. |
//! | `sequential_parts_only` | `false` | Stop at the first missing unit. |
//! | `round`, `ceil`, `floor` | `false` | Round excess parts, in that order of precedence. |
//!
//! ## Values, errors and escaping
//!
//! Null and undefined input render as an empty string. Number filters accept MiniJinja
//! integers and floats, PHP numeric strings, and booleans coerced to `1` or `0`. Integers
//! outside PHP's signed 64-bit range are treated as floats. String filters expect text.
//!
//! Date filters accept ISO date strings and the framework's serialized Jiff dates and
//! date-times. Named zones in brackets are preserved, as are explicit numeric offsets.
//! Values with a `Z` suffix and no named zone are displayed in `FORMATTING_TIMEZONE`.
//! Dates without a time use midnight UTC, and civil date-times use UTC. `carbon_iso_string`
//! returns an empty string where Carbon's ISO conversion returns null (local year zero).
//!
//! Malformed values produce MiniJinja's `InvalidOperation` error. Outputs are ordinary
//! values and follow the environment's autoescaping rules.

#![warn(missing_docs)]

pub use laravel_rust_format_core as core;
pub use laravel_rust_format_core::{Error, ErrorKind, PhpNumber, Result, carbon, number, php, prelude, str};

#[cfg(feature = "minijinja")]
mod filters;
mod provider;

#[cfg(feature = "minijinja")]
pub use filters::register_filters;
pub use provider::{FormattingConfig, FormattingServiceProvider};
