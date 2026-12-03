"""Regenerate Carbon formatting inputs. Expected outputs come from conformance/generate.sh."""

from datetime import datetime, timedelta, timezone
from pathlib import Path
import json
import random

PATTERNS = [
    "M j, Y", "F Y", "Y-m", "j M Y", "M Y", "M j", "Y-m-d", "H:i", "n", "F",
    "D j M Y, H:i", "l j F Y, H:i", r"Y-m-d\TH:i:s\Z", "P", r"Ymd\THis\Z",
    r"o-\WW", "jS F", r"l jS \of F Y h:i:s A", r"l jS \o\f F Y h:i:s A",
]
ALL_LETTERS = "d D j l N S w z W F m M n t L o X x Y y a A B g G h H i s u v e I O P p T Z c r U"
HELPERS = [
    "to_iso8601_string", "to_iso_string", "to_date_string", "to_time_string",
    "to_date_time_string", "to_atom_string", "to_rfc2822_string",
    "to_formatted_date_string", "to_day_date_time_string", "to_cookie_string",
    "to_rss_string", "to_w3c_string",
]
DATES = {
    "utc": "2026-12-03T13:30:07.123456+00:00[UTC]",
    "amsterdam": "2026-12-03T14:30:07.123456+01:00[Europe/Amsterdam]",
    "amsterdam-summer": "2026-07-01T04:05:06.078901+02:00[Europe/Amsterdam]",
    "iso-previous-year": "2027-01-01",
    "iso-same-year": "2027-01-04",
    "iso-next-year": "2018-12-31",
    "last-day-of-leap-year": "2024-12-31",
    "century-leap": "2000-02-29",
    "century-common": "1900-02-28",
    "before-epoch": "1969-12-31T23:59:59.999999+00:00[UTC]",
    "epoch": "1970-01-01T00:00:00.000001+00:00[UTC]",
    "kolkata": "2026-12-03T12:09:10+05:30[Asia/Kolkata]",
    "kolkata-utc-previous-day": "2026-12-03T00:09:10.000009+05:30[Asia/Kolkata]",
    "kathmandu": "2026-12-03T14:09:10+05:45[Asia/Kathmandu]",
    "chatham": "2026-12-03T00:30:00+13:45[Pacific/Chatham]",
    "chatham-winter": "2026-07-03T00:30:00+12:45[Pacific/Chatham]",
    "numeric-abbreviation": "2026-12-03T15:00:00+03:00[Asia/Riyadh]",
    "gmt": "2026-12-03T12:00:00+00:00[Etc/GMT]",
    "etc-utc": "2026-12-03T12:00:00+00:00[Etc/UTC]",
    "azores-summer": "2026-07-03T00:30:00+00:00[Atlantic/Azores]",
    "fixed-east": "2026-12-03T12:09:10.123999+05:45",
    "fixed-west": "2026-12-03T23:59:59.999999-03:30",
    "fixed-second-east": "2026-12-03T13:29:30Z[+00:00:30]",
    "fixed-second-west": "2026-12-03T17:00:57Z[-03:30:57]",
    "fixed-second-negative-zero": "2026-12-03T13:30:30Z[-00:00:30]",
    "historic-monrovia": "1960-12-03T13:30:00-00:44:30[Africa/Monrovia]",
    "year-one": "0001-01-01",
    "year-one-utc-previous-year": "0001-01-01T00:00:00+05:00",
    "year-zero": "0000-01-01",
    "year-negative-one": "-000001-01-01T00:00:00+00:00[UTC]",
    "year-negative-century": "-000100-01-01T00:00:00+00:00[UTC]",
    "year-negative-crossing-zero": "-000001-12-31T23:59:59-05:00",
    "year-negative-crossing-back": "-000001-01-01T00:00:00+05:00",
    "year-near-upper-bound": "9999-12-29",
}

# The instant and offsets distinguish both occurrences of a repeated local time.
TRANSITIONS = [
    ("amsterdam-spring", "Europe/Amsterdam", "2026-03-29T01:00:00", 60, 120),
    ("amsterdam-fall", "Europe/Amsterdam", "2026-10-25T01:00:00", 120, 60),
    ("new-york-spring", "America/New_York", "2026-03-08T07:00:00", -300, -240),
    ("new-york-fall", "America/New_York", "2026-11-01T06:00:00", -240, -300),
    ("lord-howe-fall", "Australia/Lord_Howe", "2026-04-04T15:00:00", 660, 630),
    ("lord-howe-spring", "Australia/Lord_Howe", "2026-10-03T15:30:00", 630, 660),
    ("chatham-fall", "Pacific/Chatham", "2026-04-04T14:00:00", 825, 765),
    ("chatham-spring", "Pacific/Chatham", "2026-09-26T14:00:00", 765, 825),
]


