# FAQ

## Do I need PHP to use this?

PHP generates the reference fixtures when contributing. The Rust formatting code runs without PHP, Composer or a system ICU library.

## Which crate should I add?

Use `laravel-rust-format-core` for the Rust functions. Use `laravel-rust-format` for the provider and MiniJinja filters in a Laravel for Rust app. [Installation](../README.md#install)

## Which number formatter matches my Blade expression?

Use `php::number_format` for PHP’s `number_format()` and `number::format` for Laravel’s `Number::format()`. Their defaults and rounding differ. For plain numeric interpolation, use `php::echo` in Rust or `php_echo` in MiniJinja. [PHP functions](php-functions.md)

## Why did my slug or truncated string change?

The framework’s native `Str` trait and PHP Laravel’s `Str` use different rules. Use the crate’s `str::slug` to preserve Laravel transliteration and `str::limit` to keep its width budget. Keep custom slug language, dictionary and separator options with any persisted slug contract. [Strings](strings.md)

## Can I reuse my PHP date pattern?

Pass it to `carbon::format` or `carbon_format` in a template. The framework’s built-in `date` filter uses strftime patterns. [Dates](dates.md)

## Why is my relative time different in a test?

Pass a fixed instant to the core. Choose `Relative::Now` for clock wording or `Relative::To` for comparison wording. In an application template, freeze the Laravel clock or pass an explicit `other` date. [Laravel integration](laravel-integration.md#use-the-application-clock)

## Are currencies localized?

The number and relative-time helpers target English. Currency codes select the denomination and its English formatting with the available ICU data. Transliteration accepts language codes independently. [Numbers](numbers.md) · [Parity](parity.md)

## Where should I look for a byte difference?

Check the formatter family first. Then compare the raw string, including non-breaking spaces, minus signs and any trailing bytes. Check PHP, ICU, Unicode and tzdata versions against the fixture header. If the formatter matches and the rendered page differs, check template escaping. [Parity](parity.md)
