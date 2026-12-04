# Conformance

PHP generates the reference fixtures. The Rust suite compares exact output and checks the recorded exceptions. Random values are checked by properties.

```text
conformance/
├── cases/<group>.json            inputs: one case per call
├── php/functions/<group>.php     the PHP call for each function name in that group
├── php/generate.php              runs every case through PHP, writes expected/
├── expected/<runtime>/<group>.json  PHP's output, committed, with versions in a header
└── generate.sh                   regenerates expected/ for the local and pinned runtimes
```

`<runtime>` is `php<major>.<minor>-icu<major>`, for example `php8.4-icu72`. The Rust tests
(`crates/core/tests/conformance_<group>.rs`) require all three runtimes listed below for each group with a case file. Each fixture must
contain exactly the case IDs in that group’s input file. The fixture count in `parity.toml` sums
case results across all three runtime directories. The tests check exact bytes, property
results and the differences listed in the [parity guide](../docs/parity.md).

## Runtimes

| Runtime | Where | Status |
| --- | --- | --- |
| `php8.4-icu72` | `dunglas/frankenphp:1.13.1-php8.4-bookworm` (digest-pinned in `generate.sh`) | Normative reference |
| `php8.4-icu76`, `php8.5-icu76` | Debian 13 `php8.4` / `php8.5` packages | Also checked; differences from the normative runtime are listed in the [parity guide](../docs/parity.md) |

If the normative fixture is missing or stale, download the `php8.4-icu72` artifact from the CI
run for your branch. Copy the generated group JSON from its `conformance/expected/php8.4-icu72/`
directory into the matching checkout directory.

`scripts/kit parity regenerate` regenerates the normative set in the pinned image.
Use `conformance/generate.sh` with Debian PHP for the two ICU 76 sets.

Generated headers identify the PHP and ICU builds. Composer pins Laravel, Carbon, Doctrine Inflector,
Portable ASCII, League CommonMark, Ramsey UUID and Symfony UID. Number data is captured from each
ICU version. The PHP builds also differ in mbstring and PCRE2 Unicode tables.

Run Rust checks with `PCRE2_SYS_STATIC=1` to build the bundled PCRE2 10.46. The ICU 72 reference
uses PHP's PCRE2 10.44 with Unicode 15. The Debian builds use PCRE2 10.45 with Unicode 16.
The [regex parity notes](../docs/parity.md#regex) describe how these builds differ.

## Fixture groups

| Group | Coverage |
| --- | --- |
| `php`, `value`, `php_values`, `php_sprintf`, `php_json` | Numeric formatting, PHP value coercion, arrays, formatted strings and JSON |
| `arr` | Laravel array and collection joining, including singleton return types and field paths |
| `php_strings` | Byte strings, mbstring, markup, escaping and codecs |
| `str_ascii`, `str_case`, `str_plural` | Transliteration, display-width limits, case and inflection |
| `str_search`, `str_transform` | Search, slicing, validation and transformations |
| `str_pattern` | Regex, Markdown output and properties of random strings, passwords and identifiers |
| `number`, `number_ext` | Number formatting, ranges, locales, English spelling and parsing |
| `php_strtotime` | PHP and Carbon free-form date grammar with a frozen clock |
| `carbon_format`, `carbon_diff` | PHP date tokens, string conversions and relative time |
| `carbon_calendar`, `carbon_locale` | Calendar arithmetic, comparisons and localized formats |

Use `php8.4 conformance/tools/carbon_locale_data.php` to regenerate the locale tables.
Run `python3 conformance/tools/carbon_locale_cases.py` and `conformance/generate.sh carbon_locale`
to refresh the curated fixture group. The case generator accepts `--all-locales` for a temporary
sweep. CI regenerates the ICU 72 number tables with `conformance/tools/number_currency_data.php`
and `conformance/tools/number_ext_data.php` in the pinned PHP image.

The [adapter render fixture](render/formatting.html) exercises the template filters. Its expected
HTML is generated from Rust core calls and MiniJinja's escaping rules.

## Adding a case

1. Add it to `cases/<group>.json`:

   ```json
   { "id": "rounds-half-up", "fn": "number_format", "args": [1.005, 2] }
   ```

   `id` is unique in the group. Add `"now": "2026-12-03T14:30:00Z"` to freeze the clock
   (`Carbon::setTestNow`) for that case, or set `now` once at the top of the file.
2. If `fn` is new, register it in `php/functions/<group>.php` and map it in the group's Rust test.
3. Run `conformance/generate.sh <group>` and commit the changed `expected/` files.
4. Run `PCRE2_SYS_STATIC=1 nice -n 10 cargo test`.

## The value format

Plain JSON means what it says: integers are PHP ints, numbers with a fraction or exponent are
floats; strings, booleans, null and lists are themselves. Anything JSON cannot say exactly is an
object with a `"t"` tag:

| Tagged value | Meaning |
| --- | --- |
| `{"t": "float", "v": "1.005", "bits": "3ff0147ae147ae14"}` | a float, exactly (the bits win) |
| `{"t": "float", "v": "NAN"}` (also `"INF"`, `"-INF"`, `"-0"`) | special floats, in cases |
| `{"t": "int", "v": "9223372036854775807"}` | an int written as a string |
| `{"t": "map", "v": [["key", 1], [4, 2]]}` | a PHP array with string or integer keys, in order |
| `{"t": "date", "v": "2026-03-29T03:00:00+02:00[Europe/Amsterdam]"}` | a `CarbonImmutable` (RFC 9557) |
| `{"t": "error", "class": "ValueError", "message": "…"}` | PHP threw |

Expected files always tag floats, so a test can tell `0.0` from `-0.0` and compare exact bits.

PHP applies normal array key conversion to tagged map inputs, so `"4"` and `4` address the
same key. Expected map keys retain the type PHP stored. Arrays with sequential keys starting
at zero are encoded as JSON lists.

Run `python3 conformance/tools/php_values.py` to regenerate the seeded PHP value, `sprintf`
and JSON cases, then run `conformance/generate.sh php_values php_sprintf php_json`.
