#!/usr/bin/env python3
"""Generate reproducible inputs for Carbon 3.15.1 calendar conformance."""

import json
from datetime import datetime, timedelta, timezone
from pathlib import Path
from random import Random
from zoneinfo import ZoneInfo


def tagged(text: str, zone: str = "UTC") -> dict:
    suffix = f"[{zone}]" if zone else ""
    if text.startswith("-"):
        text = "-00" + text[1:]  # RFC 9557 has six digits for a signed year.
    if "T" not in text:
        text += "T00:00:00"
    if not text.endswith("Z") and "+" not in text[10:] and "-" not in text[10:]:
        text += "+00:00"
    return {"t": "date", "v": text + suffix}


def instant(date: datetime, zone: str) -> dict:
    return tagged(date.astimezone(ZoneInfo(zone)).isoformat(), zone)


def case(fn, *args, now=None):
    counts[fn] = counts.get(fn, 0) + 1
    row = {"id": f"{fn}-{counts[fn]:03}", "fn": fn, "args": args}
    if now is not None:
        row["now"] = now
    cases.append(row)


cases = []
counts = {}
rng = Random(2941)

base = tagged("2024-01-31T12:45:59.123456")
leap = tagged("2024-02-29T05:10:00.234567")
march = tagged("2024-03-31T21:59:59.999999")
pre_epoch = tagged("1969-12-31T23:59:59.876500")
monday = tagged("2024-04-01T22:30:45.123456")
friday = tagged("2024-04-05T22:30:45.123456")
saturday = tagged("2024-04-06T22:30:45.123456")
sunday = tagged("2024-04-07T01:30:45.123456")
fixed = tagged("2024-03-31T09:00:00.000500+05:30", "")
iso_edge = [
    tagged("2015-12-31T23:59:59.999999"), tagged("2016-01-01T00:00:00.000001"),
    tagged("2020-12-31T23:59:59.999998"), tagged("2021-01-01T00:00:00.000000"),
    tagged("2021-01-04T00:00:00.001001"),
]
era_edges = [tagged(f"{year:04}-12-31T23:59:59.999999") for year in [1000, 1001, 1999, 2000, 2001, 2099, 2100, 2101]]
transitions = {
    "America/New_York": [
        "2024-03-10T01:30:45.123456-05:00", "2024-03-10T03:30:45.123456-04:00",
        "2024-11-03T01:30:45.123456-04:00", "2024-11-03T01:30:45.123456-05:00",
        "2024-03-09T02:30:45.123456-05:00", "2024-11-04T01:30:45.123456-05:00",
    ],
    "Europe/Amsterdam": [
        "2024-03-31T01:45:30.654321+01:00", "2024-03-31T03:45:30.654321+02:00",
        "2024-10-27T02:15:30.654321+02:00", "2024-10-27T02:15:30.654321+01:00",
        "2024-03-30T02:15:30.654321+01:00", "2024-10-28T02:15:30.654321+01:00",
    ],
    "Australia/Lord_Howe": [
        "2024-10-06T01:50:12.987654+10:30", "2024-10-06T02:50:12.987654+11:00",
        "2024-04-07T01:45:12.987654+11:00", "2024-04-07T01:45:12.987654+10:30",
        "2024-10-05T02:15:12.987654+10:30", "2024-04-08T01:45:12.987654+10:30",
    ],
}
dst = [[tagged(text, zone) for text in texts] for zone, texts in transitions.items()]
samples = [base, leap, march, pre_epoch, monday, friday, saturday, sunday, fixed, *iso_edge, *era_edges]
units = dict(zip(
    ["microsecond", "millisecond", "second", "minute", "hour", "day", "weekday", "week",
     "month", "quarter", "year", "decade", "century", "millennium"],
    ["microseconds", "milliseconds", "seconds", "minutes", "hours", "days", "weekdays", "weeks",
     "months", "quarters", "years", "decades", "centuries", "millennia"],
))

for direction in ["add", "sub"]:
    for unit, plural in units.items():
        for date, amount in [(base, 1), (leap, -2), (march, 0), (pre_epoch, 0.1234567), (friday, 1.9999998)]:
            case(f"{direction}_{plural}", date, amount)
        case(f"{direction}_unit", base, unit, -1.25, False)
        case(f"{direction}_unit", leap, unit, 1, True)
        if unit in ["month", "quarter", "year", "decade", "century", "millennium"]:
            for mode in ["no", "with"]:
                for date in [base, leap, march, tagged("2000-02-29T01:01:01.100100")]:
                    case(f"{direction}_{plural}_{mode}_overflow", date, 1)
    for date in [monday, friday, saturday, sunday]:
        for amount in [0, 1, 5, 6, 10, -1, -5, -6, -10, 0.5, 1.25, -0.5]:
            case(f"{direction}_weekdays", date, amount)
    for group in dst:
        for date in group:
            case(f"{direction}_hours", date, 1)
            case(f"{direction}_days", date, 1)
            case(f"{direction}_days", date, 1.5)
            case(f"{direction}_weeks", date, 1)
            case(f"{direction}_weekdays", date, 1)
            case(f"{direction}_span", date, "P1DT2H30M0.123456S")
        case(f"{direction}_span", group[0], "PT24H")
    for date in [base, leap, pre_epoch]:
        for span in ["P1Y1M2W3DT4H5M6.123456S", "P1M", "-P1M", "PT0.000001999S", "PT0S"]:
            case(f"{direction}_span", date, span)

