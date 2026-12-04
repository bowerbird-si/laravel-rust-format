"""Generate deterministic Carbon locale inputs. PHP supplies all expected values."""

import argparse
import json
import re
from datetime import datetime, timedelta, timezone
from pathlib import Path

cases = []


def date(value):
    return {"t": "date", "v": value.isoformat() + "[UTC]" if isinstance(value, datetime) else value}


def add(case_id, function, code, subject, *args, now=None):
    case = {"id": case_id, "fn": function, "args": [code, date(subject), *args]}
    if now is not None:
        case["now"] = now.isoformat()
    cases.append(case)


tokens = (
    "Y YY YYY YYYY YYYYY YYYYYY Q Qo M MM MMM MMMM Mo D DD Do DDD DDDD DDDo "
    "d dd ddd dddd do e E w ww wo W WW Wo g gg ggg gggg ggggg G GG GGG GGGG GGGGG "
    "A a H HH h hh k kk hmm hmmss Hmm Hmmss m mm s ss S SS SSS SSSS SSSSS SSSSSS SSSSSSS "
    "SSSSSSSS SSSSSSSSS Z ZZ z zz x X LT LTS L LL LLL LLLL l ll lll llll "
    "OD OM OY OH Oh Om Os N NN NNN NNNN NNNNN y yy yyy yyyy yo"
)
for stamp_id, stamp in [
    ("leap", "2024-02-29T14:30:07.123456+01:00[Europe/Brussels]"),
    ("midnight", "2021-01-03T00:01:02.999999-03:30"),
    ("unix", "1969-12-31T23:59:59.999500+00:00[UTC]"),
]:
    for token in tokens.split():
        add(f"{stamp_id}-token-{token}", "iso_format", "en", stamp, token)

for index, pattern in enumerate([
    "", "[", "]", "[word[inner]YYYY", "[escaped \\] brackets]", "YYYY\\", "🐱[ñ]\\é",
    "YYYY-MM-DD[T]HH:mm:ss.SSSZ", "YYYYYYYYYY", "LTLLL", "[LLLL] LLLLLL", "w|W|do",
    "do DDDDD DDo [S] SSSSSSSSSSS",
]):
    add(f"en-escape-{index}", "iso_format", "en", "0001-01-01T04:05:06.100001Z", pattern)

add("en-large-positive-timestamp", "iso_format", "en", "9999-12-30T00:00:00Z", "x X")
add("en-large-negative-timestamp", "iso_format", "en", "-009999-02-01T00:00:00Z", "x X")
add("en-negative-zero-milliseconds", "iso_format", "en", "1969-12-31T23:59:59.999501Z", "x X")
add("en-positive-era", "iso_format", "en", "0001-01-01T00:00:00Z", "N NNNN y yy yyy yyyy yo")
add("en-bc", "iso_format", "en", "0000-12-31T00:00:00Z", "Y YY YYYY YYYYYY N NNNN y yo W G")
add("en-negative-year", "iso_format", "en", "-000001-02-01T00:00:00+00:00[UTC]", "Y YY YYYY YYYYYY N y yo")
add("th-buddhist-era", "iso_format", "th", "2024-02-29T00:00:00Z", "N NNNN NNNNN y yy yyy yyyy yo")
add("th-before-buddhist-era", "iso_format", "th", "-000543-02-28T00:00:00Z", "N NNNN NNNNN y yy yyy yyyy yo")

curated = "ar cs da de el en en_GB es fi fr he hi id it ja ko nb nl pl pt pt_BR ru sv th tr uk vi zh_CN".split()
origin = datetime(2024, 5, 1, 14, 30, 7, 654321, tzinfo=timezone.utc)
for code in curated:
    for index, pattern in enumerate([
        "LLLL | LLL | LL | L | LTS | LT",
        "llll | lll | ll | l",
        "[ ]dddd|ddd|dd|MMMM|MMM",
        "D MMMM YYYY | Do MMM YYYY | DDDo | w wo gg W Wo GG e E",
        "A a | N NNNN y yo | OY OM OD OH Oh Om Os",
        "MMMM | MMM" if code not in {"ru", "uk"} else "[В] dddd; [У] dddd; [В прошлую] dddd",
    ]):
        for day in [0, 3]:
            add(f"{code}-iso-{index}-{day}", "iso_format", code, origin + timedelta(days=day), pattern)

    for index, pattern in enumerate([
        r"l, d F Y \a\t h:i:s A",
        "F | M",
        r"jS.F Y | D | a A | r c | y B v u T e O P p",
        r"[F] \\ \\[D\\] \é j \a F",
    ]):
        add(f"{code}-translated-{index}", "translated_format", code, origin, pattern)

    for offset in range(-7, 8):
        add(f"{code}-calendar-{offset}", "calendar", code, origin + timedelta(days=offset), date(origin))

    for step in [timedelta(), timedelta(seconds=2), timedelta(minutes=3), timedelta(hours=11), timedelta(days=30)]:
        add(f"{code}-relative-{int(step.total_seconds())}", "diff_for_humans_in", code, origin - step, date(origin))
        add(f"{code}-clock-{int(step.total_seconds())}", "diff_for_humans_in", code, origin + step, None, now=origin)

    for january_day in [1, 4, 7]:
        stamp = f"2021-01-{january_day:02}T00:00:00Z"
        add(f"{code}-week-boundary-{january_day}", "iso_format", code, stamp, "e E w ww wo gg gggg W WW Wo GG GGGG")

