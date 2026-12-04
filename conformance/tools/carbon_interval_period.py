#!/usr/bin/env python3
"""Generate deterministic CarbonInterval and CarbonPeriod input cases."""
import datetime as dt
import json
import random
from pathlib import Path

CASES = Path(__file__).resolve().parents[1] / "cases"
INTERVAL = []
PERIOD = []
rng = random.Random(4513)


def add(group, case_id, function, *args):
    group.append({"id": case_id, "fn": function, "args": args})


def date(text):
    return {"t": "date", "v": text}


def config(**kwargs):
    return {"t": "map", "v": list(kwargs.items())}


for n, spec in enumerate([
    "P0D", "-PT0S", "P1Y2M3DT4H", "P2W2D", "-P3W1D", "P1.5W", "PT1.5H", "PT12.5M",
    "PT1.23456789S", "PT1.001001S", "PT0.000001S", "PT0.0000009S", "P-1Y2MT-60S", "PT-90M",
    "PT-1.5S", "-PT1.5S", "PT-12.5M", "P1Y15M62DT36H123M92S", "P0.5Y", "P0.5M",
]):
    add(INTERVAL, f"spec-{n}", "spec", spec)

for n, definition in enumerate([
    "", "2w 1.5h 20ms", "2 DAYS 3h 45 minutes", "1001 microseconds",
    "0.5s", "1.25 weeks", "2.5 days", "45.1256 minutes", "2 quarters 2 decades",
    "-90 minutes", "2d -3h", "-1w 2d", "1w -2d", "1h20m",
]):
    add(INTERVAL, f"from-string-{n}", "from_string", definition)

for unit, values in {
    "years": [-2, 0, 3], "months": [-13, 27], "weeks": [-5, 6], "days": [27, 28, 29, 337],
    "hours": [-49, 0, 24], "minutes": [-901, -60, 90], "seconds": [3599, 3600, 3601, 3_000_000_000],
    "milliseconds": [-1001, 1001, 1500], "microseconds": [-1001, 1, 1001, 2002, 999999, 1500001],
}.items():
    for value in values:
        add(INTERVAL, f"constructor-{unit}-{value}", "constructor", unit, value)

for n, fields in enumerate([
    [1, 2, 3, 4, 5, 6, 123456, True],
    [0, 0, 0, 0, 0, -1, -3, False],
    [0, 0, -11, 48, 0, 0, -1000, True],
    [0, 0, 0, -3, 180, 0, 0, False],
]):
    add(INTERVAL, f"parts-{n}", "parts", fields)

for n, pattern in enumerate([
    "%y|%Y|%m|%M|%d|%D|%h|%H|%i|%I|%s|%S|%f|%F|%a|%A|%r|%R|%%|%Q|%",
    "任意 %🌍 %R %Y:%M:%D %H:%I:%S.%F",
]):
    for i, spec in enumerate(["P1Y2M3DT4H5M6.123456S", "P-1Y-2M-3DT-4H-5M-6S", "-PT0S"]):
        add(INTERVAL, f"format-{n}-{i}", "format", spec, pattern)

for n in range(100):
    values = [rng.randint(-bound, bound) for bound in [3, 30, 70, 53, 131, 215, 1600000]]
    add(INTERVAL, f"cascade-{n:03}", "parts", values + [rng.choice([True, False])])

for n, spec in enumerate(["PT1H30M", "P1Y2M4DT7H30M", "-P3W2D", "P1DT62M", "PT0.123456S", "P-1Y2M"]):
    for locale in ["en", "fr", "es", "de", "ja", "ru", "ar"]:
        add(INTERVAL, f"humans-default-{n}-{locale}", "humans", spec, config(locale=locale))
        add(INTERVAL, f"humans-short-{n}-{locale}", "humans", spec, config(locale=locale, short=True, parts=3, join=True))
        add(INTERVAL, f"humans-minimum-{n}-{locale}", "humans", spec,
            config(locale=locale, minimumUnit="µs", skip=["hour", "week"], join=" / "))

for n, (spec, options) in enumerate([
    ("PT90M20S", config(parts=1, options=32)),
    ("P1DT1H32M", config(parts=2, options=128)),
    ("PT12H", config(skip=["hour", "minute"])),
    ("PT0S", config(minimumUnit="hour", options=1)),
    ("-P1D", config(syntax=2, parts=1, options=4)),
    ("PT1H", config(aUnit=True)),
]):
    add(INTERVAL, f"humans-options-{n}", "humans", spec, options)

for n in range(90):
    values = [rng.randint(-bound, bound) for bound in [2, 20, 64, 36, 90, 90, 500000]]
    unit = rng.choice(["years", "months", "weeks", "days", "hours", "minutes", "seconds", "milliseconds", "microseconds"])
    add(INTERVAL, f"total-{n:03}", "total", values + [rng.choice([True, False])], unit)

for n, (hours, days) in enumerate([(9, 0), (80, 2), (-49, 12), (0, 24)]):
    add(INTERVAL, f"cascade-custom-{n}", "custom", [0, 0, days, hours, 30, 0, 0, False], 8, 5)

