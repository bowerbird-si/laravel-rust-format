# laravel-rust-format

PHP Laravel's formatting helpers for Rust with byte-for-byte PHP parity. Two crates:

- `crates/core` (`laravel-rust-format-core`): the functions. No framework dependency; depends on `jiff` 1.
- `crates/laravel` (`laravel-rust-format`): the Laravel for Rust adapter (service provider, config,
  MiniJinja filters). Depends on `laravel-rust` `0.1` with `default-features = false`.

## Rules

- **PHP is the oracle.** Every public function has conformance cases in `conformance/cases/` and
  PHP-generated fixtures in `conformance/expected/`. Never edit expected files by hand; run
  `conformance/generate.sh <group>`. A function without conformance cases is not done.
- **Implement from behaviour, not from php-src.** Do not translate PHP's C source line by line (PHP
  License 3.01). Laravel, Carbon, doctrine/inflector and voku/portable-ascii are MIT: porting their
  PHP code or generating tables from their data is fine, with the notice in `NOTICE` and a
  provenance header in the generated file (source, version, licence).
- **Generated tables** are produced by scripts in `conformance/tools/` from pinned upstream sources,
  and committed. Do not hand-edit them.
- **Naming.** Rust functions are Laravel's names in `snake_case` in a module named after the PHP class
  (`str::limit`, `number::file_size`, `carbon::diff_for_humans`); PHP core functions sit in `php`.
  Laravel's defaults are the short form; a builder takes the rest. No extension traits on `&str`
  (they would clash with the framework's `Str` trait).
- **Numbers** take `impl Into<PhpNumber>` so ints and floats keep PHP's distinction.
- **Dates** are Jiff 1 types (`ZonedDateTime`, `Timestamp`, `civil::Date`). Never read the system clock
  in the core; take `now` as an argument.
- **Docs.** Every public item has a doc comment with the PHP equivalent and a doctest. User docs live
  in `docs/` and the README; keep them in step with the code.
- `cargo fmt`, `cargo clippy --all-targets -- -D warnings` and `cargo test` must pass. MSRV 1.99, edition 2024.
- CI runs on GitHub-hosted runners (`ubuntu-24.04`), not Jog: `bowerbird-si` package repositories use GitHub Actions directly (the owner, 2026-12-04). Actions stay pinned by full SHA with a version comment; no repository secrets. The `production-runtime` job regenerates every fixture in Nomad production's pinned PHP 8.4 / ICU 72 image.
- Work on a branch and open a pull request; `main` only moves through PRs.

## Layout

| Path | What |
| --- | --- |
| `crates/core/src/php/` | `number_format`, `round`, `echo`, `ucfirst`, `strtolower`, `strtoupper` |
| `crates/core/src/str/` | `limit`, `words`, case functions, `slug`, `ascii`, `plural`, `singular` |
| `crates/core/src/number/` | `Number::*` in English |
| `crates/core/src/carbon/` | `format`, `to_*_string`, `diff_for_humans` |
| `crates/core/tests/conformance_<group>.rs` | conformance tests, one file per group |
| `crates/laravel/src/` | service provider, config, MiniJinja filters |
| `conformance/` | the PHP oracle (see its README) |
| `docs/` | user documentation |
