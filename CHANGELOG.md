# Changelog

All notable changes to this project will be documented here.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project follows [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.5.0] - 2026-12-27

Requires `laravel-rust` 0.7 (was 0.5).

### Changed

- **Breaking:** requires `laravel-rust` 0.7 (was 0.5).

### Migration from 0.4

Update both dependencies if you use the Laravel adapter.

Before:

```toml
[dependencies]
laravel-rust = "0.5"
laravel-rust-format = "0.4"
```

After:

```toml
[dependencies]
laravel-rust = "0.7"
laravel-rust-format = "0.5"
```

If you use only `laravel-rust-format-core`, update it to `"0.5"`. The core crate remains independent of Laravel.

## [0.4.0] - 2026-12-22

Requires `laravel-rust` 0.5 (was 0.4).

### Changed

- **Breaking:** requires `laravel-rust` 0.5 (was 0.4).

### Added

- A Discord community badge, a "Questions and help" contact in the issue chooser and `SUPPORT.md`.

### Fixed

- The install commands in the README and the guides name the current crate versions.

### Migration from 0.3

Update both dependencies if you use the Laravel adapter.

Before:

```toml
[dependencies]
laravel-rust = "0.4"
laravel-rust-format = "0.3"
```

After:

```toml
[dependencies]
laravel-rust = "0.5"
laravel-rust-format = "0.4"
```

If you use only `laravel-rust-format-core`, update it to `"0.4"`. The core crate remains independent of Laravel.

## [0.3.0] - 2026-12-17

Requires `laravel-rust` 0.4 (was 0.3).

### Changed

- **Breaking:** requires `laravel-rust` 0.4 (was 0.3).

### Migration from 0.2

Update both dependencies if you use the Laravel adapter.

Before:

```toml
[dependencies]
laravel-rust = "0.3"
laravel-rust-format = "0.2"
```

After:

```toml
[dependencies]
laravel-rust = "0.4"
laravel-rust-format = "0.3"
```

If you use only `laravel-rust-format-core`, update it to `"0.3"`. The core crate remains independent of Laravel.

## [0.2.0] - 2026-12-11

Requires `laravel-rust` 0.3 (was 0.2).

### Changed

- **Breaking:** requires `laravel-rust` 0.3 (was 0.2). The standalone core still has no framework dependency.

### Migration from 0.1

Update the framework and adapter together. No changes are needed to provider registration or
filter calls.

Before:

```toml
[dependencies]
laravel-rust = "0.2"
laravel-rust-format = "0.1"
```

After:

```toml
[dependencies]
laravel-rust = "0.3"
laravel-rust-format = "0.2"
```

If you use the core directly, change `laravel-rust-format-core` to `"0.2"`. It does not need Laravel.

## [0.1.7] - 2026-12-07

### Fixed

- Markdown and inline Markdown match Laravel's GFM bare URL and email parsing, including links
  with underscores, quoted URL boundaries, punctuation, and Unicode hrefs. All 750 block and
  748 inline fixtures now match, with no recorded differences.

## [0.1.6] - 2026-12-07

### Fixed

- Markdown and inline Markdown leave a bare URL after a literal opening angle bracket unlinked when
  it is not a valid CommonMark autolink (example 602).
- Markdown preserves tabs before line breaks where Laravel does, including the tab before an inline
  soft break in CommonMark example 082.

## [0.1.5] - 2026-12-07

### Fixed

- Fix the Comrak 1.x regression in v0.1.4 that split GFM table cells at escaped pipes
  after an even run of backslashes (for example, `a\\|b`). Both `Str::markdown` and
  `Str::inlineMarkdown` now match Laravel’s League CommonMark handling of escaped
  pipes in table rows. Escape mode also preserves quotes when displaying raw HTML as text,
  as League CommonMark does.

## [0.1.4] - 2026-12-07

### Changed

- Publish the Comrak 1 upgrade from `v0.1.3` as `v0.1.4`. The `v0.1.3` tag exists on GitHub but was
  never published to crates.io; `v0.1.4` has the same crate contents.

## [0.1.3] - 2026-12-07

_Tagged on GitHub only; never published to crates.io. Published as `0.1.4`._

### Changed

- Upgrade the optional Markdown dependency to Comrak 1 so applications can share it with
  `laravel-rust-markdown-core`. Numeric references to U+E000 now render as in PHP.

## [0.1.2] - 2026-12-06

### Fixed

