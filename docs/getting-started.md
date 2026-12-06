# Getting started

Install `laravel-rust-format-core` for standalone Rust formatting or `laravel-rust-format` for the Laravel for Rust service provider and MiniJinja filters.

## Choose a crate and features

For a Laravel for Rust application:

```toml
[dependencies]
laravel-rust-format = "0.1"
```

For standalone Rust code without Laravel:

```toml
[dependencies]
laravel-rust-format-core = "0.1"
```

- **Default features:** `laravel-rust-format-core` enables `markdown` and `random`; `laravel-rust-format` enables `minijinja`, `markdown` and `random`.
- **Optional features:** `serde_json` and `carbon-locale-all` (expands Carbon relative-date locales from 28 to 824) can be enabled on either crate.
- **Extended number spellout locales (`number-locale-all`):** `number-locale-all` lives on `laravel-rust-format-core` and is **not** forwarded by `laravel-rust-format` in 0.1.1. If you use the adapter and need spellout/ordinal rule sets beyond the 43 bundled default locales, also add `laravel-rust-format-core = { version = "0.1", features = ["number-locale-all"] }` to `Cargo.toml`.
- **PCRE2 build:** PCRE2 is required even with default features disabled. Set `PCRE2_SYS_STATIC=1` to build the bundled C library instead of linking a system `libpcre2`.

## Format a number and a label

The modules follow their PHP equivalents (`php`, `str`, `number`, `carbon`, `arr`, `js`). Rust uses snake case and preserves integer vs float types at the call site:

```rust
use laravel_rust_format_core::{php, str};

let amount = php::number_format(1234.5, 2)?; // "1,234.50"
let label = str::plural_with_count("city", 3); // "3 cities"

assert_eq!(amount, "1,234.50");
assert_eq!(label, "3 cities");
```

Use builders for options such as Laravel's `preserveWords`:

```rust
use laravel_rust_format_core::str::Limit;

let summary = Limit::new(8).end("…").preserve_words().apply("Visit Lisbon");
assert_eq!(summary, "Visit…");
```

## Use the helpers from a MiniJinja view

[Register `FormattingServiceProvider`](laravel-integration.md) and call the filters directly in templates:

```jinja
{{ 1234.5|number_format(2) }} {# 1,234.50 #}
{{ "city"|str_plural(3) }} {# cities #}
```

The adapter re-exports the entire core at `laravel_rust_format::core`, along with root module re-exports and `prelude::*`.

## Next steps

- Explore [PHP functions](php-functions.md), [Strings](strings.md), [Numbers](numbers.md) and [Dates](dates.md).
- Copy tested multi-step examples from the [Cookbook](cookbook.md).
- Check [Troubleshooting](troubleshooting.md) for rounding, PCRE2, locale and escaping pitfalls.

Community package, not affiliated with Laravel.