for n, (a, b) in enumerate([
    ("2024-01-31T00:00:00Z", "2024-03-01T00:00:00Z"),
    ("2024-01-31T00:00:00Z", "2024-02-29T00:00:00Z"),
    ("2023-02-28T15:00:00Z", "2024-02-29T14:00:00Z"),
    ("2024-01-01T00:00:00Z", "2024-01-01T00:00:00.001001Z"),
    ("2024-03-10T00:00:00-05:00[America/New_York]", "2024-03-11T00:00:00-04:00[America/New_York]"),
    ("2024-03-10T01:48:00-05:00[America/New_York]", "2024-03-10T03:12:00-04:00[America/New_York]"),
    ("2024-11-03T01:52:30.654321-04:00[America/New_York]", "2024-11-03T01:05:10.123456-05:00[America/New_York]"),
    ("2024-11-02T00:00:00-04:00[America/New_York]", "2024-11-03T01:00:00-04:00[America/New_York]"),
    ("2024-10-06T01:45:00+10:30[Australia/Lord_Howe]", "2024-10-06T02:50:00+11:00[Australia/Lord_Howe]"),
    ("2024-01-31T23:59:59-08:00[America/Los_Angeles]", "2024-02-01T08:00:00+01:00[Europe/Paris]"),
]):
    for direction, (start, end) in enumerate([(a, b), (b, a)]):
        for absolute in [False, True]:
            add(INTERVAL, f"diff-edge-{n}-{direction}-{int(absolute)}", "diff", date(start), date(end), absolute)

for n in range(80):
    first = dt.datetime(2000, 1, 1) + dt.timedelta(days=rng.randrange(10_000), seconds=rng.randrange(86400))
    second = first + dt.timedelta(days=rng.randrange(-400, 400), seconds=rng.randrange(86400), microseconds=rng.randrange(1_000_000))
    add(INTERVAL, f"diff-seed-{n:03}", "diff", date(first.isoformat() + "Z"), date(second.isoformat() + "Z"), bool(n % 2))

for n, spec in enumerate([
    "R5/2024-01-01T00:00:00Z/P1D",
    "R0/2024-01-01/P1D",
    "R1/2024-01-01/P2D",
    "R3/2024-01-31/P1M",
    "R5/2024-02-29/P1Y",
    "R5/2024-02-29T23:45:11+05:30/PT3H",
    "R3/2024-01-01/PT0.123456S",
    "R5/2024-01-01/P1D/2024-01-03",
    "2024-01-01/2024-01-03",
    "2024-01-01/P1D/2024-01-01",
]):
    for flags in range(4):
        add(PERIOD, f"iso-{n}-{flags}", "iso", spec, flags)

for n, (start, end, spec, invert) in enumerate([
    ("2024-03-09T12:00:00-05:00[America/New_York]", "2024-03-12T12:00:00-04:00[America/New_York]", "P1D", False),
    ("2024-03-09T12:00:00-05:00[America/New_York]", "2024-03-12T12:00:00-04:00[America/New_York]", "PT24H", False),
    ("2024-03-09T02:30:00-05:00[America/New_York]", "2024-03-12T03:30:00-04:00[America/New_York]", "P1D", False),
    ("2024-11-03T00:30:00-04:00[America/New_York]", "2024-11-03T03:30:00-05:00[America/New_York]", "PT30M", False),
    ("2024-11-03T03:30:00-05:00[America/New_York]", "2024-11-03T00:30:00-04:00[America/New_York]", "PT1H", True),
    ("2024-03-02T00:00:00Z", "2024-02-25T00:00:00Z", "P2D", True),
    ("2024-03-02T00:00:00.123456Z", "2024-03-06T00:00:00Z", "P2D", False),
    ("2024-10-05T05:30:00+10:30[Australia/Lord_Howe]", "2024-10-08T06:00:00+11:00[Australia/Lord_Howe]", "P1DT1H", False),
]):
    for flags in range(4):
        add(PERIOD, f"bounds-{n}-{flags}", "bounds", date(start), date(end), spec, invert, flags)

for n in range(80):
    start = dt.datetime(2020, 1, 1) + dt.timedelta(days=rng.randrange(1600), seconds=rng.randrange(86400))
    step = rng.choice(["PT30M", "P1D", "P3DT5H", "P1W", "P1M", "P2M1D", "PT0.5S"])
    add(PERIOD, f"iso-seed-{n:03}", "iso", f"R{rng.randrange(10)}/{start.isoformat()}Z/{step}", rng.randrange(4))

for n, instant in enumerate(["2024-01-01T00:10:00.123456Z", "2024-03-10T02:30:00Z",
                           "2024-11-03T01:30:00Z", "2024-11-03T01:30:00-07:00"]):
    add(PERIOD, f"shift-timezone-{n}", "shift_timezone", date(instant), "America/New_York")

for locale in ["en", "en_GB", "fr", "ar", "ja"]:
    for n, instant in enumerate(["2021-01-01T12:15:00Z", "2024-12-29T10:00:00-05:00[America/New_York]"]):
        add(PERIOD, f"week-{locale}-{n}", "week", date(instant), locale)

for name, group in [("carbon_interval", INTERVAL), ("carbon_period", PERIOD)]:
    (CASES / f"{name}.json").write_text(json.dumps({"cases": group}, indent=2, ensure_ascii=False) + "\n")