def relative_time(instant, seconds, offset, zone):
    utc = datetime.fromisoformat(instant).replace(tzinfo=timezone.utc)
    local = (utc + timedelta(seconds=seconds)).astimezone(timezone(timedelta(minutes=offset)))
    return f"{local.isoformat()}[{zone}]"


def cases():
    for label, date in DATES.items():
        yield label, "format", date, ALL_LETTERS

    # The system and bundled tzdb builds disagree on Dublin's winter DST flag.
    yield "dublin-winter-offset", "format", "2026-01-03T00:30:00+00:00[Europe/Dublin]", "e T O P p Z"

    for label, zone, instant, before, after in TRANSITIONS:
        for delta in [-3600, -1800, -1, 0, 1, 1800, 3600]:
            date = relative_time(instant, delta, before if delta < 0 else after, zone)
            yield f"{label}-{delta:+}", "format", date, ALL_LETTERS
            if delta in [-1, 0]:
                yield f"{label}-{delta:+}-iso", "to_iso_string", date
                yield f"{label}-{delta:+}-cookie", "to_cookie_string", date

    for label in ["amsterdam", "iso-previous-year", "chatham", "fixed-west"]:
        for index, pattern in enumerate(PATTERNS):
            yield f"{label}-pattern-{index}", "format", DATES[label], pattern

    for label in [
        "utc", "amsterdam", "amsterdam-summer", "kolkata-utc-previous-day", "chatham",
        "before-epoch", "fixed-west", "historic-monrovia", "year-negative-one",
        "year-zero", "year-near-upper-bound",
    ]:
        for function in HELPERS:
            yield f"{label}-{function}", function, DATES[label]

    for label in ["year-one-utc-previous-year", "year-negative-crossing-zero",
                  "year-negative-crossing-back", "fixed-second-east", "fixed-second-west"]:
        yield f"{label}-iso", "to_iso_string", DATES[label]

    for day in range(1, 32):
        yield f"ordinal-{day}", "format", f"2026-12-{day:02}", "jS"

    for index, pattern in enumerate([
        "", "\\", "\\\\", "Y\\", "Y\0m", r"\Y\\Y\q", r"é \日 🗓️ ♥ \é", "QqJkC!💡", "%Y-%m-%d",
        r"\c \r c r", r"\a\b\c\d\e\f\g\h\i\j\k\l\m\n\o\p\q\r\s\t\u\v\w\x\y\z",
    ]):
        yield f"escaping-{index}", "format", DATES["amsterdam"], pattern

    for day in ["1969-12-30", "1969-12-31", "1970-01-01", "1970-01-02", "2026-12-03"]:
        for time in ["00:00:00", "05:00:00", "05:00:00.999999", "11:00:00", "17:00:00",
                     "22:59:59.999999", "23:00:00", "23:01:26.399999", "23:01:26.400000",
                     "23:01:27", "23:59:59.999999"]:
            yield f"beats-{day}-{time}", "format", f"{day}T{time}+00:00[UTC]", "B U u"

    randomizer = random.Random(2968)
    base = datetime(1800, 1, 1)
    for index in range(160):
        offset = randomizer.choice([-720, -630, -480, -330, -135, 0, 120, 330, 345, 570, 765, 840])
        local = base + timedelta(
            days=randomizer.randrange(110_000),
            seconds=randomizer.randrange(86_400),
            microseconds=randomizer.randrange(1_000_000),
        )
        date = local.replace(tzinfo=timezone(timedelta(minutes=offset))).isoformat()
        if offset == 0:
            date += "[UTC]"
        yield f"sample-{index:03}", "format", date, ALL_LETTERS


def main():
    rows = [
        {"id": label, "fn": function, "args": [{"t": "date", "v": date}, *arguments]}
        for label, function, date, *arguments in cases()
    ]
    content = '{\n  "cases": [\n' + ",\n".join(
        "    " + json.dumps(row, ensure_ascii=False) for row in rows
    ) + "\n  ]\n}\n"
    path = Path(__file__).resolve().parents[1] / "cases" / "carbon_format.json"
    path.write_text(content, encoding="utf-8")


if __name__ == "__main__":
    main()
