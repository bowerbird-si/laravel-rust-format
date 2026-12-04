# Dates

Use `laravel_rust_format_core::carbon` for PHP date letters and Carbon’s English relative times. Use Jiff 1 types directly, including those re-exported by Laravel for Rust under `laravel::time`.

| Input | Meaning |
| --- | --- |
| `jiff::ZonedDateTime` | Date and time in its own zone |
| `jiff::Timestamp` | Instant displayed in UTC |
| `jiff::civil::DateTime` | Wall time interpreted in UTC |
| `jiff::civil::Date` | Midnight UTC on that date |

These types also work by reference. `CarbonInput::to_zoned_datetime` returns a `Result`. Jiff’s timestamp range is narrower than its civil range, so a civil date or time outside the UTC timestamp range returns an error. Formatting, comparisons, calendar properties and relative-time helpers propagate that error. Use a named zone when you need its name, its abbreviation or its daylight-saving rules.

## PHP date letters

Pass the PHP pattern directly to `carbon::format(date, pattern)`. PHP patterns use bare letters such as `Y-m-d`. A backslash escapes the next character, a final backslash emits a NUL byte, and unrecognized characters are copied through.

```rust
use jiff::civil::date;
use laravel_rust_format_core::carbon;

assert_eq!(carbon::format(date(2027, 1, 1), r"o-\WW").unwrap(), "2026-W53");
assert_eq!(carbon::format(date(2026, 12, 3), "l jS F").unwrap(), "Thursday 3rd December");
```

The example values below use `2026-12-03T14:30:07.123456+01:00[Europe/Amsterdam]`.

| Letter | Meaning | Example |
| --- | --- | --- |
| `d` | Day of month, two digits | `03` |
| `D` | Weekday abbreviation | `Thu` |
| `j` | Day of month | `3` |
| `l` | Full weekday name | `Thursday` |
| `N` | ISO weekday, Monday = 1 | `4` |
| `S` | English ordinal suffix | `rd` |
| `w` | Weekday number, Sunday = 0 | `4` |
| `z` | Day of year, January 1 = 0 | `336` |
| `W` | ISO week number, two digits | `49` |
| `F` | Full month name | `December` |
| `m` | Month number, two digits | `12` |
| `M` | Month abbreviation | `Dec` |
| `n` | Month number | `12` |
| `t` | Number of days in the month | `31` |
| `L` | Leap year flag | `0` |
| `o` | ISO week-numbering year | `2026` |
| `X` | Year with an explicit sign | `+2026` |
| `x` | Year with a sign when expansion requires it | `2026` |
| `Y` | Year, at least four digits | `2026` |
| `y` | Two-digit year | `26` |
| `a` | Lowercase meridiem | `pm` |
| `A` | Uppercase meridiem | `PM` |
| `B` | Swatch Internet Time in whole beats | `604` |
| `g` | Hour on a 12-hour clock | `2` |
| `G` | Hour on a 24-hour clock | `14` |
| `h` | Hour on a 12-hour clock, two digits | `02` |
| `H` | Hour on a 24-hour clock, two digits | `14` |
| `i` | Minute, two digits | `30` |
| `s` | Second, two digits | `07` |
| `u` | Fractional second in microseconds, six digits | `123456` |
| `v` | Fractional second in milliseconds, three digits | `123` |
| `e` | Time zone identifier | `Europe/Amsterdam` |
| `I` | Time zone daylight saving flag | `0` |
| `O` | UTC offset without a colon | `+0100` |
| `P` | UTC offset with a colon | `+01:00` |
| `p` | Colonized offset, with `Z` for UTC | `+01:00` |
| `T` | Time zone abbreviation | `CET` |
| `Z` | Offset in seconds east of UTC | `3600` |
| `c` | ISO 8601 date and time | `2026-12-03T14:30:07+01:00` |
| `r` | RFC 2822 date and time | `Thu, 03 Dec 2026 14:30:07 +0100` |
| `U` | Whole Unix seconds, rounded down | `1796304607` |

## Carbon string conversions

The helpers below use the same Amsterdam input. They return `Result<String>`. The exception is `to_iso_string`, which returns `Result<Option<String>>` and uses `Ok(None)` for local year zero. `to_iso_string` converts to UTC. The other helpers keep the input zone.

