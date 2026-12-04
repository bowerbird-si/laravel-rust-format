#!/usr/bin/env python3
"""Generate the inputs for the Carbon 3.15.1 PHP diffForHumans oracle."""

from datetime import datetime, timedelta, timezone
import json
from pathlib import Path
import random
from zoneinfo import ZoneInfo


NOW = datetime(2026, 12, 3, 14, 30, tzinfo=timezone.utc)
CASES = []


def date(value):
    if isinstance(value, datetime):
        name = getattr(value.tzinfo, "key", None)
        value = value.isoformat() + (f"[{name}]" if name else "")
    return {"t": "date", "v": value}


def add(case_id, value, other=None, *, now=None, options=None, positional=None, other_array=False):
    args = [date(value)]
    reference = date(other) if other is not None else None
    if options is not None:
        params = dict(options)
        if other_array and other is not None:
            params["other"] = reference
        tagged = {"t": "map", "v": list(params.items())}
        args += [tagged] if other_array else [reference, tagged]
    elif positional is not None:
        args += [reference, *positional]
    elif other is not None:
        args += [reference]
    case = {"id": case_id, "fn": "diff_for_humans", "args": args}
    if now is not None:
        case["now"] = now.isoformat() if isinstance(now, datetime) else now
    CASES.append(case)


def both(case_id, a, b, options=None):
    add(case_id + "-before", a, b, options=options)
    add(case_id + "-after", b, a, options=options)


for seconds in [0, 1, 2, 59, 60, 61, 89, 90, 119, 120, 179, 180, 3599, 3600, 3601, 5399, 5400,
                5401, 7199, 7200, 9000, 10800, 86340, 86399, 86400, 86401, 172799, 172800, 172801, 604799, 604800,
                604801, 1209599, 1209600, 1209601] + [n * 86400 for n in
                [13, 27, 28, 29, 30, 31, 32, 45, 59, 60, 61, 364, 365, 366, 367, 729, 730, 731, 800]]:
    for sign, direction in [(-1, "past"), (1, "future")]:
        value = NOW + timedelta(seconds=sign * seconds)
        add(f"{direction}-{seconds}s", value)
        add(f"{direction}-{seconds}s-explicit", value, NOW)
        add(f"{direction}-{seconds}s-short", value, options={"short": True})

for a, b in [
    ("2023-01-31", "2023-02-28"), ("2023-01-31", "2023-03-01"), ("2023-01-31", "2023-03-31"),
    ("2023-01-31T16:00:00Z", "2023-04-01T15:00:00Z"), ("2024-01-31", "2024-02-29"),
    ("2024-01-31", "2024-03-01"), ("2024-02-28", "2024-03-29"), ("2024-02-29", "2025-02-28"),
    ("2024-02-29", "2025-03-01"), ("2023-12-31", "2024-01-01"), ("2024-05-31", "2024-07-01"),
    ("1899-12-31", "1900-03-01"), ("1999-12-31", "2000-03-01"), ("0000-02-29", "0001-03-01"),
    ("1969-12-31T23:59:59.999999Z", "1970-01-01T00:00:00.000001Z"),
    ("2026-03-28T15:00:00-05:00[America/Bogota]", "2026-03-29T21:00:00+02:00[Europe/Amsterdam]"),
    ("2026-01-03T05:30:00+05:30[Asia/Kolkata]", "2026-01-02T19:00:00-05:00[America/New_York]"),
    ("2026-01-31T10:00:00+14:00[Pacific/Kiritimati]", "2026-03-01T10:00:00+02:00[Africa/Johannesburg]"),
    ("2026-01-31T10:00:00+14:00", "2026-03-01T10:00:00-12:00"),
]:
    both("calendar-" + str(len(CASES)), a, b, {"parts": 7, "minimumUnit": "µs"})

