# What byte-for-byte parity covers

The oracle is the output of PHP running pinned upstream packages. The target is PHP 8.4 behavior for the supported functions and inputs. Treat PHP and dependency upgrades, locale changes, and time zone data changes as changes to the reference.

## How conformance works

1. [Case files](../conformance/cases/) specify calls, exact inputs and, for relative dates, a fixed clock where needed.
2. The [PHP generator](../conformance/php/generate.php) dispatches to PHP or the pinned Composer packages and captures the results. It fixes the default time zone to UTC and sets `precision=14` and `serialize_precision=-1`. Tagged values preserve types, exact float bits and exceptions that plain JSON cannot express.
3. The [Rust tests](../crates/core/tests/) load each available fixture for their group, call the Rust implementation and compare values. String comparisons preserve every byte, including non-breaking spaces and NUL. The harness also checks distinctions such as signed zero, integer versus float and array key types and order. It treats all NaNs as equal and compares exception classes.
4. The adapter’s [render fixture](../conformance/render/) checks the registered filters and globals in real MiniJinja markup, including whitespace and HTML escaping. The HTML check uses the core output with MiniJinja’s escaping rules.

## Reference versions and counts

| Fixture set | PHP | ICU / ICU data | Status |
| --- | --- | --- | --- |
| `php8.4-icu76` | 8.4.27 | 76.1 / 76.1 | Checked in |
| `php8.5-icu76` | 8.5.12 | 76.1 / 76.1 | Checked in, with Unicode comparison adjustments below |
| `php8.4-icu72` | 8.4.27 | 72.1 / 72.1 | Normative production reference, regenerated and checked in CI inside the pinned production image |

The two checked-in sets use Debian PHP builds with system tzdata. Their headers record Illuminate Support 13.39.0, Carbon 3.15.1, Doctrine Inflector 2.1.1 and Portable ASCII 2.1.1. The headers’ `unicode` field comes from ICU’s `IntlChar`. mbstring and PCRE2 have their own Unicode data.

Run `python3 docs/tools/stats.py` from the repository root to regenerate the counts.

Counted from the checked-in fixtures on 2026-12-04 (UTC).

| Group | `php8.4-icu72` | `php8.4-icu76` | `php8.5-icu76` |
| --- | ---: | ---: | ---: |
| `carbon_diff` | 2293 | 2293 | 2293 |
| `carbon_format` | 593 | 593 | 593 |
| `number` | 1108 | 1108 | 1108 |
| `php` | 1157 | 1157 | 1157 |
| `php_json` | 852 | 852 | 852 |
| `php_sprintf` | 1708 | 1708 | 1708 |
| `php_values` | 1869 | 1869 | 1869 |
| `str_ascii` | 629 | 629 | 629 |
| `str_case` | 1573 | 1573 | 1573 |
| `str_plural` | 2138 | 2138 | 2138 |
| `value` | 19 | 19 | 19 |
| **Total** | 13939 | 13939 | 13939 |

## Strings

- **Unicode versions.** Core case and display width follow PHP 8.4 mbstring’s Unicode 16. PHP 8.5 mbstring moved to Unicode 17. The PHP 8.5 fixtures expose a wider trombone emoji, new Beria Erfe case mappings, the capital double thorn mapping, and a title-case boundary change after U+0295. These can affect `limit`, case helpers and `headline`. New case data also change the case of English plural suffixes for some mixed-case words. The tests adapt those comparisons to the PHP 8.5 result. The public functions keep PHP 8.4 behavior.
- **PCRE2 versions.** Core `ucsplit` and the uppercase split in `headline` use the uppercase category from PCRE2 10.44 (Unicode 15), as bundled in the pinned normative build. The Debian fixtures use PCRE2 10.45 (Unicode 16). The test harness uses the additional uppercase letters when comparing to those fixtures. The core retains the 10.44 category.
- **UTF-8 boundaries.** Rust takes UTF-8 strings. PHP can accept byte strings, and its final slug trim treats the separator as a byte mask. A custom multibyte separator can remove part of a character. For example, with transliteration disabled, slugging `café` with `©` as the separator leaves the bytes `63 61 66 C3` in PHP. Rust returns `caf�`, replacing the incomplete sequence.
- **PHP counts and coercion.** The Rust string limits take nonnegative counts. In inflection, give the length of an array or Countable explicitly. The core provides English inflection and the language tables used by Portable ASCII for transliteration.