for code in ["ar", "pl", "ru", "cs", "he", "uk"]:
    for count in [0, 1, 2, 3, 5, 10, 11, 12, 21, 22, 23, 24, 25, 30, 59]:
        for direction in [-1, 1]:
            value = origin + timedelta(minutes=count * direction) if count else origin
            add(f"{code}-plural-{count}-{direction}", "diff_for_humans_in", code, value, None, now=origin)

for code in ["en", "ar", "pl", "ru", "cs", "he", "uk"]:
    for count in [400, 401, 602, 1000, 1001, 1002, 1003, 1011, 1100, 9999]:
        reference = f"{count + 1:04}-05-01T00:00:00Z" if count < 9999 else "9999-05-01T00:00:00Z"
        subject = "0001-05-01T00:00:00Z" if count < 9999 else "0000-05-01T00:00:00Z"
        add(f"{code}-year-diff-{count}", "diff_for_humans_in", code, subject, date(reference))

for code in ["ru", "pl", "cs", "el"]:
    for index, pattern in enumerate(["MMMM", "D MMMM", "D. MMMM", "D, MMMM", "D [de] MMMM", "Do MMMM", "LL", "ll"]):
        add(f"{code}-month-context-{index}", "iso_format", code, origin, pattern)

for hour, minute in [(0, 0), (5, 59), (6, 0), (8, 59), (9, 0), (11, 29), (11, 30), (12, 29), (12, 30), (17, 59), (18, 0)]:
    add(f"zh-meridiem-{hour}-{minute}", "iso_format", "zh_CN", origin.replace(hour=hour, minute=minute), "HH:mm A a")

for code in ["en", "ru", "zh_CN"]:
    add(f"{code}-calendar-zone", "calendar", code, "2024-03-31T00:10:00+01:00[Europe/Brussels]",
        date("2024-03-30T23:30:00Z"))
    add(f"{code}-calendar-week-year", "calendar", code, "2021-01-03T14:30:00Z", date("2020-12-31T14:30:00Z"))

gap = "2018-11-04T10:00:00-02:00[America/Sao_Paulo]"
for days in [1, 2, 6, 7, 8]:
    after = f"2018-11-{4 + days:02}T10:00:00-02:00[America/Sao_Paulo]"
    add(f"en-calendar-after-midnight-gap-{days}", "calendar", "en", after, date(gap))
    add(f"en-calendar-before-midnight-gap-{days}", "calendar", "en", gap, date(after))

add("uk-weekday-accusative-unicode-space", "iso_format", "uk", origin, "[В]\u00a0dddd")
add("uk-weekday-genitive-unicode-space", "iso_format", "uk", origin, "[минулої]\u202fdddd")

add("regional-fallback", "iso_format", "de_ZZ", origin, "LLLL")
add("normalized-regional", "iso_format", "EN-gb", origin, "LLLL")
add("unknown-resolves-english", "iso_format", "unknown", origin, "LLLL")

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--all-locales", action="store_true", help="include the optional catalogue sweep")
options = parser.parse_args()
conformance = Path(__file__).resolve().parents[1]
if options.all_locales:
    data = conformance.parent / "crates/core/src/carbon/locale/data_all.rs"
    extra = re.findall(r'^    \("([^"]+)", LOCALE_', data.read_text(), re.MULTILINE)
    for code in extra:
        for index, pattern in enumerate([
            "LLLL | LLL | LL | L | LTS | LT | llll",
            "dddd ddd dd | MMMM MMM | D MMMM | DDDo | w W gg GG e E",
            "A a | N NNNN y yo | OY OM OD OH Oh Om Os",
        ]):
            add(f"{code}-sweep-format-{index}", "iso_format", code, origin, pattern)
        for boundary in ["2021-01-01", "2023-12-31"]:
            add(f"{code}-sweep-week-{boundary}", "iso_format", code, boundary + "T11:00:00Z",
                "w ww wo gggg W WW Wo GGGG")
        add(f"{code}-sweep-translated", "translated_format", code, origin, "l, jS F Y A")
        add(f"{code}-sweep-calendar", "calendar", code, origin - timedelta(days=4), date(origin))
        for count in [1, 2, 5, 23, 59]:
            add(f"{code}-sweep-relative-{count}", "diff_for_humans_in", code,
                origin + timedelta(minutes=count), None, now=origin)
        add(f"{code}-sweep-relative-year", "diff_for_humans_in", code,
            "0001-05-01T00:00:00Z", date("9999-05-01T00:00:00Z"))

add("iso-x-scientific-midpoint-retains-zero", "iso_format", "en",
    "5138-11-16T09:46:40.005+00:00[UTC]", "x")

path = conformance / "cases" / "carbon_locale.json"
path.write_text(json.dumps({"cases": cases}, indent=2, ensure_ascii=False) + "\n")
