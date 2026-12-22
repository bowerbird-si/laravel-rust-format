# laravel-rust-format

<!-- kit:badges -->
[![CI](https://img.shields.io/github/actions/workflow/status/bowerbird-si/laravel-rust-format/ci.yml?branch=main&style=flat&logo=githubactions&logoColor=white&label=CI)](https://github.com/bowerbird-si/laravel-rust-format/actions/workflows/ci.yml) [![status: alpha](https://img.shields.io/badge/status-alpha-orange?style=flat)](#status-and-licence) [![crates.io](https://img.shields.io/crates/v/laravel-rust-format?style=flat&logo=rust&label=crates.io)](https://crates.io/crates/laravel-rust-format) [![docs.rs](https://img.shields.io/docsrs/laravel-rust-format?style=flat&logo=docsdotrs&label=docs.rs)](https://docs.rs/laravel-rust-format) [![PHP parity: core](https://img.shields.io/badge/parity-core%20%C2%B7%20171%2C399%20fixtures-green?style=flat&logo=php)](#php-parity) [![MSRV 1.99](https://img.shields.io/badge/MSRV-1.99-blue?style=flat&logo=rust)](#compatibility) [![unsafe forbidden](https://img.shields.io/badge/unsafe-forbidden-brightgreen?style=flat&logo=rust)](https://github.com/bowerbird-si/laravel-rust-format/blob/main/Cargo.toml) [![Discord](https://img.shields.io/badge/community-Discord-5865F2?style=flat&logo=discord)](https://bowerbird.si/community)
<!-- /kit:badges -->

Rust port of `illuminate/support`’s formatting: Laravel’s `Str`, `Number` and Carbon helpers and PHP’s own formatting functions, byte for byte for the supported inputs. Keep the same slugs, labels, amounts and dates when you move code or templates from PHP.

For example, Rust’s `format!("{:.2}", 1.005)` prints `1.00`. PHP’s `number_format(1.005, 2)` prints `1.01`.

Used in production across multiple projects.

**Contents** [Measured traps](#measured-traps) · [Quick start](#quick-start) · [In a Laravel for Rust app](#in-a-laravel-for-rust-app) · [Relative dates](#relative-dates) · [PHP parity](#php-parity) · [Which helpers should I use?](#which-helpers-should-i-use) · [Compatibility](#compatibility) · [Cargo features](#cargo-features) · [Contributing](#contributing) · [Credits](#credits) · [Status and licence](#status-and-licence) · [Full guide](docs/index.md)

## Measured traps

| Input | Rust or Laravel for Rust | PHP reference and this crate |
| --- | --- | --- |
| Format `1.005` to two places | Rust `format!` → `1.00` | `number_format` → `1.01` |
| Print `0.1 + 0.2` | Rust `Display` → `0.30000000000000004` | PHP `echo` → `0.3` |
| Limit `東京` to two | Framework `Str::limit` → `東京` | Laravel `Str::limit` → `東...` |
| Slugify `Café Mañana & Co.` | Framework `Str::slug` → `café-mañana-co` | Laravel `Str::slug` → `cafe-manana-co` |

## Quick start

Use `laravel-rust-format-core` for the standalone Rust functions. Create a project with `cargo new formatting-demo`, then run `cargo add laravel-rust-format-core@0.4 jiff`. The `Cargo.toml` looks like this.

```toml
[package]
name = "formatting-demo"
version = "0.1.0"
edition = "2024"
rust-version = "1.99"

[dependencies]
laravel-rust-format-core = "0.4"
jiff = "1"
```

Save this as `src/main.rs` and run `cargo run`.

```rust
use laravel_rust_format_core::{carbon, number, php, str};

fn main() -> laravel_rust_format_core::Result<()> {
    assert_eq!(format!("{:.2}", 1.005), "1.00");
    assert_eq!(php::number_format(1.005, 2)?, "1.01");
    assert_eq!(php::echo(0.1 + 0.2), "0.3");

    assert_eq!(str::limit("東京", 2), "東...");
    assert_eq!(str::slug("Café Mañana & Co."), "cafe-manana-co");
    assert_eq!(str::plural("criterion", 2), "criteria");

    assert_eq!(number::file_size(1000), "1 KB");
    assert_eq!(number::currency(1234.5, "JPY").as_deref(), Some("¥1,234"));

    let date: jiff::Timestamp = "2026-12-03T14:30:07Z".parse().unwrap();
    assert_eq!(carbon::format(date, "l jS F")?, "Thursday 3rd December");
    println!("{}", carbon::format(date, "l jS F")?);
    Ok(())
}
```

| Module | What it covers |
| --- | --- |
| [`php`](docs/php-functions.md) | `number_format`, `round`, `echo`, PHP value casts and equality, arrays, `sprintf`, JSON, string operations, escaping, URL encoding and Base64 |
| [`str`](docs/strings.md) | Display-width and word limits, Unicode case, transliteration, slugs, English inflection, search, transformations, PCRE, Markdown and random identifiers |
| [`number`](docs/numbers.md) | localized decimals, currencies and percentages, plus English parsing, spellout, ordinals and range helpers |
| [`carbon`](docs/dates.md) | PHP date letters, Carbon string conversions, calendar arithmetic, localized dates and relative time |

## In a Laravel for Rust app

For a Laravel for Rust app, install the `laravel-rust-format` adapter. It provides the MiniJinja bindings and re-exports the Rust modules. Run `cargo add laravel-rust-format@0.4`, or add this line to the app’s `Cargo.toml`.

```toml
[dependencies]
laravel-rust-format = "0.4"
```

Register the provider once in the application builder in `src/app.rs`.

```rust,ignore
use laravel::Application;
use laravel_rust_format::FormattingServiceProvider;

let _builder = Application::configure().with_providers(|providers| {
    providers.add(FormattingServiceProvider);
});
```

Then write templates the way you wrote Blade:

```jinja
<p>{{ city.score|number_format(1) }} · {{ sources|length }} {{ "source"|str_plural(sources|length) }}</p>
<p>{{ post.summary|str_limit(40) }}</p>
<a href="#{{ section.name|str_slug }}">{{ section.type|str_headline }}</a>
<small>{{ file.bytes|number_file_size(precision=1) }} · {{ price|number_currency("EUR") }} · {{ post.published_at|carbon_format("M j, Y") }} · {{ post.published_at|diff_for_humans }}</small>
```

With `score = 4.25`, three sources, `name = "São Tomé & Príncipe"`, `type = "golden_visa"`, 2,621,440 bytes, a price of `1234.5`, and a post published a month ago, that renders:

```html
<p>4.3 · 3 sources</p>
<p>São Tomé and Príncipe: cost of living, v...</p>
<a href="#sao-tome-principe">Golden Visa</a>
<small>2.5 MB · €1,234.50 · Nov 3, 2026 · 1 month ago</small>
```

The clock helpers `now()`, `time()`, `php_date("Y")`, and `diff_for_humans` with no comparison date follow the Laravel clock, including `app.travel(..)` and frozen clocks. Set `FORMATTING_CURRENCY` (default `USD`) or `FORMATTING_TIMEZONE` (default `UTC`) for display defaults. `FORMATTING_MAX_OUTPUT_BYTES` and `FORMATTING_MAX_COLLECTION_ITEMS` configure template output budgets. See the [template reference](docs/templates.md) and [provider configuration](docs/laravel-integration.md).

## Relative dates

Carbon has two wordings, and the API keeps them apart: relative to the clock, and relative to another date.

```rust
use laravel_rust_format_core::carbon::{self, DiffForHumans, Relative};

let now: jiff::ZonedDateTime = "2026-12-03T14:30:00+00:00[UTC]".parse().unwrap();
let created: jiff::ZonedDateTime = "2026-11-03T14:30:00+00:00[UTC]".parse().unwrap();
let soon: jiff::ZonedDateTime = "2027-01-02T14:30:00+00:00[UTC]".parse().unwrap();
let seen: jiff::ZonedDateTime = "2026-12-03T12:00:00+00:00[UTC]".parse().unwrap();

// $created->diffForHumans()
assert_eq!(carbon::diff_for_humans(&created, Relative::Now(now.clone())).unwrap(), "1 month ago");
// Carbon counts calendar months: 30 days ahead is still weeks.
assert_eq!(carbon::diff_for_humans(&soon, Relative::Now(now.clone())).unwrap(), "4 weeks from now");
// $created->diffForHumans($soon)
assert_eq!(carbon::diff_for_humans(&created, Relative::To(&soon)).unwrap(), "1 month before");
// diffForHumans(short: true), and parts: 2 with join
assert_eq!(DiffForHumans::new().short().apply(&seen, Relative::Now(now.clone())).unwrap(), "2h ago");
assert_eq!(DiffForHumans::new().parts(2).join().apply(&seen, Relative::Now(now)).unwrap(), "2 hours and 30 minutes ago");
```

## PHP parity

PHP is the oracle: every case is checked against output that PHP itself generates. Both Markdown helpers match the full fixture suite, with zero recorded differences across 750 block and 748 inline cases.

<!-- kit:parity -->
Follows [illuminate/support](https://github.com/illuminate/support) 13.39.0 (commit `3802ddec536f`).

| Parity level | Abilities | Covered | Diverged | Planned | PHP fixtures | Last verified |
| --- | --- | --- | --- | --- | --- | --- |
| core | 483 | 467 | 13 | 3 | 171,399 | 2026-12-07 |

Fixtures are generated by PHP itself: PHP 8.4.27, doctrine/inflector 2.1.1, illuminate/support 13.39.0, league/commonmark 2.10.7, nesbot/carbon 3.15.1, ramsey/uuid 4.9.4, symfony/uid 8.1.9, voku/portable-ascii 2.1.1.

Every ability is listed in [`parity.toml`](https://github.com/bowerbird-si/laravel-rust-format/blob/main/parity.toml), with the tests that cover it or the reason it differs.
<!-- /kit:parity -->

PHP runs the cases in [`conformance/cases/`](conformance/cases/) against pinned Composer packages. The core compares its results with the generated fixtures, including raw string bytes and exact float bits. The [parity guide](docs/parity.md) lists runtime differences and explains where the test harness adapts comparisons.

Case counts from the checked-in fixtures.

| Group | `php8.4-icu72` | `php8.4-icu76` | `php8.5-icu76` |
| --- | ---: | ---: | ---: |
| `arr` | 250 | 250 | 250 |
| `carbon_calendar` | 5404 | 5404 | 5404 |
| `carbon_diff` | 2320 | 2320 | 2320 |
| `carbon_format` | 673 | 673 | 673 |
| `carbon_interval` | 520 | 520 | 520 |
| `carbon_locale` | 1868 | 1868 | 1868 |
| `carbon_period` | 166 | 166 | 166 |
| `number` | 1110 | 1110 | 1110 |
| `number_ext` | 10837 | 10837 | 10837 |
| `number_parse` | 1255 | 1255 | 1255 |
| `number_spell` | 5023 | 5023 | 5023 |
| `php` | 2348 | 2348 | 2348 |
| `php_json` | 1009 | 1009 | 1009 |
| `php_sprintf` | 1733 | 1733 | 1733 |
| `php_strings` | 2774 | 2774 | 2774 |
| `php_strtotime` | 3162 | 3162 | 3162 |
| `php_values` | 1869 | 1869 | 1869 |
| `realworld` | 1484 | 1484 | 1484 |
| `str_ascii` | 629 | 629 | 629 |
| `str_case` | 1573 | 1573 | 1573 |
| `str_pattern` | 2431 | 2431 | 2431 |
| `str_plural` | 2138 | 2138 | 2138 |
| `str_search` | 3335 | 3335 | 3335 |
| `str_stringable` | 925 | 925 | 925 |
| `str_transform` | 2277 | 2277 | 2277 |
| `value` | 20 | 20 | 20 |
| **Total** | 57133 | 57133 | 57133 |

### Differences from PHP

- Jiff normalizes a fixed zero offset to UTC, which can change the timezone-name tokens.
- The explicit UUIDv7 generator advances its entropy by one within a millisecond. Ramsey can use random increments.
- Laravel's global factory hooks for random strings, UUIDs and ULIDs are not ported.
  This includes the factory, sequence and reset methods for each family, plus
  `freezeUuids` and `freezeUlids`. Use a scoped `StrGenerator` for deterministic entropy.

See [Parity](docs/parity.md) for the recorded runtime and output differences.

## Which helpers should I use?

| Use | When |
| --- | --- |
| Laravel for Rust’s `Str` trait | You want native Rust string helpers. Its `limit` counts Unicode scalars and its `slug` keeps accented letters. |
| Laravel for Rust’s `date` and `for_humans` | You use strftime patterns such as `%Y-%m-%d` and prefer the framework’s wording, such as `in 2 hours`. |
| This crate’s `php` value helpers | A migrated template needs PHP truthiness, loose equality, casting, formatting or JSON bytes. New Rust code can use native Rust semantics. |
| This crate’s `str` and `carbon` helpers | You need Laravel’s display width or transliteration, PHP patterns such as `Y-m-d`, `Carbon::parse` and `createFromFormat`, or Carbon wording such as `2 hours from now` in any of Carbon’s languages. The MiniJinja date filters are `carbon_format`, `carbon_parse` and `diff_for_humans`. |
| This crate’s `js::from` and `php::json_encode_with` | A Blade template used `@js`, `Js::from` or `@json` with flags or a depth. The filters are `js_from` and `blade_json`. |
| This crate’s `number::Locale` | You need Laravel’s `Number` output with a locale’s separators, including file sizes and abbreviations such as `1,25K`. |
| This crate’s `str::of` | You port a `str($x)->…` chain: `Stringable` chains Laravel’s `Str` methods and borrows until a method must allocate. |
| This crate’s `carbon::Interval`, `carbon::Period` and `php::strtotime` | You format a `CarbonInterval` or `CarbonPeriod`, or parse free-form dates such as `next friday` with an explicit clock. |

## Compatibility

<!-- kit:compatibility -->
| Crate | Framework | Lowest supported | Latest tested | MSRV |
| --- | --- | --- | --- | --- |
| `laravel-rust-format-core` | none | — | — | 1.99 |
| `laravel-rust-format` | `laravel-rust` 0.5 | 0.5.0 | 0.5.0 | 1.99 |
<!-- /kit:compatibility -->

- **Rust** 1.99 minimum, edition 2024. Date inputs use Jiff 1.
- **Laravel for Rust** `>=0.5.0, <0.6` for the adapter. The core works independently.
- **PHP reference** PHP 8.4.27 with ICU 72.1 is the normative reference. CI regenerates its fixtures in the digest-pinned PHP image. PHP 8.4 and 8.5 with ICU 76.1 are checked too. The default number data is ICU 72.1. Select `IcuData::Icu76` to match ICU 76.1.
- **Locale** Number formatting accepts ICU locale IDs. Parsing and spellout target English. Carbon includes 28 locales by default. String inflection is English, and transliteration has language-specific tables.
- **PCRE2** The tested bundled build uses PCRE2 10.46. PHP builds can use different Unicode tables. See [Parity](docs/parity.md).

## Cargo features

| Feature | Default | Enables |
| --- | --- | --- |
| `markdown` | On | `str::markdown` and `str::inline_markdown` with Comrak |
| `random` | On | Random strings, passwords, UUIDs and ULIDs with `getrandom` |
| `serde_json` | Off | PHP value views and conversions for `serde_json::Value` |
| `carbon-locale-all` | Off | All 824 Carbon locale codes. The core always includes 28. |

PCRE2 stays required in core builds. Set `PCRE2_SYS_STATIC=1` to compile the bundled C library with a C toolchain. A core dependency with `default-features = false` drops Comrak and `getrandom`.

The adapter enables `minijinja`, `markdown` and `random` by default and forwards the four core features above. Set `default-features = false, features = ["minijinja"]` to keep template registration without Markdown or random helpers.

Start with the [guide](docs/index.md), look up a [PHP or Blade call](docs/migrating-from-php.md), or find a [MiniJinja filter](docs/templates.md).

<!-- kit:related -->
## Related packages

- [`laravel-go-format`](https://github.com/bowerbird-si/laravel-go-format) ([docs](https://oss.bowerbird.si/go-format/)): the Go version of this package.
- [`oxblade`](https://github.com/bowerbird-si/oxblade) ([docs](https://oss.bowerbird.si/oxblade/)): the Blade template engine for Rust with built-in formatting helpers.
- [`laravel-rust-credit-card`](https://github.com/bowerbird-si/laravel-rust-credit-card) ([docs](https://oss.bowerbird.si/credit-card/)): credit card validation paired with currency formatting at checkout.
<!-- /kit:related -->

## Contributing

Issues and pull requests are welcome, of any size: bug reports, failing test cases, docs fixes, new
features. Contributions written with AI coding agents are welcome too; please say what you checked. Run
`scripts/kit ci` before opening a pull request, and see [CONTRIBUTING.md](CONTRIBUTING.md). If you aren't
sure, open an issue first.

## Credits

- **Laravel** supplies the behavior of `Illuminate\Support\Str`, `Number` and `Pluralizer` (MIT). This port exposes typed Rust functions with English number and inflection defaults. [laravel/framework](https://github.com/laravel/framework)
- **Carbon** supplies the calendar, formats and relative-time translations (MIT). The Rust core uses Jiff and takes a clock instant explicitly. The generated Carbon locale tables credit the authors of each language file. [Translation credits](crates/core/src/carbon/locale/data.rs) · [Extended translation credits](crates/core/src/carbon/locale/data_all.rs) [briannesbitt/Carbon](https://github.com/briannesbitt/Carbon)
- **Doctrine Inflector** supplies the English inflection rules (MIT). The port generates Rust tables for those rules. [doctrine/inflector](https://github.com/doctrine/inflector)
- **Portable ASCII** supplies transliteration tables for `Str::ascii` and `Str::slug` (MIT). The port generates Rust tables from its data. [voku/portable-ascii](https://github.com/voku/portable-ascii)

- **League CommonMark**, **Ramsey UUID** and **Symfony UID** supply reference behavior in the PHP oracle. Comrak renders Markdown and the core builds the identifiers in Rust. [league/commonmark](https://github.com/thephpleague/commonmark) · [ramsey/uuid](https://github.com/ramsey/uuid) · [symfony/uid](https://github.com/symfony/uid)

## Status and licence

Alpha: the API can still change between 0.x minor releases (see [CHANGELOG.md](CHANGELOG.md)). Maintenance status: active.

This project uses the [MIT licence](LICENSE). See [NOTICE](NOTICE) for upstream notices, including the Unicode data licence. Community package, not affiliated with Laravel.
