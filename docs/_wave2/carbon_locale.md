## Guide

Carbon offers two format languages. `iso_format` uses Moment-style tokens and escapes literal text
with brackets. `translated_format` uses PHP `date()` letters and translates month names, weekday
names, meridiems and ordinal suffixes. Both helpers use English by default. Pass a `Locale` to the
corresponding `_in` helper to select a translation for a single call.

```rust
use laravel_rust_format_core::carbon::{
    Locale, Relative, calendar_in, diff_for_humans_in, iso_format, translated_format_in,
};

let day = jiff::civil::date(2024, 2, 29);
let time = day.at(14, 30, 0, 0);
let french = Locale::new("fr");
let russian = Locale::new("ru");

assert_eq!(iso_format(time, "dddd, MMMM Do [at] LT"), "Thursday, February 29th at 2:30 PM");
assert_eq!(translated_format_in(russian, day, "j F"), "29 февраля");
assert_eq!(calendar_in(french, time, day), "Aujourd’hui à 14:30");

let now = "2024-02-29T14:30:00+00:00[UTC]".parse().unwrap();
let earlier = day.at(12, 30, 0, 0);
assert_eq!(diff_for_humans_in(french, earlier, Relative::Now(now)), "il y a 2 heures");
```

Month and weekday forms can depend on the full format. For example, Polish `MMMM` yields
`luty`, while `D MMMM` yields `29 lutego` on February 29. Carbon's `e`
token numbers weekdays from Sunday. Locale week settings apply to `w` and `g` families.

`calendar` uses the subject's time zone to interpret the comparison date. Use `Relative::To`
for localized before/after wording or `Relative::Now` for localized ago/from-now wording.
References are explicit and the results are independent of the system clock.

## Migrating

| PHP/Blade call | Rust call |
| --- | --- |
| `$date->locale($code)` | `Locale::new(code)` selects the locale passed to `_in` helpers |
| `$date->locale()` | `locale.code()` returns the resolved code |
| `$date->isoFormat($pattern)` | `iso_format(date, pattern)` |
| `$date->locale($code)->isoFormat($pattern)` | `iso_format_in(locale, date, pattern)` |
| `$date->translatedFormat($pattern)` | `translated_format(date, pattern)` |
| `$date->locale($code)->translatedFormat($pattern)` | `translated_format_in(locale, date, pattern)` |
| `$date->calendar($reference)` | `calendar(date, reference)` |
| `$date->locale($code)->calendar($reference)` | `calendar_in(locale, date, reference)` |
| `$date->locale($code)->diffForHumans($other)` | `diff_for_humans_in(locale, date, Relative::To(&other))` |
| `$date->locale($code)->diffForHumans()` | `diff_for_humans_in(locale, date, Relative::Now(now))` |

## Limits

- The default locale data covers `ar`, `cs`, `da`, `de`, `el`, `en`, `en_GB`, `es`, `fi`,
  `fr`, `he`, `hi`, `id`, `it`, `ja`, `ko`, `nb`, `nl`, `pl`, `pt`, `pt_BR`, `ru`, `sv`,
  `th`, `tr`, `uk`, `vi` and `zh_CN`. Enable `carbon-locale-all` for all 824 shipped codes.
  Other codes fall back through installed parents to English. `auto` is English.
- Locale data is pinned to Carbon 3.15.1. Custom translators, caller-defined aliases, custom
  calendar patterns, and the optional second argument to `isoFormat` are outside the Rust API.
- Localized `diff_for_humans_in` uses Carbon's default one-part options. The English
  `DiffForHumans` builder offers the other options. Calendar references are plain dates or
  times without an independently selected locale.
- Carbon limits fractional formatting to microseconds. Jiff preserves its own timezone database
  metadata and represents fixed zero offset as UTC, so it cannot retain PHP's distinct `Z`,
  `+00:00` and `UTC` timezone labels.
- Regenerate the locale tables with `php8.4 conformance/tools/carbon_locale_data.php`. Run
  `python3 conformance/tools/carbon_locale_cases.py` and `conformance/generate.sh carbon_locale`
  to refresh the curated conformance corpus. Pass `--all-locales` to the case generator for
  a temporary sweep of the optional catalogue.
