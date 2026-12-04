#!/usr/bin/env python3
"""Regenerate date grammar cases with deterministic PHP 8.4/8.5 oracle inputs."""

import json
import random
from datetime import datetime
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SEED = 4514
randomizer = random.Random(SEED)
CASES = []
DEFAULT = "2024-01-31T13:47:56.123456Z"
ZONES = ["UTC", "America/New_York", "Europe/Amsterdam", "Asia/Tokyo", "Asia/Kathmandu"]
BASES = [
    DEFAULT, "2024-02-29T05:10:01.999999Z", "2024-03-10T06:55:31.010002Z",
    "2024-03-31T01:03:00Z", "2024-10-27T00:00:00Z", "2024-11-03T06:00:00Z",
    "2023-12-31T23:59:59.999000Z", "1970-01-01T00:00:01.001Z",
    "1969-12-31T23:59:59.123456Z", "2024-05-04T07:32:45Z",
    "2024-05-05T07:32:45Z",
]
FUNCTIONS = ["strtotime", "date_create", "carbon_modify", "carbon_parse"]


def case(id_, text, zone="UTC", base=DEFAULT, functions=FUNCTIONS):
    for fn in functions:
        CASES.append(dict(id=f"{fn}-{id_}", fn=fn, args=[text, zone], now=base))