## Numbers

- The English helpers cover the formatting and range APIs listed in [Numbers](numbers.md). Other locales, spellout, parsing with ICU, mutable locale and currency globals, and additional PHP `round` modes are outside the current scope.
- Currency uses captured ICU data: ICU 72.1 by default (production), ICU 76.1 through `IcuData::Icu76`. `IcuData::from_major` reports which tables are available. Installing ICU locally does not change the Rust table used. On the checked-in cases, ICU 72.1 and 76.1 print identical `Number` output.
- **PCRE2.** The production image's PHP bundles an older PCRE2 than Debian's PHP packages. Six `headline`/`ucsplit` cases with Unicode 16 letters differ between `php8.4-icu72` and the Debian runtimes; the core follows production.
- Float text from `echo` and `strval` uses PHP’s default `precision=14`. JSON uses shortest round-tripping decimal output at `serialize_precision=-1`.
- `Number::pairs` returns an error when the floating-point step cannot advance. Iterating such a range in PHP could fail to terminate.

## PHP values and formatting

- **PHP 8.5 precision syntax.** A bare dot in a floating-point `sprintf` directive, such as `%.f` or `%.g`, uses the default precision in PHP 8.4 and zero in PHP 8.5. The public Rust API follows 8.4. The 8.5 conformance cases with a bare dot compare against explicit zero precision in Rust. Write `.0` to request that spelling on either runtime.
- **Locale and bytes.** `sprintf` uses the C locale. PHP string precision, field width and character conversion count bytes. Use `sprintf_bytes` when the result can include invalid UTF-8. Input strings and keys in the shared value model are UTF-8.
- **JSON and arrays.** The same ordered array may encode as a list or object depending on its keys. JSON returns an error on nonfinite floats and at depth above 512. The supported JSON flags and cast rules are listed in the [PHP functions guide](php-functions.md).

## Dates

- **Zero offset identity.** Jiff normalizes a fixed zero offset to UTC. As a result `e` and `T` can report `UTC` where PHP can preserve a fixed `+00:00` and `GMT+0000`, or its separate `Z` identity. A nonzero fixed offset retains its offset.
- **Time zone data.** Named zones use Jiff’s available IANA data. PHP’s time zone build and Jiff’s data source may use different versions, historical records or definitions of the standard offset. Europe/Dublin in winter can disagree on the `I` daylight-saving flag even when the offset matches. The Dublin fixture compares the name, abbreviation and offsets without asserting `I`. In a local probe at midnight on 2026-01-03, the Debian PHP and Jiff system databases returned `I=1`, while Jiff 1.1.0’s bundled database returned `I=0`. At midnight on 1880-01-01 in Europe/Amsterdam, the system databases returned `AMT` at 1172 seconds east of UTC. The bundled database returned `BMT` at 1050 seconds east of UTC. Compare the deployed tzdata if historical offsets are part of your contract.
- **Offset seconds.** PHP can carry seconds in a fixed offset. For the RFC 9557 test annotations with offset seconds, the harness constructs a Jiff fixed zone explicitly instead of parsing those annotations as minute-precision Temporal offsets.
- **Range and precision.** The input must fit in the relevant Jiff type. PHP may represent more years. Date formatting truncates nanoseconds to the applicable microseconds or milliseconds. Carbon’s `toISOString()` rejects local year zero, represented by `None` in Rust. Formatting and relative times use English.

## Template boundaries

MiniJinja has its own HTML escaping rules. Compare formatter text before escaping when verifying PHP parity, and compare the final HTML separately. A `php_round` result that fits in a signed 64-bit integer and has no fraction is returned as an integer to reproduce ordinary PHP number display in a view. For arithmetic in Rust, the core’s `round` returns a float. See the [template reference](templates.md) for missing values, errors and date parsing.
