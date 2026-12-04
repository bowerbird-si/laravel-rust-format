## Guide

Enable the core crate's `carbon-calendar` feature if you disable default features. Calendar functions live in `laravel_rust_format_core::carbon` and accept any `CarbonInput`. Pass a Jiff `ZonedDateTime` when the zone matters. Civil dates and timestamps are interpreted in UTC. Pass dates by reference to keep using the originals.

```rust
use jiff::civil::date;
use laravel_rust_format_core::carbon::{add_months, add_months_no_overflow, end_of_month};

let jan_31 = date(2024, 1, 31);
assert_eq!(add_months(jan_31, 1)?.date(), date(2024, 3, 2));
assert_eq!(add_months_no_overflow(jan_31, 1)?.date(), date(2024, 2, 29));
assert_eq!(
    end_of_month(date(2024, 2, 1))?.datetime().to_string(),
    "2024-02-29T23:59:59.999999",
);
# Ok::<(), laravel_rust_format_core::Error>(())
```

Whole calendar days normally preserve the local time on the clock. Hours represent elapsed time, so 24 hours can land at a different local time. Fractional days apply the whole calendar days first, then add the fractional remainder as elapsed time.

```rust
use jiff::ZonedDateTime;
use laravel_rust_format_core::carbon::{
    DifferenceOptions, add_days, add_hours, diff_in_days, diff_in_days_with, is_tomorrow,
};

let now: ZonedDateTime = "2024-03-10T00:00:00-05:00[America/New_York]".parse().unwrap();
let tomorrow = add_days(&now, 1)?;
assert_eq!(tomorrow.hour(), 0);
assert_eq!(add_hours(&now, 24)?.hour(), 1);
assert!(is_tomorrow(&tomorrow, &now)?);
assert_eq!(diff_in_days(&tomorrow, &now)?, -1.0);
assert_eq!(
    diff_in_days_with(&now, &tomorrow, DifferenceOptions::default().utc(true))?,
    23.0 / 24.0,
);
# Ok::<(), laravel_rust_format_core::Error>(())
```

Use a `CalendarUnit` to dispatch at runtime. The supported units vary by operation. For example, Carbon can add a century, but its `diffInUnit()` has no century unit. `DifferenceOptions::default()` uses signed results and Carbon's default zone handling. The filtered weekday and weekend-day functions return integer counts.

## Migrating

Each Rust function takes the PHP receiver as its first argument. The rows below omit that argument.

