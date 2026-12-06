# Troubleshooting

Look up `ErrorKind`, resource limits and solutions for common rounding, locale feature, PCRE2, date-parsing and MiniJinja escaping issues.

## Error kinds (`laravel_rust_format_core::ErrorKind`)

| `ErrorKind` | When it happens | Fix |
| --- | --- | --- |
| `InvalidArgument` | Invalid format specifier, timezone, locale ID, regex delimiter, zero step in `number::pairs` or invalid date pattern | Validate format/locale inputs before calling or inspect `error.message()` |
| `TypeError` | Incompatible `PhpValue` kind passed to a PHP helper | Convert inputs cleanly with `PhpNumber` / `PhpValue` |
| `ArgumentCountError` | Too few arguments for a `sprintf` / `vsprintf` format string | Supply an argument for every placeholder |
| `JsonException` | Non-finite float, invalid UTF-8 without substitution flag, or depth overflow in `php::json_encode` | Pass `JsonFlags` (such as `JSON_PARTIAL_OUTPUT_ON_ERROR`) or sanitize inputs |
| `ArrayIndexOverflow` | Appending to a `PhpArray` whose highest integer key is `i64::MAX` | Use string keys or bounded indexes |
| `Unsupported` | Requested feature or locale rule set is unavailable (such as a spellout locale without `number-locale-all`, or unsupported ICU rule) | Enable `number-locale-all` on `laravel-rust-format-core` or `carbon-locale-all` |
| `LimitExceeded` | Output exceeded `Limits::max_output_bytes` (default 8 MiB), collection exceeded `max_collection_items` (default 100,000), or regex exceeded `RegexLimits` | Raise `FormattingConfig.limits` / `php::Limits` / `RegexLimits` deliberately or paginate input |
| `WriteFailed` | Output writer failed during `fprintf` / formatting write | Inspect the underlying writer error |

## Common symptoms and fixes

### `number_format(1.005, 2)` and `number::format_with(1.005, Exact(2))` disagree

- **Cause:** `php::number_format` matches PHP's half-away-from-zero rounding (`"1.01"`), whereas `number::format` matches Laravel's ICU `NumberFormatter` half-even rounding (`"1.00"`).
- **Fix:** Use `php::number_format` / `php::round` when matching PHP's `number_format()`, and `number::*` when matching Laravel's `Number::*` ICU helpers.

### Enabling `number-locale-all` on `laravel-rust-format` fails to compile

- **Cause:** `number-locale-all` is a feature of `laravel-rust-format-core` and is not re-exposed as a feature on `laravel-rust-format`.
- **Fix:** Add `laravel-rust-format-core = { version = "0.1", features = ["number-locale-all"] }` directly to `Cargo.toml` alongside `laravel-rust-format`.

### Build fails looking for system `libpcre2`, or older system PCRE2 behaves differently on `/u`

- **Cause:** PCRE2 is always required by `laravel-rust-format-core` even when default features are disabled. Checkout builds default to the bundled PCRE2 10.46, while crates.io consumers link system `libpcre2` via `pkg-config` unless `PCRE2_SYS_STATIC=1` is set.
- **Fix:** Install `libpcre2-dev` on the build machine, or build with `PCRE2_SYS_STATIC=1` to compile the bundled C library. Applications linking system PCRE2 older than 10.43 automatically preserve PHP 8.4 `/u` word rules (`\w`, `\W`, `\b`, `\B`, including nonspacing combining marks such as `يوسُف`) without needing `PCRE2_SYS_STATIC=1`, while still using the linked engine's Unicode tables for other properties. See [Regex parity](parity.md#regex).

### `Pattern::new("[0-9]+")` returns `ErrorKind::InvalidArgument`

- **Cause:** Regex helpers follow PHP's PCRE syntax and require enclosing delimiters (and optional trailing flags), not bare regex patterns.
- **Fix:** Wrap the pattern in delimiters such as `Pattern::new("/[0-9]+/")` or `Pattern::new("#https?://#i")`.

### Currency comparison fails even though the text looks identical

- **Cause:** ICU inserts non-breaking spaces (`\u{a0}`) or narrow no-break spaces (`\u{202f}`) between grouping digits and currency symbols (for example `"1\u{202f}234,50\u{a0}€"` in French).
- **Fix:** Match exact UTF-8 strings (or normalize whitespace only if your UI explicitly strips NBSP). Also pass `IcuData::Icu72` vs `IcuData::Icu76` deliberately to match your target PHP runtime (the crate does not read your host OS's ICU version).

### `number::Locale::parse_float` accepts `"1 234,50 kg"` instead of rejecting trailing text

- **Cause:** Matching PHP's `NumberFormatter::parse()`, localized number parsing reads a valid numeric prefix and stops at trailing units.
- **Fix:** Do not use `number::parse*` as strict whole-field validation; validate input format separately before parsing.

### `str::limit("東京", 2)` returns `"東..."` instead of `"東京"`

- **Cause:** `str::limit` measures PHP's `mb_strwidth` display width (wide CJK characters count as 2 columns), not bytes or Rust `char` count.
- **Fix:** Pass the desired display column width (for example `Limit::new(4)` for two wide characters) to match Laravel's `Str::limit`.

### `carbon::parse` rejects a French or German month name, or `e`/`T` prints `UTC` instead of `+00:00`

- **Cause:** Free-form `carbon::parse` supports PHP's English relative-date grammar (not localized month words), and Jiff normalizes a fixed zero offset (`+00:00`) to `UTC`.
- **Fix:** Parse localized dates with an explicit format or English tokens, and check [Parity](parity.md) for Jiff fixed-offset and tzdata behavior.

### MiniJinja template double-escapes or leaves raw output from `php_e`, `blade_json` or `js_from`

- **Cause:** Most filters return plain strings that MiniJinja autoescapes in HTML, while `php_e`, `blade_json` and `js_from` return pre-escaped/marked strings tailored to specific contexts.
- **Fix:** Place `js_from` and `blade_json` inside `<script>` or quoted JS attributes, and review the safety table in [MiniJinja templates](templates.md).

## Next steps

- Check exact runtime differences in [Parity](parity.md).
- Browse tested examples in the [Cookbook](cookbook.md).

Community package, not affiliated with Laravel.