| Carbon method | Rust helper | Output |
| --- | --- | --- |
| `toIso8601String()` | `to_iso8601_string` | `2026-12-03T14:30:07+01:00` |
| `toISOString()` | `to_iso_string` | `2026-12-03T13:30:07.123456Z` |
| `toDateString()` | `to_date_string` | `2026-12-03` |
| `toTimeString()` | `to_time_string` | `14:30:07` |
| `toDateTimeString()` | `to_date_time_string` | `2026-12-03 14:30:07` |
| `toAtomString()` | `to_atom_string` | `2026-12-03T14:30:07+01:00` |
| `toRfc2822String()` | `to_rfc2822_string` | `Thu, 03 Dec 2026 14:30:07 +0100` |
| `toFormattedDateString()` | `to_formatted_date_string` | `Dec 3, 2026` |
| `toDayDateTimeString()` | `to_day_date_time_string` | `Thu, Dec 3, 2026 2:30 PM` |
| `toCookieString()` | `to_cookie_string` | `Thursday, 03-Dec-2026 14:30:07 CET` |
| `toRssString()` | `to_rss_string` | `Thu, 03 Dec 2026 14:30:07 +0100` |
| `toW3cString()` | `to_w3c_string` | `2026-12-03T14:30:07+01:00` |

For a different fractional precision, use `format` with `u` for microseconds or `v` for milliseconds. Both truncate extra digits.

## Relative time with `diff_for_humans`

The core always takes a comparison instant. Use `Relative::Now(now)` for the omitted PHP argument, or `Relative::To(&other)` when the PHP call passed a date. The interval is calendar-aware and is calculated in the subject’s zone. The default displays one part, down to seconds.

```rust
use laravel_rust_format_core::carbon::{DiffForHumans, Relative, diff_for_humans};

let now: jiff::ZonedDateTime = "2026-12-03T14:30:00+00:00[UTC]".parse().unwrap();
let date = jiff::civil::date(2026, 12, 3).at(12, 0, 0, 0);
assert_eq!(diff_for_humans(date, Relative::To(&now)).unwrap(), "2 hours before");
assert_eq!(diff_for_humans(date, Relative::Now(now.clone())).unwrap(), "2 hours ago");
assert_eq!(
    DiffForHumans::new().parts(2).join().apply(date, Relative::Now(now)).unwrap(),
    "2 hours and 30 minutes ago",
);
```

The comparison instant and the wording are independent. Set the wording with `syntax`.

| Carbon syntax | Rust | Wording |
| --- | --- | --- |
| Auto (0) | `DiffSyntax::Auto` | Clock wording for `Now`, comparison wording for `To` |
| Absolute (1) | `DiffSyntax::Absolute` or `.absolute()` | Quantity and unit |
| Relative to now (2) | `DiffSyntax::RelativeToNow` | `ago` or `from now` |
| Relative to other (3) | `DiffSyntax::RelativeToOther` | `before` or `after` |

| Carbon option | Builder method | Effect |
| --- | --- | --- |
| `short` | `.short()` | Compact unit labels |
| `parts` | `.parts(n)` | Maximum part count. Use `-1` for all parts as in Carbon’s options array. |
| `join` | `.join()`, `.join_with(glue)`, `.join_with_last(glue, last)`, `.join_using(&callback)` | English conjunction, custom separators, or a Rust callback. The default is space-separated. |
| `aUnit` | `.a_unit()` | Uses English articles for singular units where Carbon does. |
| `minimumUnit` | `.minimum_unit(unit)` | Sets the smallest displayed unit and the unit used for an empty difference. |
| `skip` | `.skip(&units)` | Skips selected units using their names, plurals or shortcuts. |

`options(mask)` replaces the flag mask. These methods set individual flags.