comparison_units = [unit for unit in units if unit != "weekday"]
diff_units = {unit: plural for unit, plural in units.items() if unit not in ["decade", "century", "millennium"]}
diff_units["weekendDay"] = "weekend_days"
pairs = [
    (base, base), (base, leap), (base, tagged("2024-03-02T12:45:59.123456")),
    (leap, tagged("2025-02-28T05:10:00.234567")),
    (leap, tagged("2025-03-01T05:10:00.234567")),
    (march, base), (pre_epoch, tagged("1970-01-01T00:00:00.000001")),
    (iso_edge[0], iso_edge[1]), (iso_edge[2], iso_edge[4]),
    (friday, monday), (friday, saturday), (saturday, monday), (sunday, friday),
    (dst[0][0], dst[1][0]), (dst[0][2], dst[1][3]), (base, fixed),
    (tagged("2024-01-01T01:00:00+09:00", ""), tagged("2025-01-01T01:00:00-03:00", "")),
]
for group in dst:
    pairs += [(group[i], group[j]) for i, j in [(0, 1), (2, 3), (3, 2), (4, 1), (2, 5), (0, 5), (5, 0)]]
for unit, plural in diff_units.items():
    for index, (a, b) in enumerate(pairs):
        case(f"diff_in_{plural}", a, b, index % 4 == 2, index % 5 == 3)
    case("diff_in_unit", march, base, unit, True, True)
    case("diff_in_unit", march, base, unit, False, False)
    case(f"diff_in_{plural}", march, base)
for unit in ["decade", "century", "millennium"]:
    case("diff_in_unit", march, base, unit, False, False)

for unit in comparison_units[1:]:
    for direction in ["start", "end"]:
        for date in [leap, march, fixed, *iso_edge, *(group[i] for group in dst for i in [0, 2, 3])]:
            case(f"{direction}_of_{unit}", date)
        case(f"{direction}_of_unit", leap, unit)
        if unit in ["decade", "century", "millennium"]:
            for date in era_edges:
                case(f"{direction}_of_{unit}", date)
for date in [monday, sunday, dst[0][0], dst[1][3], dst[2][3]]:
    for weekday in [0, 1, 3, 6]:
        case("start_of_week_on", date, weekday)
        case("end_of_week_on", date, weekday)
for unit in ["microsecond", "weekday", "weekendDay"]:
    case("start_of_unit", base, unit)
    case("end_of_unit", base, unit)

same_instant = tagged("2024-11-03T05:30:45.123456")
same_wall = tagged("2024-11-03T01:30:45.123456")
comparison_pairs = [
    (base, leap), (base, base), (iso_edge[2], iso_edge[3]), (iso_edge[3], iso_edge[4]),
    (dst[0][2], same_instant), (dst[0][2], same_wall), (dst[0][2], dst[0][3]),
    (leap, tagged("2020-02-29T12:00:00")), (same_instant, dst[0][2]),
]
for a, b in comparison_pairs:
    for fn in ["eq", "ne", "gt", "gte", "lt", "lte", "min", "max", "average", "is_birthday"]:
        case(fn, a, b)
    for unit in comparison_units:
        case(f"is_same_{unit}", a, b)
        case("is_same_unit", a, b, unit)

for date, a, b in [(base, leap, base), (base, base, base), (base, leap, march),
                    (leap, march, base), (leap, base, march), (same_instant, dst[0][2], dst[0][3]),
                    (leap, tagged("2024-02-28T05:10:00.234567"), tagged("2024-03-01T05:10:00.234567"))]:
    for fn in ["between_included", "between_excluded", "closest", "farthest"]:
        case(fn, date, a, b)
    for inclusive in [True, False]:
        case("between", date, a, b, inclusive)
for unit in ["weekday", "weekendDay"]:
    case("is_same_unit", friday, saturday, unit)

for fn in ["is_same_month_with_year", "is_same_quarter_with_year"]:
    for year in [True, False]:
        case(fn, leap, tagged("2020-02-29T01:00:00"), year)

