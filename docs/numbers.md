# Numbers

Use `laravel_rust_format_core::number` for Laravel’s `Illuminate\Support\Number` helpers in English. Use [`php::number_format`](php-functions.md) for PHP’s separate half-away-from-zero formatter. The English decimal formatter follows ICU’s half-even rounding.

## Integers, floats and precision

Functions accept `impl Into<PhpNumber>`. Integers in the signed 64-bit range keep their digits. Wider integers outside that range convert to `f64`. To accept numeric text from PHP data, parse it with `PhpNumber::from_numeric_str`.

```rust
use laravel_rust_format_core::{number, number::Precision, PhpNumber};

assert_eq!(PhpNumber::from_numeric_str("9007199254740993"), Some(PhpNumber::Int(9007199254740993)));
assert_eq!(PhpNumber::from_numeric_str(" 1.5e3 "), Some(PhpNumber::Float(1500.0)));
assert_eq!(PhpNumber::from_numeric_str("12abc"), None);

assert_eq!(number::format(1234.56789), "1,234.568");
assert_eq!(number::format_with(12.3, Precision::Exact(2)), "12.30");
assert_eq!(number::format_with(12.3, Precision::Max(2)), "12.3");
assert_eq!(number::format_with(5.125, Precision::Max(2)), "5.12");
```

Use `Precision::Exact(n)` for PHP’s `precision` argument and `Precision::Max(n)` for `maxPrecision`. If PHP supplied both, use `Max`. The English decimal default is up to three fractional digits.

## Units, currencies and ordinals

```rust
use laravel_rust_format_core::number::{self, IcuData, Precision};

assert_eq!(number::file_size(1000), "1 KB");
assert_eq!(number::file_size_with(2560, Precision::Max(2)), "2.5 KB");
assert_eq!(number::percentage(50, 1), "50.0%");
assert_eq!(number::abbreviate(999.5, 0), "1K");
assert_eq!(number::for_humans_with(1200, Precision::Max(2), false), "1.2 thousand");
assert_eq!(number::ordinal(-1), "−1st");
assert_eq!(
    number::currency_with(-1234.5, "CHF", IcuData::Icu76, Some(1)).as_deref(),
    Some("-CHF\u{a0}1,234.5"),
);
```

| Helper | Behavior |
| --- | --- |
| `file_size`, `file_size_with` | Scales by 1024 and switches units when the next magnitude exceeds 0.9. Defaults to zero fractional digits. |
| `percentage`, `percentage_with` | Takes percentage points. Pass `50` for fifty percent and `0` for the PHP default precision. |
| `abbreviate`, `abbreviate_with` | Uses compact units such as `K`. Rounding can promote the unit. |
| `for_humans`, `for_humans_with` | Spells out units. The last argument of `for_humans_with` selects abbreviated labels when true. |
| `ordinal` | The number and its suffix are chosen separately, as in ICU. Negative ordinals can use the Unicode minus sign U+2212. |
| `currency`, `currency_with` | Returns `Option<String>`. PHP returns `false` for a rejected code. An empty code selects USD. With no precision override, the currency determines how many digits to show. |

`currency_with` lets you select the ICU data version: `IcuData::Icu72` (the default, matching production's PHP 8.4 / ICU 72.1) or `IcuData::Icu76`. Currency amounts go through `f64`, as in PHP’s `formatCurrency()`. Keep non-breaking spaces intact when comparing currency strings.

## Range helpers

```rust
use laravel_rust_format_core::{number, PhpNumber::{Float, Int}};

assert_eq!(number::trim(12.0), Int(12));
assert_eq!(number::clamp(25, 0, 10.0), Float(10.0));
assert_eq!(number::pairs(10, 5).unwrap(), [[Int(0), Int(4)], [Int(5), Int(9)], [Int(10), Int(10)]]);
```

`trim` converts whole floats to integers when they would round-trip that way through PHP JSON. `clamp` keeps the type of the selected argument. `pairs` creates a list of inclusive ranges, starting at zero with an offset of one. Use `pairs_with(to, by, start, offset)` for other bounds. The step uses its magnitude. Zero is an error, as is a step too small to advance the current bound at floating-point precision.
