# Changelog

All notable changes to this project will be documented here.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project follows [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

Initial release contents for 0.1.0. The adapter requires `laravel-rust` 0.2.

### Added

- Framework-independent Rust crate for PHP numeric rounding, formatting, printing and ASCII case helpers.
- PHP value views and ordered arrays, truthiness, loose equality, scalar casts, `sprintf` and Blade-compatible `json_encode`. The optional core `serde_json` feature borrows JSON values directly.
- Laravel string limits, Unicode case, Portable ASCII transliteration, slugs and English inflection.
- English Laravel number formatting, file sizes, percentages, currencies, abbreviations, ordinals and range helpers.
- PHP date letters and Carbon string conversions and relative-time options on Jiff 1.
- Laravel string search, transforms, PCRE patterns, GFM Markdown and random strings and identifiers.
- Localized decimal, percentage and currency output, English spellout, and ICU-compatible English parsing.
- Carbon calendar arithmetic, comparisons and localized formats in 28 default locales. The optional `carbon-locale-all` feature includes all 824 locale codes.
- PHP string and mbstring operations, HTML entities and tag stripping, URL and Base64 codecs, and query building.
- MiniJinja filters for the new template-facing helpers, with normal autoescaping.
- Laravel for Rust adapter with a service provider, template configuration and MiniJinja filters.
- Conformance fixtures for PHP 8.4.27 with ICU 72.1 (normative, generated in CI from the pinned production image) and for PHP 8.4 and 8.5 with ICU 76.1. ICU 72.1 number data is the default.
- API examples, migration tables and the runtime parity guide.
- `js::from` (Laravel's `Js::from` and `@js`) and `php::json_encode_with` with `JsonFlags`, the depth limit and partial output.
- Carbon parsing: `carbon::parse`, `create_from_format`, `create_from_format_with_now` and `create_from_timestamp`, plus `to_date_time_string_with` with `DateTimePrecision` and `to_iso_string_keep_offset`.
- Localized `DiffForHumans` with parts, joins, short forms and the other options.
- `number::Locale::file_size`, `abbreviate` and `for_humans`.
- `str::append` and `str::prepend`, and a builder for `MarkdownOptions`.
- MiniJinja filters for these APIs: `js_from`, `carbon_parse`, `carbon_create_from_format`, `carbon_date_time_string`, `carbon_iso_string(keep_offset=true)`, localized `diff_for_humans`, `number_file_size`, `number_abbreviate` and `number_for_humans` with `locale=`, and `str_append` and `str_prepend`. `number_currency` falls back to the configured currency.

### Changed

- Core builds include the string, number, PHP and Carbon modules by default. The former development features are gone. Use `default-features = false` to omit the `markdown` and `random` APIs and their dependencies. PCRE2 is required.
- PHP width measurement and Laravel string limits use one PHP 8.4 mbstring table.
- English and localized Carbon relative times share the same interval selection.
- `php::echo` accepts all supported PHP value kinds. Primitive numeric calls and `PhpNumber` calls retain their behavior. A generic caller bounded by `Into<PhpNumber>` can explicitly convert to `PhpNumber` before calling `echo`.
- `CarbonInput::to_zoned_datetime` returns `Result<ZonedDateTime>`. Carbon formatters, string conversions, relative times, calendar comparisons and properties propagate errors for civil values outside Jiff’s UTC timestamp range.
- PHP `number_format` and the default padding and wrapping helpers return `Result`. Padding, repetition, wrapping, masking and other size-driven helpers check output sizes and report allocation failures.
- PHP value conformance compares exception categories from the Rust error kinds.
- The randomized comparison and the adapter guide moved from drafts into the guide.
- Fixture tests require every case ID on all three supported runtimes. The manually run compatibility workflow compares PHP outputs by case ID and reports runtime metadata changes separately.

### Fixed

- MiniJinja’s `php_round` preserves floats, including signed zero and the scientific notation used by PHP’s `echo`.
- `htmlspecialchars` applies document-specific numeric-reference rules when using `ENT_DISALLOWED` with double encoding disabled.
- `PhpArray` uses an index for key lookup and replacement while preserving iteration order.
- Recorded the Comrak U+E000 numeric-entity difference in the Markdown conformance registry.

[Unreleased]: https://github.com/bowerbird-si/laravel-rust-format