| PHP/Blade call | Rust call |
| --- | --- |
| `addMicroseconds($value)` | `add_microseconds(value)` |
| `addMilliseconds($value)` | `add_milliseconds(value)` |
| `addSeconds($value)` | `add_seconds(value)` |
| `addMinutes($value)` | `add_minutes(value)` |
| `addHours($value)` | `add_hours(value)` |
| `addDays($value)` | `add_days(value)` |
| `addWeeks($value)` | `add_weeks(value)` |
| `addMonths($value)` | `add_months(value)` |
| `addMonthsNoOverflow($value)` | `add_months_no_overflow(value)` |
| `addMonthsWithOverflow($value)` | `add_months_with_overflow(value)` |
| `addQuarters($value)` | `add_quarters(value)` |
| `addQuartersNoOverflow($value)` | `add_quarters_no_overflow(value)` |
| `addQuartersWithOverflow($value)` | `add_quarters_with_overflow(value)` |
| `addYears($value)` | `add_years(value)` |
| `addYearsNoOverflow($value)` | `add_years_no_overflow(value)` |
| `addYearsWithOverflow($value)` | `add_years_with_overflow(value)` |
| `addDecades($value)` | `add_decades(value)` |
| `addDecadesNoOverflow($value)` | `add_decades_no_overflow(value)` |
| `addDecadesWithOverflow($value)` | `add_decades_with_overflow(value)` |
| `addCenturies($value)` | `add_centuries(value)` |
| `addCenturiesNoOverflow($value)` | `add_centuries_no_overflow(value)` |
| `addCenturiesWithOverflow($value)` | `add_centuries_with_overflow(value)` |
| `addMillennia($value)` | `add_millennia(value)` |
| `addMillenniaNoOverflow($value)` | `add_millennia_no_overflow(value)` |
| `addMillenniaWithOverflow($value)` | `add_millennia_with_overflow(value)` |
| `addWeekdays($value)` | `add_weekdays(value)` |
| `addUnit($unit, $value)` | `add_unit(unit, value)` |
| `addUnit($unit, $value, $overflow)` | `add_unit_with_overflow(unit, value, overflow)` |
| `add($interval)` | `add_span(span)` |
| `subMicroseconds($value)` | `sub_microseconds(value)` |
| `subMilliseconds($value)` | `sub_milliseconds(value)` |
| `subSeconds($value)` | `sub_seconds(value)` |
| `subMinutes($value)` | `sub_minutes(value)` |
| `subHours($value)` | `sub_hours(value)` |
| `subDays($value)` | `sub_days(value)` |
| `subWeeks($value)` | `sub_weeks(value)` |
| `subMonths($value)` | `sub_months(value)` |
| `subMonthsNoOverflow($value)` | `sub_months_no_overflow(value)` |
| `subMonthsWithOverflow($value)` | `sub_months_with_overflow(value)` |
| `subQuarters($value)` | `sub_quarters(value)` |
| `subQuartersNoOverflow($value)` | `sub_quarters_no_overflow(value)` |
| `subQuartersWithOverflow($value)` | `sub_quarters_with_overflow(value)` |
| `subYears($value)` | `sub_years(value)` |
| `subYearsNoOverflow($value)` | `sub_years_no_overflow(value)` |
| `subYearsWithOverflow($value)` | `sub_years_with_overflow(value)` |
| `subDecades($value)` | `sub_decades(value)` |
| `subDecadesNoOverflow($value)` | `sub_decades_no_overflow(value)` |
| `subDecadesWithOverflow($value)` | `sub_decades_with_overflow(value)` |
| `subCenturies($value)` | `sub_centuries(value)` |
| `subCenturiesNoOverflow($value)` | `sub_centuries_no_overflow(value)` |
| `subCenturiesWithOverflow($value)` | `sub_centuries_with_overflow(value)` |
| `subMillennia($value)` | `sub_millennia(value)` |
| `subMillenniaNoOverflow($value)` | `sub_millennia_no_overflow(value)` |
| `subMillenniaWithOverflow($value)` | `sub_millennia_with_overflow(value)` |
| `subWeekdays($value)` | `sub_weekdays(value)` |
| `subUnit($unit, $value)` | `sub_unit(unit, value)` |
| `subUnit($unit, $value, $overflow)` | `sub_unit_with_overflow(unit, value, overflow)` |
| `sub($interval)` | `sub_span(span)` |
| `diffInMicroseconds($other)` | `diff_in_microseconds(other)` |
| `diffInMicroseconds($other, $absolute, $utc)` | `diff_in_microseconds_with(other, options)` |
| `diffInMilliseconds($other)` | `diff_in_milliseconds(other)` |
| `diffInMilliseconds($other, $absolute, $utc)` | `diff_in_milliseconds_with(other, options)` |
| `diffInSeconds($other)` | `diff_in_seconds(other)` |
| `diffInSeconds($other, $absolute, $utc)` | `diff_in_seconds_with(other, options)` |
| `diffInMinutes($other)` | `diff_in_minutes(other)` |
| `diffInMinutes($other, $absolute, $utc)` | `diff_in_minutes_with(other, options)` |
| `diffInHours($other)` | `diff_in_hours(other)` |
| `diffInHours($other, $absolute, $utc)` | `diff_in_hours_with(other, options)` |
| `diffInDays($other)` | `diff_in_days(other)` |
| `diffInDays($other, $absolute, $utc)` | `diff_in_days_with(other, options)` |
| `diffInWeeks($other)` | `diff_in_weeks(other)` |
| `diffInWeeks($other, $absolute, $utc)` | `diff_in_weeks_with(other, options)` |
| `diffInMonths($other)` | `diff_in_months(other)` |
| `diffInMonths($other, $absolute, $utc)` | `diff_in_months_with(other, options)` |
| `diffInQuarters($other)` | `diff_in_quarters(other)` |
| `diffInQuarters($other, $absolute, $utc)` | `diff_in_quarters_with(other, options)` |
| `diffInYears($other)` | `diff_in_years(other)` |
| `diffInYears($other, $absolute, $utc)` | `diff_in_years_with(other, options)` |
| `diffInWeekdays($other)` | `diff_in_weekdays(other)` |
| `diffInWeekdays($other, $absolute, $utc)` | `diff_in_weekdays_with(other, options)` |
| `diffInWeekendDays($other)` | `diff_in_weekend_days(other)` |
| `diffInWeekendDays($other, $absolute, $utc)` | `diff_in_weekend_days_with(other, options)` |
| `diffInUnit($unit, $other, $absolute, $utc)` | `diff_in_unit(other, unit, options)` |
| `diffIn*($other, absolute: true)` | `DifferenceOptions::default().absolute(true)` |
| `diffIn*($other, utc: true)` | `DifferenceOptions::default().utc(true)` |
| `startOfMillisecond()` | `start_of_millisecond()` |
| `startOfSecond()` | `start_of_second()` |
| `startOfMinute()` | `start_of_minute()` |
| `startOfHour()` | `start_of_hour()` |
| `startOfDay()` | `start_of_day()` |
| `startOfWeek()` | `start_of_week()` |
| `startOfMonth()` | `start_of_month()` |
| `startOfQuarter()` | `start_of_quarter()` |
| `startOfYear()` | `start_of_year()` |
| `startOfDecade()` | `start_of_decade()` |
| `startOfCentury()` | `start_of_century()` |
| `startOfMillennium()` | `start_of_millennium()` |
| `startOf($unit)` | `start_of_unit(unit)` |
| `startOfWeek($weekday)` | `start_of_week_on(weekday)` |
| `isStartOfDay()` | `is_start_of_day()` |
| `isStartOfDay($checkMicroseconds)` | `is_start_of_day_with_precision(check_microseconds)` |
| `isStartOfDay(interval: $interval)` | `is_start_of_day_with_interval(span)` |
| `endOfMillisecond()` | `end_of_millisecond()` |
| `endOfSecond()` | `end_of_second()` |
| `endOfMinute()` | `end_of_minute()` |
| `endOfHour()` | `end_of_hour()` |
| `endOfDay()` | `end_of_day()` |
| `endOfWeek()` | `end_of_week()` |
| `endOfMonth()` | `end_of_month()` |
| `endOfQuarter()` | `end_of_quarter()` |
| `endOfYear()` | `end_of_year()` |
| `endOfDecade()` | `end_of_decade()` |
| `endOfCentury()` | `end_of_century()` |
| `endOfMillennium()` | `end_of_millennium()` |
| `endOf($unit)` | `end_of_unit(unit)` |
| `endOfWeek($weekday)` | `end_of_week_on(weekday)` |
| `isEndOfDay()` | `is_end_of_day()` |
| `isEndOfDay($checkMicroseconds)` | `is_end_of_day_with_precision(check_microseconds)` |
| `isEndOfDay(interval: $interval)` | `is_end_of_day_with_interval(span)` |
| `eq($other)` | `eq(other)` |
| `ne($other)` | `ne(other)` |
| `gt($other)` | `gt(other)` |
| `gte($other)` | `gte(other)` |
| `lt($other)` | `lt(other)` |
| `lte($other)` | `lte(other)` |
| `min($other)` | `min(other)` |
| `max($other)` | `max(other)` |
| `average($other)` | `average(other)` |
| `isBirthday($other)` | `is_birthday(other)` |
| `between($a, $b, $inclusive)` | `between(a, b, inclusive)` |
| `betweenIncluded($a, $b)` | `between_included(a, b)` |
| `betweenExcluded($a, $b)` | `between_excluded(a, b)` |
| `closest($a, $b)` | `closest(a, b)` |
| `farthest($a, $b)` | `farthest(a, b)` |
| `isSameMicrosecond($other)` | `is_same_microsecond(other)` |
| `isSameMillisecond($other)` | `is_same_millisecond(other)` |
| `isSameSecond($other)` | `is_same_second(other)` |
| `isSameMinute($other)` | `is_same_minute(other)` |
| `isSameHour($other)` | `is_same_hour(other)` |
| `isSameDay($other)` | `is_same_day(other)` |
| `isSameWeek($other)` | `is_same_week(other)` |
| `isSameMonth($other)` | `is_same_month(other)` |
| `isSameQuarter($other)` | `is_same_quarter(other)` |
| `isSameYear($other)` | `is_same_year(other)` |
| `isSameDecade($other)` | `is_same_decade(other)` |
| `isSameCentury($other)` | `is_same_century(other)` |
| `isSameMillennium($other)` | `is_same_millennium(other)` |
| `isSameUnit($unit, $other)` | `is_same_unit(other, unit)` |
| `isSameMonth($other, $ofSameYear)` | `is_same_month_with_year(other, of_same_year)` |
| `isSameQuarter($other, $ofSameYear)` | `is_same_quarter_with_year(other, of_same_year)` |
| `isWeekday()` | `is_weekday()` |
| `isWeekend()` | `is_weekend()` |
| `isMonday()` | `is_monday()` |
| `isTuesday()` | `is_tuesday()` |
| `isWednesday()` | `is_wednesday()` |
| `isThursday()` | `is_thursday()` |
| `isFriday()` | `is_friday()` |
| `isSaturday()` | `is_saturday()` |
| `isSunday()` | `is_sunday()` |
| `isLeapYear()` | `is_leap_year()` |
| `isLongYear()` | `is_long_year()` |
| `isLongIsoYear()` | `is_long_iso_year()` |
| `isLastOfMonth()` | `is_last_of_month()` |
| `isToday()` | `is_today(now)` |
| `isTomorrow()` | `is_tomorrow(now)` |
| `isYesterday()` | `is_yesterday(now)` |
| `isPast()` | `is_past(now)` |
| `isFuture()` | `is_future(now)` |
| `isNowOrPast()` | `is_now_or_past(now)` |
| `isNowOrFuture()` | `is_now_or_future(now)` |
| `isCurrentMicrosecond()` | `is_current_microsecond(now)` |
| `isCurrentMillisecond()` | `is_current_millisecond(now)` |
| `isCurrentSecond()` | `is_current_second(now)` |
| `isCurrentMinute()` | `is_current_minute(now)` |
| `isCurrentHour()` | `is_current_hour(now)` |
| `isCurrentDay()` | `is_current_day(now)` |
| `isCurrentWeek()` | `is_current_week(now)` |
| `isCurrentMonth()` | `is_current_month(now)` |
| `isCurrentQuarter()` | `is_current_quarter(now)` |
| `isCurrentYear()` | `is_current_year(now)` |
| `isCurrentDecade()` | `is_current_decade(now)` |
| `isCurrentCentury()` | `is_current_century(now)` |
| `isCurrentMillennium()` | `is_current_millennium(now)` |
| `isCurrentUnit($unit)` | `is_current_unit(now, unit)` |
| `isNextMicrosecond()` | `is_next_microsecond(now)` |
| `isNextMillisecond()` | `is_next_millisecond(now)` |
| `isNextSecond()` | `is_next_second(now)` |
| `isNextMinute()` | `is_next_minute(now)` |
| `isNextHour()` | `is_next_hour(now)` |
| `isNextDay()` | `is_next_day(now)` |
| `isNextWeek()` | `is_next_week(now)` |
| `isNextMonth()` | `is_next_month(now)` |
| `isNextQuarter()` | `is_next_quarter(now)` |
| `isNextYear()` | `is_next_year(now)` |
| `isNextDecade()` | `is_next_decade(now)` |
| `isNextCentury()` | `is_next_century(now)` |
| `isNextMillennium()` | `is_next_millennium(now)` |
| `isNext<Unit>()` | `is_next_unit(now, unit)` |
| `isLastMicrosecond()` | `is_last_microsecond(now)` |
| `isLastMillisecond()` | `is_last_millisecond(now)` |
| `isLastSecond()` | `is_last_second(now)` |
| `isLastMinute()` | `is_last_minute(now)` |
| `isLastHour()` | `is_last_hour(now)` |
| `isLastDay()` | `is_last_day(now)` |
| `isLastWeek()` | `is_last_week(now)` |
| `isLastMonth()` | `is_last_month(now)` |
| `isLastQuarter()` | `is_last_quarter(now)` |
| `isLastYear()` | `is_last_year(now)` |
| `isLastDecade()` | `is_last_decade(now)` |
| `isLastCentury()` | `is_last_century(now)` |
| `isLastMillennium()` | `is_last_millennium(now)` |
| `isLast<Unit>()` | `is_last_unit(now, unit)` |
| `$date->year` | `year()` |
| `$date->month` | `month()` |
| `$date->day` | `day()` |
| `$date->hour` | `hour()` |
| `$date->minute` | `minute()` |
| `$date->second` | `second()` |
| `$date->micro` | `micro()` |
| `$date->milli` | `milli()` |
| `$date->dayOfWeek` | `day_of_week()` |
| `$date->dayOfWeekIso` | `day_of_week_iso()` |
| `$date->dayOfYear` | `day_of_year()` |
| `$date->weekOfYear` | `week_of_year()` |
| `$date->isoWeek` | `iso_week()` |
| `$date->isoWeekYear` | `iso_week_year()` |
| `$date->weekOfMonth` | `week_of_month()` |
| `$date->weekNumberInMonth` | `week_number_in_month()` |
| `$date->quarter` | `quarter()` |
| `$date->daysInMonth` | `days_in_month()` |
| `$date->daysInYear` | `days_in_year()` |
| `$date->daysInQuarter` | `days_in_quarter()` |
| `$date->timestamp` | `timestamp()` |
| `$date->age` | `age(now)` |
| `$date->offset` | `offset()` |
| `$date->offsetHours` | `offset_hours()` |
| `$date->dst` | `dst()` |
| `$date->local` | `local(&default_zone)` |
| `$date->utc` | `utc()` |
| `$date->timezoneName` | `timezone_name()` |
| `$date->decade` | `decade()` |
| `$date->century` | `century()` |
| `$date->millennium` | `millennium()` |
| `getTimestampMs()` | `timestamp_ms()` |
| `getPreciseTimestamp() / 1_000_000` | `timestamp_float()` |
| `format('T')` | `tz_abbreviation()` |
| `next($weekday)` | `next(weekday)` |
| `previous($weekday)` | `previous(weekday)` |
| `firstOfMonth($weekday)` | `first_of_month(Option<Weekday>)` |
| `lastOfMonth($weekday)` | `last_of_month(Option<Weekday>)` |
| `nthOfMonth($nth, $weekday)` | `nth_of_month(nth, weekday)` |
| `firstOfQuarter($weekday)` | `first_of_quarter(Option<Weekday>)` |
| `lastOfQuarter($weekday)` | `last_of_quarter(Option<Weekday>)` |
| `nthOfQuarter($nth, $weekday)` | `nth_of_quarter(nth, weekday)` |
| `firstOfYear($weekday)` | `first_of_year(Option<Weekday>)` |
| `lastOfYear($weekday)` | `last_of_year(Option<Weekday>)` |
| `nthOfYear($nth, $weekday)` | `nth_of_year(nth, weekday)` |
| `setDate($y, $m, $d)` | `set_date(year, month, day)` |
| `setTime($h, $m, $s, $micro)` | `set_time(hour, minute, second, microseconds)` |
| `setISODate($y, $w, $d)` | `set_iso_date(year, week, day)` |
| `setTimezone($timezone)` | `set_timezone(zone)` |
| `copy()` | `copy()` |