for zone, year, dates in [
    ("Europe/Amsterdam", 2026, [(3, 29), (10, 25)]),
    ("America/New_York", 2026, [(3, 8), (11, 1)]),
    ("Australia/Lord_Howe", 2026, [(4, 5), (10, 4)]),
    ("Pacific/Apia", 2011, [(12, 31)]),
]:
    for month, day in dates:
        day_start = datetime(year, month, day, tzinfo=ZoneInfo(zone))
        pivots = [(0, 0), (1, 0), (1, 45), (2, 0), (2, 30), (3, 0), (3, 30), (4, 0), (12, 0), (23, 59)]
        offsets = [(0, 0, 20), (0, 3, 15), (-1, 1, 30), (-1, 3, 30),
                   (1, 1, 0), (1, 3, 0), (-3, 2, 0)]
        if zone == "Pacific/Apia":
            pivots = [(0, 0), (1, 45), (12, 0), (23, 59)]
            offsets = [(-1, 1, 30), (0, 3, 15), (-3, 2, 0)]
        if zone == "Australia/Lord_Howe":
            pivots = [(1, 45), (2, 30), (3, 30), (23, 59)]
        for hour, minute in pivots:
            b = (day_start + timedelta(hours=hour, minutes=minute)).astimezone(timezone.utc).astimezone(ZoneInfo(zone))
            for d, h, m in offsets:
                a = day_start + timedelta(days=d, hours=h, minutes=m)
                a = a.astimezone(timezone.utc).astimezone(ZoneInfo(zone))
                both("transition-" + str(len(CASES)), a, b, {"parts": 7})
            if b.replace(fold=1).utcoffset() != b.utcoffset():
                both("fold-" + str(len(CASES)), b, b.replace(fold=1), {"parts": 7})
        add("clock-" + zone + "-" + str(month), day_start - timedelta(hours=1),
            now=day_start.astimezone(timezone.utc) + timedelta(hours=3), options={"parts": 7})

for microseconds in [0, 1, 17, 249, 251, 499, 500, 999, 1000, 1001, 1037, 1500, 99949, 499999, 500000,
                     999999, 1000001, 1499999, 1500000, 1500001, 1999999, 59999999]:
    for minimum in ["s", "ms", "µs"]:
        options = {"parts": 7, "minimumUnit": minimum, "short": microseconds % 2 == 0}
        both(f"micro-{microseconds}-{minimum}", NOW, NOW + timedelta(microseconds=microseconds), options)
    for rounding in [32, 64, 128]:
        add(f"micro-{microseconds}-rounding-{rounding}", NOW - timedelta(microseconds=microseconds),
            options={"options": rounding, "minimumUnit": "µs"})

mixed = datetime(2023, 10, 16, 11, 25, 55, 998877, tzinfo=timezone.utc)
for parts in [-1, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9]:
    for short in [False, True]:
        for join in [False, True, "", " / ", [", ", " + "]]:
            add(f"array-{len(CASES)}", mixed, NOW,
                options={"parts": parts, "short": short, "join": join, "minimumUnit": "µs"},
                other_array=len(CASES) % 2 == 0)
    add(f"positional-{parts}", mixed, NOW, positional=[0, True, parts, 0])

# Offer each flag a case where its output differs from the defaults, plus mixed
# masks to exercise precedence and the split between display and rounding.
flag_cases = {
    1: [0, 1],
    2: [0, 1],
    4: [86399, 86400, 172799, 172800],
    8: [86400, 172799, 172800, 174000],
    12: [86400, 172800],
    16: [86401, 86460, 90001, 604801, 691201],
    20: [86401, 90001],
    32: [89, 90, 3599, 5399, 5400, 561600, 604799, 1209599, 2381100, 2637679, 364 * 86400],
    33: [0, 89],
    38: [0, 86399],
    40: [172799, 172800],
    64: [89, 90, 3599, 5400, 9000, 90000, 859500, 3542400],
    96: [5399, 5400],
    128: [1, 61, 3599, 3601, 90000, 518401, 2381100, 2637679, 364 * 86400],
    160: [3601, 5399, 5400],
    192: [3601, 5400],
    255: [0, 86401, 174000],
}
for flags, offsets in flag_cases.items():
    for seconds in offsets:
        for sign in [-1, 1]:
            options = {"options": flags, "parts": 5 if flags & 16 and flags != 255 else 1, "join": True}
            add(f"flags-{seconds}-{flags}-{sign}", NOW + timedelta(seconds=sign * seconds), options=options)

mask_examples = [0, 1, 90, 86400, 86461, 172801, 691201, 364 * 86400]
for flags in range(256):
    seconds = mask_examples[(flags ^ (flags >> 3)) % len(mask_examples)]
    direction = 1 if flags % 3 == 0 else -1
    add(f"mask-{flags}", NOW + timedelta(seconds=direction * seconds),
        options={"options": flags, "parts": 1 + (flags % 5 == 0), "short": flags % 3 == 1})

for syntax in [0, 1, 2, 3]:
    for seconds in [0, 60, 3600, 86400, 172800, 28 * 86400, 365 * 86400]:
        for short in [False, True]:
            for reference in [None, NOW]:
                add(f"syntax-{len(CASES)}", NOW - timedelta(seconds=seconds), reference,
                    options={"syntax": syntax, "aUnit": True, "short": short, "options": 14})

