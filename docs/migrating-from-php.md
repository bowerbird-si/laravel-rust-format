# Migrating from PHP

Use this lookup with `use laravel_rust_format_core::{php, str, number, carbon};`. With the adapter, the same modules are available from `laravel_rust_format`. MiniJinja entries are expressions to place inside `{{ … }}`. A dash means you can format in Rust and pass the result in the view context.

Use Rust semantics for new code. Use explicit `php::` calls where a migrated template depends on PHP’s output or coercions. PHP variable names become Rust or template variable names in these examples. The tables assume `Precision` is imported from `number` and `Relative` from `carbon`.

## PHP core

| PHP or Blade call | Rust | MiniJinja |
| --- | --- | --- |
| `number_format($n)` | `php::number_format(n, 0)` | `n\|number_format` |
| `number_format($n, $digits, $point, $sep)` | `php::number_format_with(n, digits, point, sep)` | `n\|number_format(digits, point, sep)` |
| `round($n, $digits)` | `php::round(n, digits)` | `n\|php_round(digits)` |
| `echo $n` / `{{ $n }}` for a number | `php::echo(n)` | `n\|php_echo` |
| `echo $value` | `php::echo(&value)` | — |
| `(bool) $value` / `boolval($value)` | `php::boolval(&value)` | — |
| `$a == $b` with PHP coercion | `php::loose_eq(&a, &b)` | — |
| `(int) $value` / `intval($value)` | `php::intval(&value)` | — |
| `(float) $value` / `floatval($value)` | `php::floatval(&value)` | — |
| `(string) $value` / `strval($value)` | `php::strval(&value)` | — |
| `sprintf($format, ...$args)` | `php::sprintf(format, &args)?` | — |
| `array_filter($array)` | `php::array_filter(&array)?` (keeps original keys) | — |
| `array_values($array)` | `php::array_values(&array)?` (starts keys again at zero) | — |
| `json_encode($value)` | `php::json_encode(&value, php::JsonFlags::NONE)?` | — |
| Blade `@json($value)` | `php::json_encode(&value, php::JsonFlags::BLADE)?` | — |
| `ucfirst($s)` | `php::ucfirst(s)` | `s\|ucfirst` |
| `lcfirst($s)` | `php::lcfirst(s)` | `s\|php_lcfirst` |
| `ucwords($s)` | `php::ucwords(s)` | `s\|php_ucwords` |
| `ucwords($s, $separators)` | `php::ucwords_with(s, separators)` | `s\|php_ucwords(separators)` |
| `strtolower($s)` | `php::strtolower(s)` | `s\|php_strtolower` |
| `strtoupper($s)` | `php::strtoupper(s)` | `s\|php_strtoupper` |
| Numeric string conversion after `is_numeric($s)` | `PhpNumber::from_numeric_str(s)` | Numeric filters parse numeric strings directly |

## Laravel `Str`

| PHP or Blade call | Rust | MiniJinja |
| --- | --- | --- |
| `Str::limit($s, $n)` | `str::limit(s, n)` | `s\|str_limit(n)` |
| `Str::limit($s, $n, $end)` | `str::limit_with(s, n, end)` | `s\|str_limit(n, end)` |
| `Str::limit($s, $n, $end, preserveWords: true)` | `str::Limit::new(n).end(end).preserve_words().apply(s)` | `s\|str_limit(n, end, preserve_words=true)` |
| `Str::words($s, $n)` | `str::words(s, n)` | `s\|str_words(n)` |
| `Str::words($s, $n, $end)` | `str::words_with(s, n, end)` | `s\|str_words(n, end)` |
| `Str::title($s)` | `str::title(s)` | `s\|str_title` |
| `Str::headline($s)` | `str::headline(s)` | `s\|str_headline` |
| `Str::ucfirst($s)` | `str::ucfirst(s)` | `s\|str_ucfirst` |
| `Str::lcfirst($s)` | `str::lcfirst(s)` | `s\|str_lcfirst` |
| `Str::upper($s)` | `str::upper(s)` | `s\|str_upper` |
| `Str::lower($s)` | `str::lower(s)` | `s\|str_lower` |
| `Str::ucsplit($s)` | `str::ucsplit(s)` | — |
| `Str::ascii($s)` | `str::ascii(s)` | `s\|str_ascii` |
| `Str::ascii($s, $language)` | `str::ascii_with(s, language)` | `s\|str_ascii(language)` |
| `Str::slug($s)` | `str::slug(s)` | `s\|str_slug` |
| `Str::slug($s, $sep)` | `str::slug_with(s, sep)` | `s\|str_slug(sep)` |
| `Str::slug($s, $sep, $language)` | `str::Slug::new().separator(sep).language(language).apply(s)` | `s\|str_slug(sep, language)` |
| `Str::slug($s, $sep, $language, $dict)` | Add `.dictionary(dict)` before `.apply(s)`, passing pairs in PHP order | — |
| `Str::plural($s)` | `str::pluralize(s)` | `s\|str_plural` |
| `Str::plural($s, $count)` | `str::plural(s, count)` | `s\|str_plural(count)` or `plural(s, count)` |
| `Str::plural($s, $count, prependCount: true)` | `str::plural_with_count(s, count)` | `s\|str_plural(count, prepend_count=true)` |
| `Str::singular($s)` | `str::singular(s)` | `s\|str_singular` |
| `Str::pluralStudly($s, $count)` | `str::plural_studly(s, count)` | — |
| `Str::pluralPascal($s, $count)` | `str::plural_pascal(s, count)` | — |