## Limits

- The calendar follows Carbon's default English week (Monday to Sunday), weekend (Saturday and Sunday), and month overflow. Rust callers can choose the boundary weekday or no-overflow arithmetic explicitly. PHP's global settings, anchor-day overflow mode and locale-specific weekend settings are outside this API.
- Calendar functions use Jiff's civil date and timestamp ranges. A date calculation that cannot be represented returns an error. PHP supports years beyond Jiff's civil range of `-9999..=9999`.
- Jiff uses IANA time-zone data that can differ from PHP's historical data, abbreviations and alias spelling. A fixed UTC offset and named UTC have the same Jiff representation. `local()` requires the caller's default time zone explicitly.
- Typed inputs replace PHP's date strings, numeric-string coercions, interval strings and modifier strings. Use `PhpNumber` for amounts, `Span` for intervals and Jiff `Weekday` for weekday modifiers. `next()` and `previous()` take an explicit weekday. The functions that compare with now require an explicit reference date.
- `is_same_unit()` compares each operand's own wall-clock fields, so repeated local hours can match even when their instants differ. `eq()` compares instants. `is_long_year()` checks the Gregorian year, while `is_long_iso_year()` checks the ISO week year.
- Carbon's `decade` property numbers decades by rounding year/10 up. The decade boundary methods use calendar decades starting in years that end in zero.
- PHP can return an integer or float for `offsetHours`. Rust returns `f64`. The filtered difference functions return integers, and `diff_in_unit` casts them to float, like PHP. `timestamp_float` expresses Unix seconds via Carbon's precise microsecond timestamp.
- `average()` reproduces Carbon’s pre-epoch sign behavior when it rebuilds a negative Unix second with a positive fractional component.
- `nth_of_*` returns `None` for Carbon's false. Carbon accepts a negative `nthOfQuarter()` result in an earlier quarter of the same year.
- The local oracle uses PHP 8.4 and 8.5 with ICU 76. The production PHP 8.4 / ICU 72 fixture is generated in CI.