TRAPS = {
    "empty": "", "whitespace": " \t", "clock": "now", "noon": "noon",
    "tomorrow-then-time": "tomorrow 11:00", "time-then-tomorrow": "11:00 tomorrow",
    "last-day-clock": "last day of next month", "first-day-clock": "first day of next month",
    "first-friday": "first Friday of February 2024", "second-friday": "second Friday of Feb",
    "last-friday": "last Friday of next month", "first-saturday-current": "first Saturday of",
    "month-rollover": "+1 month", "month-rollover-then-leap": "2024-02-31 +1 month",
    "overflow": "2024-02-30", "underflow": "0000-00-00", "day-zero": "2008-08-00",
    "hour-24": "2024-02-29 24:00", "hour-24-and-leap-second": "2024-02-29 24:59:60",
    "week-53": "2020-W53-7", "week-53-overflow": "2024W53", "week-0": "2024W00",
    "week-dow-0": "2024-W05-0", "week-dow-7": "2024-W05-7", "ord-366": "2023.366",
    "week-lowercase": "2024-w01", "69": "12/31/69", "70": "70-01-01", "four-digit-0099": "0099-01-01",
    "dots-time": "05.06.01", "dots-date": "05.06.70", "dots-four-year": "13.02.2024",
    "gnu-month": "2008-6", "roman": "14 III 1879", "text-compact": "22DEC78",
    "month-only": "Feb", "year-only": "1999", "year-or-clock": "2024", "clock-then-year": "12:30 1998",
    "single-width": "2008-7-1T9:3:37", "compact-xml": "20080701t223807",
    "twelve-hour": "7:19:19P.M.", "meridiem-sql": "4:08:39:12313am",
    "long-fraction": "2024-02-29 04:32:09.123456789",
    "common-log": "10/Oct/2000:13:55:36 -0700", "exif": "2008:08:07 18:11:31",
    "rfc850": "Thursday, 02-Jun-22 16:58:35 UTC",
    "rfc2822": "Thu, 02 Jun 2022 16:58:35 +0530",
    "rfc2822-wrong-weekday": "Mon, 02 Jun 2022 16:58:35 GMT",
    "back": "back of 7pm", "front": "front of 0", "gmt-offset": "11:00 GMT+2",
    "fixed-abbreviation": "2024-02-29 11:00 IST", "zone-only": "UTC", "zone-time": "1:30 UTC",
    "named-zone-time": "1:30 Asia/Tokyo", "numeric-zone-time": "1:30 +05:45",
    "weekday-alone": "Wednesday", "next-weekday-same": "next Wednesday",
    "numeric-weekday-same": "1 Wednesday", "negative-weekday": "-1 friday",
    "weekday-then-time": "Friday 13:15", "time-then-weekday": "13:15 Friday",
    "week-target": "Wednesday this week", "next-week-target": "Sunday next week",
    "negative-subseconds": "-250 ms", "positive-subseconds": "+875002 µs",
    "ordinal-relative": "fifth day", "fortnight": "next fortnight",
    "ago": "2 months 5 days ago", "ago-scope": "2 months ago 5 days",
    "epoch": "@0", "epoch-negative-fraction": "@-1.25", "epoch-negative-zero": "@-0.123456",
    "epoch-fraction-width": "@1.1234567", "epoch-modifier": "@1 +1 day",
    "bad-date": "2024-02-32", "bad-month": "2024-13-01", "bad-hour": "25:00",
    "bad-minute": "10:60", "bad-meridiem": "13:00 am", "unknown-zone": "2024-01-01 Mars/Olympus",
    "garbage-tail": "2024-01-01??", "garbage-relative-tail": "tomorrow nonsense",
    "garbage-after-timezone": "2024-01-01T00:00:00+02:00oops",
    "double-date": "2024-01-01 2024-01-02", "double-time": "13:00 14:30",
    "weekday-ago": "2 Friday ago", "business-days-ago": "2 weekdays ago",
    "weekdays-after-days": "2 days +1 weekday", "weekdays-after-month": "1 weekday +1 month",
    "clock-24-month": "2024-01-31 24:00 +1 month", "noon-conflicts": "noon 13:15",
    "iso-week-year-adjustment": "2023W50 +1 year", "ordinal-month-adjustment": "2023.060 +1 month",
    "packed-clock-micros": "T2024", "expanded-signed-year": "-0002-07-26",
    "mixed-case-gmt": "Gmt+2", "short-zone-tail": "2024-01-01 UTC foobar",
    "long-zone-tail": "2024-01-01 UTC nonsense", "too-many-zones": "2024-01-01 GMT UTC EDT",
    "nul-trailing": "now\0", "nul-garbage": "now\0junk", "epoch-round-carry": "@1.9999999",
    "epoch-after-calendar": "2024-01-01 @1", "carbon-numeric-chunks": "2.05e2",
    "same-day-weekday": "1 Wednesday 2024-01-31", "ordinal-next-weekday": "first Wednesday 2024-01-31",
    "month-boundary-precedence": "first Wednesday of January 2024 +1 day",
    "minute-only-am-pm": "7 pm", "date-then-basic-clock": "20240401T152704+0020",
    "short-offset": "2024-01-01T04:05:06+2", "offset-with-seconds": "2024-01-01 03:04:05 +03:02:01",
    "abbreviation-parenthesized": "2024-01-01 03:04:05 (EST)", "zero-offset": "2024-01-01 03:04:05 -0000",
    "month-abbreviation-offset": "May 12 PDT", "week-sunday-boundary": "Sunday this week",
    "near-epoch-negative": "-2 µseconds", "garbage-long": "next Friday somethingunparseable",
    "abbreviation-relative-adjacent": "12:00 UTC-1 day",
    "named-zone-relative-adjacent": "12:00 Europe/Amsterdam-1 day",
    "abbreviation-unpaired-parenthesis": "2024-01-01 (GMT",
    "lowercase-gmt-negative": "gmt-0500",
    "named-zone-lowercase-region": "2024-01-01 europe/amsterdam",

}
for id_, text in TRAPS.items():
    case(id_, text, "America/New_York" if "zone" in id_ else "UTC")

for id_, text, zone, base in [
    ("ny-gap", "2024-03-10 02:30", "America/New_York", DEFAULT),
    ("ny-gap-relative", "+1 hour", "America/New_York", BASES[2]),
    ("ny-fold", "2024-11-03 01:30", "America/New_York", DEFAULT),
    ("ny-fold-explicit-zone", "2024-11-03 01:30 America/New_York", "UTC", BASES[5]),
    ("ny-fold-later-clock", "now", "America/New_York", "2024-11-03T06:30:45.123456Z"),
    ("ny-fold-later-time", "01:30", "America/New_York", "2024-11-03T06:50:45.123456Z"),
    ("ams-gap", "2024-03-31 02:30", "Europe/Amsterdam", DEFAULT),
    ("ams-fold", "2024-10-27 02:30", "Europe/Amsterdam", DEFAULT),
    ("ams-fold-explicit-zone", "2024-10-27 02:30 Europe/Amsterdam", "UTC", DEFAULT),
    ("lord-howe-fold", "2024-04-07 01:45 Australia/Lord_Howe", "UTC", DEFAULT),
    ("lord-howe-gap", "2024-10-06 02:15 Australia/Lord_Howe", "UTC", DEFAULT),
    ("weekend-count", "5 weekdays", "UTC", BASES[-2]),
    ("weekend-combined", "2 days +1 weekday", "UTC", BASES[-2]),
    ("weekend-zero", "0 weekdays", "UTC", BASES[-1]),
    ("weekend-next", "next weekday", "UTC", BASES[-2]),
    ("weekend-last", "last weekday", "UTC", BASES[-1]),
]:
    case(id_, text, zone, base)