Pass `Some(language)` or `None` to the Rust slug builder. When PHP passed a collection to `Str::plural`, pass its length to the new call.

## Laravel `Number`

| PHP or Blade call | Rust | MiniJinja |
| --- | --- | --- |
| `Number::format($n)` | `number::format(n)` | `n\|number_format_intl` |
| `Number::format($n, precision: $p)` | `number::format_with(n, Precision::Exact(p))` | `n\|number_format_intl(precision=p)` |
| `Number::format($n, maxPrecision: $p)` | `number::format_with(n, Precision::Max(p))` | `n\|number_format_intl(max_precision=p)` |
| `Number::fileSize($bytes)` | `number::file_size(bytes)` | `bytes\|number_file_size` |
| `Number::fileSize($bytes, precision: $p)` | `number::file_size_with(bytes, Precision::Exact(p))` | `bytes\|number_file_size(precision=p)` |
| `Number::percentage($n, precision: $p)` | `number::percentage(n, p)` or `number::percentage_with(n, Precision::Exact(p))` | `n\|number_percentage(precision=p)` |
| `Number::currency($n, $code)` | `number::currency(n, code)` | `n\|number_currency(code)` |
| `Number::currency($n, $code, 'en', $p)` | `number::currency_with(n, code, number::IcuData::default(), Some(p))` | `n\|number_currency(code, p)` |
| `Number::abbreviate($n, precision: $p)` | `number::abbreviate(n, p)` or `number::abbreviate_with(n, Precision::Exact(p))` | `n\|number_abbreviate(precision=p)` |
| `Number::forHumans($n, precision: $p)` | `number::for_humans(n, p)` or `number::for_humans_with(n, Precision::Exact(p), false)` | `n\|number_for_humans(precision=p)` |
| `Number::ordinal($n)` | `number::ordinal(n)` | `n\|number_ordinal` |
| `Number::trim($n)` | `number::trim(n)` | — |
| `Number::clamp($n, $min, $max)` | `number::clamp(n, min, max)` | — |
| `Number::pairs($to, $by)` | `number::pairs(to, by)` | — |
| `Number::pairs($to, $by, $start, $offset)` | `number::pairs_with(to, by, start, offset)` | — |

For the other routines with `maxPrecision`, use the `_with` form with `Precision::Max(p)` or the filter’s `max_precision=p`, just as for `Number::format`. Pass `0` for the default precision of `percentage`, `abbreviate` and `for_humans` in Rust. See [Numbers](numbers.md) for currency failures and rounding details.

## Carbon and PHP dates

| PHP or Blade call | Rust | MiniJinja |
| --- | --- | --- |
| `$date->format($pattern)` / `date($pattern, $unix)` | `carbon::format(date, pattern)`, after constructing a Jiff date in the intended zone | `date\|carbon_format(pattern)` |
| `$date->toIso8601String()` | `carbon::to_iso8601_string(date)` | `date\|carbon_iso8601` |
| `$date->toISOString()` | `carbon::to_iso_string(date)` | `date\|carbon_iso_string` |
| `$date->toDateString()` | `carbon::to_date_string(date)` | `date\|carbon_date_string` |
| `$date->toTimeString()` | `carbon::to_time_string(date)` | `date\|carbon_format("H:i:s")` |
| `$date->toDateTimeString()` | `carbon::to_date_time_string(date)` | `date\|carbon_format("Y-m-d H:i:s")` |
| `$date->toAtomString()` | `carbon::to_atom_string(date)` | `date\|carbon_iso8601` |
| `$date->toRfc2822String()` | `carbon::to_rfc2822_string(date)` | `date\|carbon_format("r")` |
| `$date->toFormattedDateString()` | `carbon::to_formatted_date_string(date)` | `date\|carbon_format("M j, Y")` |
| `$date->toDayDateTimeString()` | `carbon::to_day_date_time_string(date)` | `date\|carbon_format("D, M j, Y g:i A")` |
| `$date->toCookieString()` | `carbon::to_cookie_string(date)` | `date\|carbon_format("l, d-M-Y H:i:s T")` |
| `$date->toRssString()` | `carbon::to_rss_string(date)` | `date\|carbon_format("r")` |
| `$date->toW3cString()` | `carbon::to_w3c_string(date)` | `date\|carbon_iso8601` |
| `$date->diffForHumans()` | `carbon::diff_for_humans(date, Relative::Now(now))` | `date\|diff_for_humans` in an application context |
| `$date->diffForHumans($other)` | `carbon::diff_for_humans(date, Relative::To(&other))` | `date\|diff_for_humans(other=other)` |
| `$date->diffForHumans(['parts' => 2, 'join' => true])` | `carbon::DiffForHumans::new().parts(2).join().apply(date, Relative::Now(now))` | `date\|diff_for_humans(parts=2, join=true)` |

Keep the intended zone and freeze the comparison time when comparing snapshots. See [Dates](dates.md) for the Carbon builder and [MiniJinja templates](templates.md) for filter arguments and escaping.
