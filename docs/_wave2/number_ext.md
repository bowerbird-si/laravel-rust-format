## Guide

Enable the `number-ext` feature and import the functions from `laravel_rust_format_core::number`. Pass an explicit `IcuData` when output must match a particular PHP runtime.

```rust
use laravel_rust_format_core::number::{
    IcuData, Locale, Precision, parse_int, spell, spell_ordinal, spell_with,
};

assert_eq!(spell(-21.05), "minus twenty-one point zero five");
assert_eq!(spell_ordinal(123), "one hundred twenty-third");
assert_eq!(spell_with(10, Some(2), Some(10)), "10");
assert_eq!(parse_int("−1,234.50 kg"), Some(-1234));
assert_eq!(parse_int("12,34"), None);

let french = Locale::new("fr", IcuData::Icu76).unwrap().with_currency("EUR");
assert_eq!(french.format(1234.5, None), "1\u{202f}234,5");
assert_eq!(french.percentage(12.5, Precision::Exact(1)), "12,5\u{a0}%");
assert_eq!(french.currency(1234.5, None, None).as_deref(), Some("1\u{202f}234,50\u{a0}€"));

let india = Locale::new("en_IN", IcuData::Icu76).unwrap();
assert_eq!(india.format(1234567.5, None), "12,34,567.5");
assert_eq!(india.spell(100000, None, None).as_deref(), Ok("one lakh"));
```

Pass `None` to `Locale::format` for ICU's locale defaults. `Precision::Exact(n)` pads with trailing zeros and `Precision::Max(n)` caps the fractional digits. Pass `None` to `Locale::currency` for its currency's usual precision. A percent input is already a percentage, so 12.5 displays as 12.5 percent.

Construct a context per locale and keep it for a request or closure. `with_currency` returns a copy with a different default currency. An explicit code in `Locale::currency` overrides that context's currency. A PHP-empty code (the empty string or `"0"`) uses its default.

English parsing accepts a valid numeric prefix, including Unicode decimal digits and ICU's grouping equivalents. Leading whitespace and inconsistent group widths can cause parsing to return `None`. `parse_int` returns a signed 64-bit integer and follows ICU's truncation and overflow behavior. `parse_float` preserves signed zero. `parse_with` selects `ParseType::Int32`, `Int64`, or `Float` and an ICU table. The explicit PHP type values `null` and `NumberFormatter::TYPE_DEFAULT` raise `ValueError` on both tested runtimes.

## Migrating

| PHP/Blade call | Rust call |
| --- | --- |
| `Number::spell($n)` | `number::spell(n)` |
| `Number::spell($n, after: 2, until: 10)` | `number::spell_with(n, Some(2), Some(10))` |
| `Number::spell($n, locale: 'en_GB')` | `locale.spell(n, None, None)?` on an `en_GB` context |
| `Number::spellOrdinal($n)` | `number::spell_ordinal(n)` or `locale.spell_ordinal(n)?` |
| `Number::ordinal($n, locale: 'en_GB')` | `locale.ordinal(n)?` on an `en_GB` context |
| `Number::parse($s)` | `number::parse(s)` |
| `Number::parse($s, NumberFormatter::TYPE_INT32)` | `number::parse_with(s, ParseType::Int32, icu)?` |
| `Number::parseInt($s)` | `number::parse_int(s)` |
| `Number::parseFloat($s)` | `number::parse_float(s)` |
| `Number::format($n, locale: 'fr')` | `locale.format(n, None)` on a French context |
| `Number::percentage($n, precision: 2, locale: 'fr')` | `locale.percentage(n, Precision::Exact(2))` |
| `Number::currency($n, in: 'EUR', locale: 'fr')` | `locale.currency(n, Some("EUR"), None)` |
| `Number::useLocale('fr')` | Bind `Locale::new("fr", icu)?` to the request or caller's context |
| `Number::withLocale('fr', $callback)` | Pass `Locale::new("fr", icu)?` to the closure |
| `Number::defaultLocale()` | `locale.id()` |
| `Number::useCurrency('EUR')` | Bind `locale.with_currency("EUR")` as the caller's context |
| `Number::withCurrency('EUR', $callback)` | Pass `locale.with_currency("EUR")` to the closure |
| `Number::defaultCurrency()` | `locale.default_currency()` |

## Limits

Decimal, percentage and currency output covers all 869 locale IDs from ICU 76.1 (including their default digit sets) and currency overrides from its public bundles. The additional read-only tables are about 466 KiB for ICU 76.1, so the complete set is bundled under `number-ext`. Locale IDs support hyphens and case variants. ICU alias resolution, arbitrary locale fallback and numbering-system keywords such as `en-u-nu-arab` are outside the table lookup and return `Unsupported`.

Parsing uses the English decimal grammar. Spellout, spelled ordinals and numeric ordinal contexts support `en`, `en_US`, `en_GB`, `en_AU`, `en_CA` and `en_IN`. English India spellout uses lakh and crore where its ICU rules select them. Other locales return `Unsupported` for these operations. The spellout thresholds can still select decimal formatting in any listed locale. PHP's spelled ordinals have no thresholds.

Large English spellouts preserve ICU's differences between integer and float inputs. For example, an integer of 10¹⁸ displays as grouped digits, and the same value as a float uses ICU's bounded substitution and spells an amount based on 2⁵⁴. PHP returns `false` on parse failure. It can also return the signed minimum for an integer parse of `NaN`, which is retained.

No output differences were found between PHP 8.4.27 and PHP 8.5.12 with ICU 76.1 in the generated cases. The production fixture job must run `php conformance/tools/number_ext_data.php` in the same PHP 8.4 / ICU 72 image used by `number_currency_data.php`. Include `crates/core/src/number/ext/data/` in its upload and download artifact so the generated registry selects ICU 72 alongside ICU 76. The versioned APIs return `Unsupported` if that version's extension table is absent. Until the ICU 72 table is generated, the English short forms use ICU 76 data.