- Restore the pinned PHP 8.4 `/u` word rules so `\w` includes nonspacing combining marks and
  word boundaries agree. Checkout builds default to bundled PCRE2, and consumers linking system
  PCRE2 older than 10.43 get the same word rules without changing build settings. For example,
  `/\w+/u` matches `يوسُف` as one word.

### Documentation

- Record all 11 global `Str` factory, sequence and freeze hooks as intentional differences in
  `parity.toml`. Rust keeps generator state local instead of exposing global overrides (#44).

## [0.1.1] - 2026-12-04

### Added

- Laravel's fluent `Stringable` (`str::of`), PHP's `preg_split` (`php::preg_split`, `Pattern::split`) on the bounded PCRE2 policy, and `sscanf`-style `str::scan`.
- Localized number parsing (`Number::parse`, `parseInt`, `parseFloat`), spellout and ordinals on `number::Locale`, from ICU's own rule-based number format rules. 43 locales are included by default and the `number-locale-all` feature adds the rest.
- PHP 8.4 rounding modes (`php::round_with` with `RoundingMode`), Laravel's `Arr::join` and `Collection::join` (`arr` module), `printf`, `vprintf` and `fprintf` writing to a sink, and `php::json_encode_bytes`.
- Carbon intervals and periods: `carbon::Interval` (`CarbonInterval` specs, cascade, totals, `format` and `forHumans`), `carbon::diff` returning an interval, `carbon::Period` with bounded iteration, `shift_timezone` and locale-aware week helpers.
- `php::strtotime`, `php::date_create` and `carbon::modify`, sharing `carbon::parse`'s grammar, now extended to PHP's documented date formats, with an explicit clock.
- MiniJinja filters: `arr_join`, `php_round(mode=)`, `str_split`, `str_scan`, `str_to_boolean`, `interval_for_humans`, `php_strtotime` and `carbon_modify`, and localized `number_spell` and `number_ordinal`.

## [0.1.0] - 2026-12-04

First release. Requires `laravel-rust` 0.2 for the adapter; the core has no framework dependency. Minimum Rust 1.99.

### Added

- `laravel-rust-format-core`, framework-independent Rust functions that reproduce PHP, Laravel and Carbon formatting byte for byte for the supported inputs:
  - **PHP:** `number_format`, `round`, `echo`-style float printing, value views and ordered arrays, truthiness, loose equality, scalar casts, `sprintf`, `json_encode` with flags and depth, string and mbstring functions, HTML entities and tag stripping, URL and Base64 codecs, and query building.
  - **Strings (`Str`):** limits, Unicode case, Portable ASCII transliteration, slugs, English inflection, search, transforms, `append`/`prepend`, PCRE patterns with resource limits, GitHub-flavoured Markdown, and random strings, passwords, UUIDs and ULIDs.
  - **Numbers (`Number`):** formatting, file sizes, percentages, currencies, abbreviations, ordinals, spellout and range helpers in English, and decimal, percentage, currency, file-size and abbreviation output for ICU locales through `number::Locale`.
  - **Dates (Carbon on Jiff 1):** PHP `date()` letters, the `to*String` conversions, `diffForHumans` with all its options in 28 default locales (824 with `carbon-locale-all`), calendar arithmetic and comparisons, localized formats, and parsing (`parse`, `createFromFormat`, `createFromTimestamp`). Every clock is passed explicitly.
  - **Blade output:** `Js::from` / `@js` and `@json`.
- `laravel-rust-format`, the Laravel for Rust adapter: a service provider, template configuration and MiniJinja filters for the helpers above, with normal autoescaping and output limits.
- Conformance fixtures generated by PHP itself: PHP 8.4.27 with ICU 72.1 (normative, regenerated in CI from the pinned production image) and PHP 8.4 and 8.5 with ICU 76.1, about 44,000 cases per runtime. ICU 72.1 number data is the default.
- A guide with API examples, migration tables from PHP and Blade, and the runtime parity notes.

[Unreleased]: https://github.com/bowerbird-si/laravel-rust-format/compare/v0.5.0...HEAD
[0.5.0]: https://github.com/bowerbird-si/laravel-rust-format/compare/v0.4.0...v0.5.0
[0.4.0]: https://github.com/bowerbird-si/laravel-rust-format/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/bowerbird-si/laravel-rust-format/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/bowerbird-si/laravel-rust-format/compare/v0.1.7...v0.2.0
[0.1.2]: https://github.com/bowerbird-si/laravel-rust-format/compare/v0.1.1...v0.1.2
[0.1.1]: https://github.com/bowerbird-si/laravel-rust-format/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/bowerbird-si/laravel-rust-format/releases/tag/v0.1.0
