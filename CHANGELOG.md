# Changelog

All notable changes to this project will be documented here.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project follows [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

Initial release contents for 0.1.0.

### Added

- Framework-independent Rust crate for PHP numeric rounding, formatting, printing and ASCII case helpers.
- PHP value views and ordered arrays, truthiness, loose equality, scalar casts, `sprintf` and Blade-compatible `json_encode`. The optional core `serde_json` feature borrows JSON values directly.
- Laravel string limits, Unicode case, Portable ASCII transliteration, slugs and English inflection.
- English Laravel number formatting, file sizes, percentages, currencies, abbreviations, ordinals and range helpers.
- PHP date letters and Carbon string conversions and relative-time options on Jiff 1.
- Laravel for Rust adapter with a service provider, template configuration and MiniJinja filters.
- Conformance fixtures for PHP 8.4.27 with ICU 72.1 (normative, generated in CI from the pinned production image) and for PHP 8.4 and 8.5 with ICU 76.1. ICU 72.1 currency data is the default.
- API examples, migration tables and the runtime parity guide.

### Changed

- `php::echo` accepts all supported PHP value kinds. Primitive numeric calls and `PhpNumber` calls retain their behavior. A generic caller bounded by `Into<PhpNumber>` can explicitly convert to `PhpNumber` before calling `echo`.

[Unreleased]: https://github.com/bowerbird-si/laravel-rust-format