MONTHS = "Jan Feb Mar Apr May Jun Jul Aug Sep Oct Nov Dec".split()
WEEKDAYS = "Monday Tuesday Wednesday Thursday Friday Saturday Sunday".split()
FORMATS = [
    "%Y-%m-%d", "%m/%d/%y", "%d-%m-%Y", "%Y/%m/%d", "%Y%m%d",
    "%d %b %Y", "%d-%b-%y", "%b-%d-%Y", "%b %d, %Y", "%Y-%b-%d",
    "%Y:%m:%d", "%GW%V", "%G-W%V-%u", "%Y.%j", "%Y-%m", "%b %Y", "%m/%d", "%b %d",
]
TIMES = [
    "", " %H:%M", " %H:%M:%S", "T%H:%M:%S", "T%H%M%S", " %H.%M.%S",
    " %I:%M %p", " %I:%M:%S%p", " %H:%M:%S.1234567",
]
EMBEDDED = ["", " Z", " GMT", " GMT+2", " +0430", " -03:30", " CET", " PDT", " Asia/Tokyo", " Europe/Amsterdam"]
UNITS = ["day", "week", "month", "year", "hour", "minute", "second", "fortnight", "millisecond", "microsecond"]


def relative(index):
    n = randomizer.randint(1, 24)
    prefix = randomizer.choice(["next", "this", "last", "previous"])
    unit = randomizer.choice(UNITS)
    weekday = randomizer.choice(WEEKDAYS)
    month = randomizer.choice(MONTHS)
    return [
        f"+{n} {unit}s",
        f"-{n} {unit}s",
        f"{n} days {n % 8} hours ago",
        f"{prefix} {unit}",
        f"{prefix} {weekday}",
        f"{weekday} {prefix} week",
        f"{randomizer.choice(['first', 'second', 'third', 'last'])} {weekday} of {month}",
        f"{randomizer.choice(['first', 'last'])} day of {prefix} month",
        f"{randomizer.choice(['today', 'tomorrow', 'yesterday'])} {n % 24}:30",
        f"+{n} weeks {n % 5} days",
        f"{randomizer.choice(['front', 'back'])} of {n % 24}",
        f"{n} weekdays",
    ][index % 12]


for i in range(520):
    date = datetime(randomizer.randint(1971, 2050), randomizer.randint(1, 12), randomizer.randint(1, 28),
                    randomizer.randrange(24), randomizer.randrange(60), randomizer.randrange(60))
    absolute = date.strftime(randomizer.choice(FORMATS) + randomizer.choice(TIMES))
    embedded = randomizer.choice(EMBEDDED)
    base = randomizer.choice(BASES)
    zone = randomizer.choice(ZONES)
    adjustment = randomizer.choice(["", f" +{i % 7} days", " -1 month", " +1 year", " next Friday", " bad-tail??"])
    case(f"absolute-{i:03}", absolute + embedded + adjustment, zone, base,
         ["strtotime", "date_create", "carbon_parse"] if i % 3 == 0 else ["strtotime", "date_create"])
    expression = relative(i)
    time = randomizer.choice(["", "", " 13:30", " noon", " 17:00:45.75"])
    case(f"relative-{i:03}", expression + time + randomizer.choice(EMBEDDED), zone, base,
         ["strtotime", "carbon_modify", "carbon_parse", "date_create"] if i % 3 == 0 else
         ["strtotime", "carbon_modify"])

with (ROOT / "cases" / "php_strtotime.json").open("w") as out:
    out.write('{"cases": [\n')
    out.write(",\n".join("  " + json.dumps(item, ensure_ascii=False) for item in CASES))
    out.write("\n]}\n")