for parts in [1, 2, 3]:
    for syntax in [0, 1, 2, 3]:
        add(f"callable-join-{parts}-{syntax}", mixed, NOW,
            options={"parts": parts, "syntax": syntax})
        CASES[-1]["fn"] = "diff_for_humans_join_callback"

for skip in [["year"], ["years", "m"], ["W", "d"], ["day", "hour", "min"], ["s", "ms"],
             ["month"], ["h"], ["Y", "M", "W", "D", "H", "MIN", "S", "MS"], ["microseconds"]]:
    for value in [mixed, NOW - timedelta(hours=3), NOW - timedelta(days=457, seconds=31449)]:
        add(f"skip-{len(CASES)}", value, NOW, options={"skip": skip, "parts": -1, "minimumUnit": "µs"})

both("round-long-skip", "0001-01-02T03:04:05Z", "9998-12-05T05:23:15Z",
     {"skip": ["year", "month"], "options": 128, "parts": 1})

rng = random.Random(2972)
zones = [timezone.utc, ZoneInfo("Europe/Amsterdam"), ZoneInfo("America/New_York"),
         ZoneInfo("Asia/Kolkata"), ZoneInfo("Australia/Lord_Howe"), ZoneInfo("Pacific/Auckland")]
for i in range(360):
    start = NOW + timedelta(days=rng.randrange(-40000, 40000), seconds=rng.randrange(86400),
                            microseconds=rng.randrange(1000000))
    scale = rng.choice([1, 7, 31, 366, 10000])
    end = start + timedelta(seconds=rng.randrange(-scale * 86400, scale * 86400),
                            microseconds=rng.randrange(1000000))
    opts = {"parts": rng.randrange(1, 8), "short": bool(rng.getrandbits(1)),
            "options": rng.choice([0, 2, 16, 32, 64, 128]), "join": rng.choice([True, False, " • "]),
            "minimumUnit": rng.choice(["s", "day", "ms", "µs"])}
    zone_a, zone_b = rng.choices(zones, k=2)
    add(f"random-{i:03d}", start.astimezone(zone_a), end.astimezone(zone_b), options=opts)

add("fold-fractional-second-borrow",
    "2026-10-25T02:00:00+01:00[Europe/Paris]", "2026-10-25T02:59:59.999999+02:00[Europe/Paris]")
add("fold-two-hour-rollback",
    "2019-10-27T01:00:00+00:00[Antarctica/Troll]", "2019-10-27T02:59:59+02:00[Antarctica/Troll]")
add("fold-negative-dst",
    "2026-10-25T01:00:00+00:00[Europe/Dublin]", "2026-10-25T01:00:00+01:00[Europe/Dublin]")
add("same-day-standard-offset-jump",
    "1945-04-02T04:00:00+02:00[Europe/Sofia]", "1945-04-02T02:59:59+01:00[Europe/Sofia]")
add("cross-day-standard-offset-jump",
    "2000-09-17T01:00:00+09:00[Asia/Dili]", "2000-09-16T23:59:59+08:00[Asia/Dili]")
add("cross-day-dst-gap-anchor",
    "2023-03-26T04:00:00+02:00[Europe/Paris]", "2023-03-25T02:59:59+01:00[Europe/Paris]", options={'parts': 2})
add("cross-day-standard-offset-rollback",
    "1942-05-14T23:00:00+06:30[Asia/Dhaka]", "1942-05-15T22:00:00+05:30[Asia/Dhaka]")
add("first-fold-short-day",
    "2020-11-01T01:00:00-04:00[America/New_York]", "2020-10-31T01:00:00.000001-04:00[America/New_York]")
add("first-fold-preserves-month",
    "2020-11-01T01:00:00-04:00[America/New_York]", "2020-10-01T01:00:00-04:00[America/New_York]")

add("fold-crosses-hour-before-offset-rollback",
    "2024-04-07T02:46:00+12:45[Pacific/Chatham]", "2024-04-07T03:44:59+13:45[Pacific/Chatham]")
add("round-negative-dst-interval",
    "2026-10-25T01:59:59.000001+01:00[Europe/Dublin]", "2026-10-25T01:01:28.500001+00:00[Europe/Dublin]",
    options={"syntax": 1, "options": 92, "minimumUnit": "minute", "skip": "week"})

path = Path(__file__).resolve().parents[1] / "cases" / "carbon_diff.json"
encoded_cases = ",\n".join("    " + json.dumps(case, ensure_ascii=False) for case in CASES)
path.write_text('{\n  "now": "' + NOW.isoformat() + '",\n  "cases": [\n' + encoded_cases + "\n  ]\n}\n")