| Flag | Builder method | Effect |
| --- | --- | --- |
| `NO_ZERO_DIFF` (1) | `.no_zero_diff()` | Uses one unit for an empty difference. |
| `JUST_NOW` (2) | `.just_now()` | Uses `just now` for an empty clock-relative difference. |
| `ONE_DAY_WORDS` (4) | `.one_day_words()` | Uses `yesterday` or `tomorrow` in long, single-part clock wording. |
| `TWO_DAY_WORDS` (8) | `.two_day_words()` | Uses `before yesterday` or `after tomorrow` in long, single-part clock wording. |
| `SEQUENTIAL_PARTS_ONLY` (16) | `.sequential_parts_only()` | Stops after the first missing unit once output has begun. |
| `ROUND` (32) | `.round()` | Rounds excess parts to the nearest, with ties up. |
| `FLOOR` (64) | `.floor()` | Rounds down on Carbon’s reference calendar. |
| `CEIL` (128) | `.ceil()` | Rounds excess parts up. |

When multiple rounding flags are set, `ROUND` takes precedence, then `CEIL`, then `FLOOR`. Rounding uses the full interval before the display cutoff, including fractional seconds. [Known time zone differences](parity.md#dates)

## Calendar arithmetic and comparisons

Calendar functions live in `laravel_rust_format_core::carbon` and accept any `CarbonInput`. Pass a Jiff `ZonedDateTime` when the zone matters. Civil dates and timestamps are interpreted in UTC. Pass dates by reference to keep using the originals.

```rust
use jiff::civil::date;
use laravel_rust_format_core::carbon::{add_months, add_months_no_overflow, end_of_month};

let jan_31 = date(2024, 1, 31);
assert_eq!(add_months(jan_31, 1).unwrap().date(), date(2024, 3, 2));
assert_eq!(add_months_no_overflow(jan_31, 1).unwrap().date(), date(2024, 2, 29));
assert_eq!(
    end_of_month(date(2024, 2, 1)).unwrap().datetime().to_string(),
    "2024-02-29T23:59:59.999999",
);
```

Whole calendar days normally preserve the local time on the clock. Hours represent elapsed time, so 24 hours can land at a different local time. Fractional days apply the whole calendar days first, then add the fractional remainder as elapsed time.

```rust
use jiff::ZonedDateTime;
use laravel_rust_format_core::carbon::{
    DifferenceOptions, add_days, add_hours, diff_in_days, diff_in_days_with, is_tomorrow,
};

let now: ZonedDateTime = "2024-03-10T00:00:00-05:00[America/New_York]".parse().unwrap();
let tomorrow = add_days(&now, 1).unwrap();
assert_eq!(tomorrow.hour(), 0);
assert_eq!(add_hours(&now, 24).unwrap().hour(), 1);
assert!(is_tomorrow(&tomorrow, &now).unwrap());
assert_eq!(diff_in_days(&tomorrow, &now).unwrap(), -1.0);
assert_eq!(
    diff_in_days_with(&now, &tomorrow, DifferenceOptions::default().utc(true)).unwrap(),
    23.0 / 24.0,
);
```

Use a `CalendarUnit` to dispatch at runtime. The supported units vary by operation. For example, Carbon can add a century, but its `diffInUnit()` has no century unit. `DifferenceOptions::default()` uses signed results and Carbon's default zone handling. The filtered weekday and weekend-day functions return integer counts.

## Localized formats and relative times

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

assert_eq!(iso_format(time, "dddd, MMMM Do [at] LT").unwrap(), "Thursday, February 29th at 2:30 PM");
assert_eq!(translated_format_in(russian, day, "j F").unwrap(), "29 февраля");
assert_eq!(calendar_in(french, time, day).unwrap(), "Aujourd’hui à 14:30");

let now = "2024-02-29T14:30:00+00:00[UTC]".parse().unwrap();
let earlier = day.at(12, 30, 0, 0);
assert_eq!(diff_for_humans_in(french, earlier, Relative::Now(now)).unwrap(), "il y a 2 heures");
```

Month and weekday forms can depend on the full format. For example, Polish `MMMM` yields
`luty`, while `D MMMM` yields `29 lutego` on February 29. Carbon's `e`
token numbers weekdays from Sunday. Locale week settings apply to `w` and `g` families.

`calendar` uses the subject's time zone to interpret the comparison date. Use `Relative::To`
for localized before/after wording or `Relative::Now` for localized ago/from-now wording.
References are explicit and the results are independent of the system clock.

Community package, not affiliated with Laravel.
