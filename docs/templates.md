# MiniJinja templates

The adapter’s default `minijinja` feature provides the filters below. [Register the provider or install the filters directly](laravel-integration.md). The framework’s built-in `date`, `for_humans`, `round` and `title` retain their usual behavior.

Paste an example expression inside `{{ … }}` to print its result. Signatures show optional arguments with defaults. Arguments can be positional in signature order or passed by name.

## PHP functions

| Filter | PHP equivalent | Example expression | Output |
| --- | --- | --- | --- |
| `number_format(decimals=0, dec_point=".", thousands_sep=",")` | `number_format` | `1.005\|number_format(2)` | `1.01` |
| `php_round(precision=0)` | `round`, default mode | `4.0\|php_round` | `4` |
| `php_echo` | Numeric `echo` or cast to string | `(0.1 + 0.2)\|php_echo` | `0.3` |
| `ucfirst` | `ucfirst` | `"élan"\|ucfirst` | `élan` |
| `php_lcfirst` | `lcfirst` | `"HELLO"\|php_lcfirst` | `hELLO` |
| `php_ucwords(separators=none)` | `ucwords` | `"one-two three"\|php_ucwords("-")` | `One-Two three` |
| `php_strtolower` | `strtolower` | `"CAFÉ"\|php_strtolower` | `cafÉ` |
| `php_strtoupper` | `strtoupper` | `"café"\|php_strtoupper` | `CAFé` |

`php_round` returns a number for template comparisons. Whole results in the signed 64-bit range return as integers, including zero, so they print without a fractional part. Use `php_echo` for PHP’s numeric output rules. `php_ucwords` uses PHP’s default whitespace delimiters when `separators` is omitted or `none`.

## Strings

| Filter or function | PHP equivalent | Example expression | Output |
| --- | --- | --- | --- |
| `str_limit(limit=100, end="...", preserve_words=false)` | `Str::limit` | `"東京"\|str_limit(2)` | `東...` |
| `str_words(words=100, end="...")` | `Str::words` | `"one, two three"\|str_words(2)` | `one, two...` |
| `str_slug(separator="-", language="en")` | `Str::slug` | `"Café Mañana & Co."\|str_slug` | `cafe-manana-co` |
| `str_ascii(language="en")` | `Str::ascii` | `"Ärger"\|str_ascii("de")` | `Aerger` |
| `str_title` | `Str::title` | `"ǆEMAL 1st"\|str_title` | `ǅemal 1St` |
| `str_headline` | `Str::headline` | `"emailNotificationSent"\|str_headline` | `Email Notification Sent` |
| `str_ucfirst` | `Str::ucfirst` | `"élan"\|str_ucfirst` | `Élan` |
| `str_lcfirst` | `Str::lcfirst` | `"ÉLAN"\|str_lcfirst` | `éLAN` |
| `str_upper` | `Str::upper` | `"Straße"\|str_upper` | `STRASSE` |
| `str_lower` | `Str::lower` | `"CAFÉ"\|str_lower` | `café` |
| `str_plural(count=2, prepend_count=false)` | `Str::plural` | `"city"\|str_plural(3, prepend_count=true)` | `3 cities` |
| `str_singular` | `Str::singular` | `"CHILDREN"\|str_singular` | `CHILD` |
| `plural(word, count)` | `Str::plural` | `plural("criterion", 2)` | `criteria` |