predicate_names = ["weekday", "weekend", "monday", "tuesday", "wednesday", "thursday",
                   "friday", "saturday", "sunday", "leap_year", "long_year", "long_iso_year",
                   "last_of_month", "start_of_day", "end_of_day"]
for date in [base, leap, monday, friday, saturday, sunday, *iso_edge, *era_edges[-4:]]:
    for predicate in predicate_names:
        case(f"is_{predicate}", date)

for clock in ["00:00:00", "00:00:00.000001", "00:00:00.999999", "00:00:01", "00:14:59.999999",
              "00:15:00", "23:44:59.999999", "23:45:00", "23:59:59", "23:59:59.999998", "23:59:59.999999"]:
    date = tagged("2024-02-29T" + clock)
    for fn in ["is_start_of_day", "is_end_of_day"]:
        for precision in [True, False]:
            case(f"{fn}_with_precision", date, precision)
        for interval in ["PT15M", "PT0.000001S", "P2D"]:
            case(f"{fn}_with_interval", date, interval)

now = "2024-03-31T23:15:30.654321Z"
for date in [leap, march, fixed, *dst[1], tagged("2024-03-31T23:15:30.654321"),
             tagged("2024-04-01T00:00:00"), tagged("2024-03-30T23:59:59.999999")]:
    for fn in ["today", "yesterday", "tomorrow", "past", "future", "now_or_past", "now_or_future"]:
        case(f"is_{fn}", date, now=now)
for unit, (prev, current, next_) in zip(comparison_units, [
    ("2024-01-01T00:00:00.000001", "2024-01-01T00:00:00.000002", "2024-01-01T00:00:00.000003"),
    ("2024-01-01T00:00:00.001", "2024-01-01T00:00:00.002", "2024-01-01T00:00:00.003"),
    ("2024-01-01T00:00:01", "2024-01-01T00:00:02", "2024-01-01T00:00:03"),
    ("2024-01-01T00:01:00", "2024-01-01T00:02:00", "2024-01-01T00:03:00"),
    ("2024-01-01T01:00:00", "2024-01-01T02:00:00", "2024-01-01T03:00:00"),
    ("2024-01-01", "2024-01-02", "2024-01-03"),
    ("2024-01-01", "2024-01-08", "2024-01-15"),
    ("2024-01-31", "2024-02-29", "2024-03-31"),
    ("2023-12-31", "2024-02-29", "2024-05-31"),
    ("2023-12-31", "2024-02-29", "2025-12-31"),
    ("2014-12-31", "2024-02-29", "2034-01-01"),
    ("1924-12-31", "2024-02-29", "2124-01-01"),
    ("1024-12-31", "2024-02-29", "3024-01-01"),
]):
    for relative, date in [("last", prev), ("current", current), ("next", next_)]:
        case(f"is_{relative}_{unit}", tagged(date), now=current + "Z" if "T" in current else current + "T00:00:00Z")
        case(f"is_{relative}_unit", tagged(date), unit, now=current + "Z" if "T" in current else current + "T00:00:00Z")

properties = ["year", "month", "day", "hour", "minute", "second", "micro", "milli", "day_of_week",
              "day_of_week_iso", "day_of_year", "week_of_year", "iso_week", "iso_week_year", "week_of_month",
              "week_number_in_month", "quarter", "days_in_month", "days_in_year", "days_in_quarter", "timestamp",
              "timestamp_ms", "timestamp_float", "age", "offset", "offset_hours", "dst", "local", "utc", "timezone_name",
              "tz_abbreviation", "decade", "century", "millennium"]
for date in [*samples, *(group[i] for group in dst for i in [0, 1, 2, 3])]:
    for fn in properties:
        if fn == "age":
            case(fn, date, now=now)
        elif fn == "local":
            case(fn, date, "UTC")
        else:
            case(fn, date)
    case("copy", date)
    for zone in ["America/New_York", "Europe/Amsterdam", "Australia/Lord_Howe", "UTC", "+05:45"]:
        case("set_timezone", date, zone)
for date in [leap, march, *[group[3] for group in dst]]:
    for weekday in [0, 1, 3, 6]:
        case("next", date, weekday)
        case("previous", date, weekday)
    for unit in ["month", "quarter", "year"]:
        for weekday in [None, 0, 1, 4, 6]:
            case(f"first_of_{unit}", date, weekday)
            case(f"last_of_{unit}", date, weekday)
        for nth in [-1, 0, 1, 2, 4, 5, 6, 13, 14, 53, 54]:
            case(f"nth_of_{unit}", date, nth, 1)

