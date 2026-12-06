# laravel-rust-format

Laravel's formatting helpers, Carbon dates and PHP formatting functions for Rust and MiniJinja, checked byte for byte against PHP 8.4/8.5 and ICU 72/76.

Use `laravel-rust-format-core` in any Rust project with zero framework dependencies, or use `laravel-rust-format` for the Laravel for Rust service provider and MiniJinja template filters.

## Start

| If you want to… | Read |
| --- | --- |
| Install the crate, choose features and format your first values | [Getting started](getting-started.md) |

## Guides

| If you want to… | Read |
| --- | --- |
| Port PHP values, rounding, string functions, JSON and Blade JavaScript | [PHP functions](php-functions.md) |
| Keep PHP slugs, display-width limits, regex, Markdown and identifiers | [Strings](strings.md) |
| Format localized numbers, currencies, percentages, spellout and parsing | [Numbers](numbers.md) |
| Parse dates, apply PHP format tokens, intervals, periods and relative times | [Dates](dates.md) |
| Look up every MiniJinja filter, function and escaping rule | [MiniJinja templates](templates.md) |
| Register `FormattingServiceProvider`, configure defaults and freeze clocks | [Laravel integration](laravel-integration.md) |

## Cookbook

| If you want to… | Read |
| --- | --- |
| Copy tested recipes for PHP invoices, French locales, CJK excerpts, regex import, DST schedules and MiniJinja views | [Cookbook](cookbook.md) |

## Reference

| If you want to… | Read |
| --- | --- |
| Look up `ErrorKind`, `Limits` and fixes for rounding, PCRE2, locales and template escaping | [Troubleshooting](troubleshooting.md) |
| Check runtime differences and fixture coverage | [Parity](parity.md) |
| Get quick answers to common design questions | [FAQ](faq.md) |

## Migrating

| If you want to… | Read |
| --- | --- |
| Find the Rust and MiniJinja equivalents of a PHP call | [Migrating from PHP](migrating-from-php.md) |

Community package, not affiliated with Laravel.