Pass `language=none` to `str_slug` to skip transliteration. The filter uses the default dictionary. For a custom dictionary, use [`Slug` in Rust](strings.md#transliteration-and-slugs).

## Numbers

| Filter | PHP equivalent | Example expression | Output |
| --- | --- | --- | --- |
| `number_format_intl(precision=none, max_precision=none)` | `Number::format` | `1234.56789\|number_format_intl` | `1,234.568` |
| `number_file_size(precision=0, max_precision=none)` | `Number::fileSize` | `2560\|number_file_size(max_precision=2)` | `2.5 KB` |
| `number_percentage(precision=0, max_precision=none)` | `Number::percentage` | `50\|number_percentage(1)` | `50.0%` |
| `number_currency(code=none, precision=none)` | `Number::currency` | `1234.5\|number_currency("JPY")` | `¥1,234` |
| `number_abbreviate(precision=0, max_precision=none)` | `Number::abbreviate` | `999.5\|number_abbreviate` | `1K` |
| `number_for_humans(precision=0, max_precision=none, abbreviate=false)` | `Number::forHumans` | `1200\|number_for_humans(max_precision=2)` | `1.2 thousand` |
| `number_ordinal` | `Number::ordinal` | `(-1)\|number_ordinal` | `−1st` |

`max_precision` wins when both precision arguments are set. Without either, `number_format_intl` uses up to three fractional digits. `number_currency` uses the configured default code when `code` is omitted or `none`. Currency-specific digits apply when `precision` is omitted. A code rejected by the formatter raises a template error.

## Dates and relative times

| Filter | PHP equivalent | Example expression | Output |
| --- | --- | --- | --- |
| `carbon_format(format)` | `$date->format($format)` | `"2026-12-03"\|carbon_format("l jS F")` | `Thursday 3rd December` |
| `carbon_iso8601` | `$date->toIso8601String()` | `"2026-12-03T14:30:07+01:00"\|carbon_iso8601` | `2026-12-03T14:30:07+01:00` |
| `carbon_iso_string` | `$date->toISOString()` | `"2026-12-03T14:30:07.123456+01:00"\|carbon_iso_string` | `2026-12-03T13:30:07.123456Z` |
| `carbon_date_string` | `$date->toDateString()` | `"2026-12-03T14:30:07+01:00"\|carbon_date_string` | `2026-12-03` |
| `diff_for_humans(other=none, …)` | `$date->diffForHumans($other, …)` | `"2026-12-03T12:00:00Z"\|diff_for_humans(other="2026-12-03T14:30:00Z", parts=2, join=true)` | `2 hours and 30 minutes before` |

Dates are strings. An ISO date starts at midnight UTC. An ISO date-time with neither offset nor zone is interpreted in UTC. An RFC 9557 zone annotation keeps its zone, and an RFC 3339 numeric offset keeps its fixed offset. A timestamp ending in `Z` is displayed in `FORMATTING_TIMEZONE`. The conversion to an ISO string always outputs UTC.

Supply `other` for comparison wording. With `other=none` or omitted, the filter reads the Laravel application clock. For standalone registration, pass `other` explicitly. [Application clock and time zone](laravel-integration.md)

Use keyword arguments for longer calls. The table gives the positional order and defaults.

| Argument | Default | Effect |
| --- | --- | --- |
| `other` | `none` | Comparison date |
| `short` | `false` | Compact unit labels |
| `parts` | `1` | Maximum part count. Use `-1` for all parts. |
| `join` | `false` | `true` for an English conjunction, or a string for custom glue |
| `just_now` | `false` | Carbon’s `JUST_NOW` flag |
| `minimum_unit` | `none` | Carbon’s `minimumUnit` name or shortcut |
| `skip` | `[]` | List of unit names, plurals or shortcuts |
| `options` | `0` | Carbon’s integer flag mask |
| `last_glue` | `none` | Final separator, used with string-valued `join` |
| `syntax` | `"auto"` | Also accepts `"absolute"`, `"relative_to_now"` and `"relative_to_other"`. |
| `a_unit` | `false` | Carbon’s `aUnit` option |
| `no_zero_diff` | `false` | `NO_ZERO_DIFF` |
| `one_day_words` | `false` | `ONE_DAY_WORDS` |
| `two_day_words` | `false` | `TWO_DAY_WORDS` |
| `sequential_parts_only` | `false` | `SEQUENTIAL_PARTS_ONLY` |
| `round` | `false` | `ROUND` |
| `floor` | `false` | `FLOOR` |
| `ceil` | `false` | `CEIL` |

A true flag argument adds the flag to `options`. See [Dates](dates.md#relative-time-with-diff_for_humans) for the flag effects and precedence.

## Missing values, errors and HTML

- A `none` or undefined filter input renders as an empty string. `plural` behaves the same when its word is absent.
- Text filters take strings. Numeric filters and plural counts accept numbers, numeric strings and booleans. Booleans are converted to 0 or 1. Pass a sequence’s length explicitly as the plural count.
- An invalid date, malformed numeric string, rejected currency code, unsupported syntax or duplicate argument causes a MiniJinja error. Missing required arguments and extra positional or keyword arguments also cause errors for present inputs. `carbon_iso_string` renders an empty string for year zero, because Carbon returns `null` there.
- Results use normal MiniJinja escaping in HTML. Compare the raw formatter strings for byte parity, and test rendered HTML separately if escaping matters to a migration.