for date in [base, leap, pre_epoch, dst[0][3], dst[1][3], dst[2][3]]:
    for args in [(2024, 2, 30), (2024, 13, 0), (2024, 0, -4), (2024, 11, 3), (2024, 10, 27), (2024, 4, 7), (2024, 3, 10)]:
        case("set_date", date, *args)
    for args in [(0, 0, 0, 0), (1, 45, 59, 999999), (2, 30, 0, 0), (23, 60, 0, -1), (-1, 59, 61, 1000001)]:
        case("set_time", date, *args)
    for args in [(2020, 53, 5), (2020, 54, 7), (2021, 0, 1), (2024, 10, 7), (2024, 44, 7), (2024, 43, 7), (2024, 14, 7)]:
        case("set_iso_date", date, *args)

zones = ["UTC", *transitions, "Asia/Kathmandu"]
epoch = datetime(1970, 1, 1, tzinfo=timezone.utc)
for _ in range(120):
    a = epoch + timedelta(days=rng.randrange(-15000, 30000), seconds=rng.randrange(86400), microseconds=rng.randrange(1000000))
    b = a + timedelta(days=rng.randrange(-390, 390), seconds=rng.randrange(86400), microseconds=rng.randrange(1000000))
    zone = rng.choice(zones)
    first, second = instant(a, zone), instant(b, rng.choice(zones) if rng.random() < 0.3 else zone)
    unit = rng.choice(list(diff_units))
    case(f"diff_in_{diff_units[unit]}", first, second, rng.choice([True, False]), False)
    unit = rng.choice(list(units))
    amount = rng.choice([-1.5, -12, -0.1234567, 0.1, 1.25, 5.2, 0.000001, 12])
    if unit == "millennium":
        amount = max(-8, min(7, amount))  # Keep the resulting year within Jiff’s range.
    case("add_unit", first, unit, amount, rng.choice([True, False]))

for amount in [922337203685477, 9007199254740991, 9007199254740993, 12345678901234567, 12345678901234568, -12345678901234567, 12345678901234567.0]:
    for direction in ["add", "sub"]:
        case(f"{direction}_microseconds", base, amount)

for first in [tagged("-0004-02-29T04:30:45.012345"), tagged("0000-01-30T00:00:00"), tagged("-0101-12-31T23:59:59")]:
    for second in [tagged("-0003-01-01T04:30:45.012346"), tagged("0002-01-01T00:00:00")]:
        for name in ["diff_in_days", "diff_in_months", "diff_in_years"]:
            case(name, first, second)
            case(name, second, first)
    for unit in ["decade", "century", "millennium"]:
        case(f"start_of_{unit}", first)
        case(f"end_of_{unit}", first)
        case(unit, first)

for first, second in [
    (tagged("1969-12-31T23:59:59.000001"), tagged("1969-12-31T23:59:59.000004")),
    (tagged("1969-12-31T23:59:58.999999"), tagged("1970-01-01T00:00:00.000001")),
    (tagged("1970-01-01T00:00:00.000001"), tagged("1970-01-01T00:00:00.000004")),
    (tagged("1969-12-31T23:59:59.999997"), tagged("1969-12-31T23:59:59.999998")),
]:
    case("average", first, second)
    case("average", second, first)

for zone, transition in [
    ("America/New_York", "2024-03-10T07:00:00+00:00"),
    ("America/New_York", "2024-11-03T06:00:00+00:00"),
    ("Europe/Amsterdam", "2024-03-31T01:00:00+00:00"),
    ("Europe/Amsterdam", "2024-10-27T01:00:00+00:00"),
    ("Australia/Lord_Howe", "2024-04-06T15:00:00+00:00"),
    ("Australia/Lord_Howe", "2024-10-05T15:30:00+00:00"),
    ("America/Havana", "2024-03-10T05:00:00+00:00"),
    ("America/Havana", "2024-11-03T05:00:00+00:00"),
    ("Pacific/Apia", "2011-12-30T10:00:00+00:00"),
]:
    center = datetime.fromisoformat(transition)
    for offset in [-86400, -1801, -899, -1, 0, 899, 1801, 86400]:
        first = instant(center + timedelta(seconds=offset, microseconds=678901), zone)
        case("start_of_day", first)
        case("end_of_day", first)
        for seconds in [-90001, -86400, -1, 3600, 86400, 93601]:
            second = instant(center + timedelta(seconds=offset + seconds, microseconds=123456), zone)
            case("diff_in_days", first, second)
        for target in [first, instant(center + timedelta(days=6, seconds=offset), zone)]:
            case("diff_in_weekdays", first, target)

path = Path(__file__).resolve().parents[1] / "cases" / "carbon_calendar.json"
path.write_text('{"cases": [\n' + ",\n".join("  " + json.dumps(row, separators=(",", ":")) for row in cases) + "\n]}\n")
print(f"{len(cases)} cases in {path}")
