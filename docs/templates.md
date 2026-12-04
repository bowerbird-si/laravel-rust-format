# MiniJinja templates

The adapter’s default `minijinja` feature provides the filters below. [Register the provider or install the filters directly](laravel-integration.md). The framework’s built-in `date`, `for_humans`, `round` and `title` retain their usual behavior.

Use an example expression in an interpolation to print its result. Signatures show optional arguments with defaults. Arguments can be positional in signature order or passed by name. Outputs show rendered HTML. A displayed `\n` represents a newline.

```
{{ "id:42"|str_after(":") }}
```

## PHP functions

| Filter | PHP equivalent | Example expression | Output |
| --- | --- | --- | --- |
| `number_format(decimals=0, dec_point=".", thousands_sep=",")` | `number_format` | `1.005\|number_format(2)` | `1.01` |
| `php_round(precision=0)` | `round`, default mode | `4.0\|php_round\|php_echo` | `4` |
| `php_echo` | Numeric `echo` or cast to string | `(0.1 + 0.2)\|php_echo` | `0.3` |
| `ucfirst` | `ucfirst` | `"élan"\|ucfirst` | `élan` |
| `php_lcfirst` | `lcfirst` | `"HELLO"\|php_lcfirst` | `hELLO` |
| `php_ucwords(separators=none)` | `ucwords` | `"one-two three"\|php_ucwords("-")` | `One-Two three` |
| `php_strtolower` | `strtolower` | `"CAFÉ"\|php_strtolower` | `cafÉ` |
| `php_strtoupper` | `strtoupper` | `"café"\|php_strtoupper` | `CAFé` |
| `php_nl2br(is_xhtml=true)` | `nl2br` | `"<b>line</b>\nnext"\|php_nl2br(is_xhtml=false)` | `&lt;b&gt;line&lt;&#x2f;b&gt;&lt;br&gt;\nnext` |
| `php_str_pad(length, pad=" ", side=1)` | `str_pad` | `"x"\|php_str_pad(4, "-", side=2)` | `-x--` |
| `php_wordwrap(width=75, line_break="\n", cut_long_words=false)` | `wordwrap` | `"one two"\|php_wordwrap(4, " / ")` | `one &#x2f; two` |
| `php_strip_tags(allowed_tags=none)` | `strip_tags` | `"<b>bold</b><i>italic</i>"\|php_strip_tags(["b"])` | `&lt;b&gt;bold&lt;&#x2f;b&gt;italic` |

`php_round` returns a float, including for whole results. Pipe it to `php_echo` for PHP 8.4’s numeric output. `(-0.4)|php_round|php_echo` renders as `-0`, and `1e15|php_round|php_echo` renders as `1.0E+15`. `php_ucwords` uses PHP’s default whitespace delimiters when `separators` is omitted or `none`. For `php_str_pad`, the side is `0` for left, `1` for right, or `2` for both. The byte-oriented `php_str_pad` and `php_wordwrap` report `InvalidOperation` if a cut splits a UTF-8 character. Padding and wrapping also report this error if the requested output cannot be allocated.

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
| `str_after(search)` | `Str::after` | `"id:42"\|str_after(":")` | `42` |
| `str_after_last(search)` | `Str::afterLast` | `"a:b:c"\|str_after_last(":")` | `c` |
| `str_before(search)` | `Str::before` | `"id:42"\|str_before(":")` | `id` |
| `str_before_last(search)` | `Str::beforeLast` | `"a:b:c"\|str_before_last(":")` | `a:b` |
| `str_between(from, to)` | `Str::between` | `"[a][b]"\|str_between("[", "]")` | `a][b` |
| `str_between_first(from, to)` | `Str::betweenFirst` | `"[a][b]"\|str_between_first("[", "]")` | `a` |
| `str_camel` | `Str::camel` | `"user name"\|str_camel` | `userName` |
| `str_snake(delimiter="_")` | `Str::snake` | `"UserName"\|str_snake(delimiter=".")` | `user.name` |
| `str_studly(normalize=false)` | `Str::studly` | `"user name"\|str_studly` | `UserName` |
| `str_kebab` | `Str::kebab` | `"UserName"\|str_kebab` | `user-name` |
| `str_mask(character, index, length=none)` | `Str::mask` | `"abcdef"\|str_mask("*", 1, length=3)` | `a***ef` |
| `str_pad_left(length, pad=" ")` | `Str::padLeft` | `"猫"\|str_pad_left(3, "-")` | `--猫` |
| `str_pad_right(length, pad=" ")` | `Str::padRight` | `"猫"\|str_pad_right(3, "-")` | `猫--` |
| `str_pad_both(length, pad=" ")` | `Str::padBoth` | `"猫"\|str_pad_both(4, "-")` | `-猫--` |
| `str_replace(search, replacement, case_sensitive=true)` | `Str::replace` | `"Été"\|str_replace("é", "x", case_sensitive=false)` | `xtx` |
| `str_squish` | `Str::squish` | `" one\t  two "\|str_squish` | `one two` |
| `str_word_wrap(width=75, line_break="\n", cut_long_words=false)` | `Str::wordWrap` | `"one two"\|str_word_wrap(4, " / ")` | `one &#x2f; two` |
| `str_apa` | `Str::apa` | `"notes from the road"\|str_apa` | `Notes From the Road` |
| `str_initials(capitalize=false)` | `Str::initials` | `"ada lovelace"\|str_initials(capitalize=true)` | `AL` |
| `str_match(pattern)` | `Str::match` | `"ID-42"\|str_match("/ID-([0-9]+)/")` | `42` |
| `str_is_match(pattern)` | `Str::isMatch` | `"ID-42"\|str_is_match("/^ID-/")` | `True` |
| `str_replace_matches(pattern, replacement, limit=-1)` | `Str::replaceMatches` | `"blue blue"\|str_replace_matches("/blue/", "red", limit=1)` | `red blue` |
| `str_markdown(html_input="allow", allow_unsafe_links=true, soft_break="\n")` | `Str::markdown` | `"**hello**"\|str_markdown` | `&lt;p&gt;&lt;strong&gt;hello&lt;&#x2f;strong&gt;&lt;&#x2f;p&gt;\n` |
| `str_inline_markdown(html_input="allow", allow_unsafe_links=true, soft_break="\n")` | `Str::inlineMarkdown` | `"**hello**<br>"\|str_inline_markdown(html_input="strip")` | `&lt;strong&gt;hello&lt;&#x2f;strong&gt;\n` |

Pass `language=none` to `str_slug` to skip transliteration. The filter uses the default dictionary. For a custom dictionary, use [`Slug` in Rust](strings.md#transliteration-and-slugs).

## Numbers

| Filter | PHP equivalent | Example expression | Output |
| --- | --- | --- | --- |
| `number_format_intl(precision=none, max_precision=none, locale=none)` | `Number::format` | `1234.56789\|number_format_intl` | `1,234.568` |
| `number_file_size(precision=0, max_precision=none)` | `Number::fileSize` | `2560\|number_file_size(max_precision=2)` | `2.5 KB` |
| `number_percentage(precision=0, max_precision=none, locale=none)` | `Number::percentage` | `50\|number_percentage(1)` | `50.0%` |
| `number_currency(code=none, precision=none, locale=none)` | `Number::currency` | `1234.5\|number_currency("JPY")` | `¥1,234` |
| `number_abbreviate(precision=0, max_precision=none)` | `Number::abbreviate` | `999.5\|number_abbreviate` | `1K` |
| `number_for_humans(precision=0, max_precision=none, abbreviate=false)` | `Number::forHumans` | `1200\|number_for_humans(max_precision=2)` | `1.2 thousand` |
| `number_ordinal(locale=none)` | `Number::ordinal` | `(-1)\|number_ordinal` | `−1st` |
| `number_spell(locale=none, after=none, until=none)` | `Number::spell` | `100000\|number_spell(locale="en_IN")` | `one lakh` |
| `number_spell_ordinal(locale=none)` | `Number::spellOrdinal` | `123\|number_spell_ordinal` | `one hundred twenty-third` |

`max_precision` wins when both precision arguments are set. Without either, `number_format_intl` uses up to three fractional digits. `number_currency` uses the configured default code when `code` is omitted or `none`. Currency-specific digits apply when `precision` is omitted. A code rejected by the formatter raises a template error. Supply a locale such as `"fr"` for localized decimals, percentages and currencies. Number spelling and ordinals support the English locales listed in [Parity](parity.md#localized-numbers-and-parsing).

## Dates and relative times

| Filter | PHP equivalent | Example expression | Output |
| --- | --- | --- | --- |
| `carbon_format(format)` | `$date->format($format)` | `"2026-12-03"\|carbon_format("l jS F")` | `Thursday 3rd December` |
| `carbon_iso8601` | `$date->toIso8601String()` | `"2026-12-03T14:30:07+01:00"\|carbon_iso8601` | `2026-12-03T14:30:07+01:00` |
| `carbon_iso_string` | `$date->toISOString()` | `"2026-12-03T14:30:07.123456+01:00"\|carbon_iso_string` | `2026-12-03T13:30:07.123456Z` |
| `carbon_date_string` | `$date->toDateString()` | `"2026-12-03T14:30:07+01:00"\|carbon_date_string` | `2026-12-03` |
| `diff_for_humans(other=none, …)` | `$date->diffForHumans($other, …)` | `"2026-12-03T12:00:00Z"\|diff_for_humans(other="2026-12-03T14:30:00Z", parts=2, join=true)` | `2 hours and 30 minutes before` |
| `carbon_iso_format(format, locale="en")` | `$date->isoFormat($format)` | `zoned\|carbon_iso_format("LLLL", locale="fr")` | `mardi 14 juillet 2026 09:00` |
| `carbon_translated_format(format, locale="en")` | `$date->translatedFormat($format)` | `zoned\|carbon_translated_format("l j F", locale="fr")` | `mardi 14 juillet` |
| `carbon_calendar(reference, locale="en")` | `$date->calendar($reference)` | `zoned\|carbon_calendar(other, locale="fr")` | `Aujourd’hui à 09:00` |
| `carbon_diff_for_humans_in(other, locale="en")` | `$date->diffForHumans($other)` | `zoned\|carbon_diff_for_humans_in(other, locale="fr")` | `2 heures avant` |

The localized examples use `zoned = "2026-07-14T09:00:00+02:00[Europe/Brussels]"` and `other = "2026-07-14T11:30:00+02:00[Europe/Brussels]"`. Localized relative time uses one part and requires an explicit comparison date. Carbon locale codes fall back through installed parent locales to English.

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
- Results use normal MiniJinja escaping in HTML. Use MiniJinja’s built-in `escape` or `e` for template escaping and `php::e` in Rust when you need the exact PHP string. Calling both on the same text can double-escape it.
- `php_nl2br` and the Markdown filters return ordinary strings. MiniJinja escapes their tags in HTML views. Apply `safe` only to HTML you trust. Markdown's PHP defaults permit raw HTML and unsafe links. The filters accept `html_input="escape"` or `"strip"` and `allow_unsafe_links=false`.

Community package, not affiliated with Laravel.
