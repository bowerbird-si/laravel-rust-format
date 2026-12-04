#!/usr/bin/env python3
"""Regenerate the deterministic number_ext case inputs. PHP generates the outputs."""

import json
import random
import struct
from pathlib import Path

randomizer = random.Random(2941)
cases = []


def add(function, args):
    args = [
        {"t": "float", "v": repr(value), "bits": struct.pack(">d", value).hex()}
        if isinstance(value, float) else value
        for value in args
    ]
    cases.append({"id": f"{function}-{len(cases):05}", "fn": function, "args": args})


def float_tag(value):
    return {"t": "float", "v": value}


special = [float_tag(value) for value in ("NAN", "INF", "-INF", "-0")]
integers = list(range(-31, 111))
for magnitude in range(2, 19):
    power = 10 ** magnitude
    integers.extend([power - 1, power, power + 1, -power + 1, -power, -power - 1])
integers.extend([
    2**31 - 1, 2**31, 2**31 + 1, 2**53 - 1, 2**53, 2**53 + 1, 2**54,
    -2**63, -2**63 + 1, 2**63 - 1,
    *(randomizer.randint(-10**18, 10**18) for _ in range(130)),
])
fractions = [
    -21.05, 0.0001, -0.0001, 0.1, 1.005, -1.005, 1.35, 1.95, 1.2345678901234567,
    100.00000000000001, 0.10000000000000002, 0.9999999999999999, 1.9999999999999998,
    5e-324, 1e-308, 1e-100, 1e-50, 1e-21, 1e-20, 1.234e-20, 9.999e-21, 1e-19,
    1e-16, 1e-15, 1e-14, float(2**54 - 2), float(2**54 + 4), 1e17, -1e17, 1e18, -1e18,
    1e18 + 128, 1e18 + 256, float(2**63), 1e19, -1e19, 1e100, -1e100, 1e308,
    *(randomizer.randint(-99999999, 99999999) / 10**randomizer.randint(1, 8) for _ in range(100)),
]
for value in integers + fractions + special:
    add("spell", [value])
    add("spell_ordinal", [value])
for value in integers[:150] + fractions[:14]:
    add("spell", [value, -4, 25])
for value, after, until, locale in [
    (10000, None, 10000, "fr"), (-10000, -10000, None, "ar_EG"),
    (1, 2, 0, "de"), (2**53 + 1, 2**53, None, "en"),
    (float(2**53), 2**53 + 1, None, "en"), (1.25, 1, 2, "en-GB"),
]:
    add("spell", [value, after, until, locale])
for value in integers[::4] + fractions[::7] + special:
    add("spell", [value, None, None, "en_IN"])
    add("spell_ordinal", [value, "en_IN"])
    add("ordinal", [value, "en_IN"])
for value in integers[45:105] + [-1.4, -1.9, 1.4, 1.9, 2.5, 1e17] + special:
    add("ordinal", [value, "en_GB"])

parse_strings = [
    "", "+", "-", "   ", "123abc", " 123", "+123", "−123", "⁻123", "﹣123", "—123",
    "- 123", "-0", "-0.00", "-.0", "∞", "-∞", "INF", "NaN", "nan", "-NaN", "NANfoo",
    " 1", "\t1", "1\n2", "1\u000023", "1\t234", "1\u200e2", "\u200e12", "\u206612",
    "−\u200e12", "1\u200e,234", "1e\u200e3", "1e−\u20663",
    "1.2", ".2", ".", "-.2", "1.2.3", "1.2,3", "1.e3", "1e+3", "1e-3", "1E３", "1ｅ3",
    "1000e-3", "1E", "1e+", "1.e", "1e2147483648", "-1e-2147483649", "0e2147483648",
    "1e2,345", "1e⁺3", "2.2250738585072014e-308", "1e-400", "5e-324", "1e400",
    "1,23,", "1234,567", "1,234,", "1,234,abc", "1,234,56", "1,,234", "1,.2", "1,234,.5",
    "1,234 567", "1 234,567", "1\u00a0234\u202f567", "1’234", "1٫234", "1،234", "1. 2",
    "١٢٣.٤٥", "１２３，４５６", "１,２３４．５", "١២3", "𑁨𑁩𑁪.𑁫", "𝟏𝟐𝟑.𝟒",
    "9223372036854775807.9", "9223372036854775808", "-9223372036854775808",
    "-9223372036854775808.1", "92233720368547758070e-1", "-92233720368547758081e-1",
    "2147483647.9", "-2147483648.9",
]
for grouping in (",", " ", "\u00a0", "\u202f", "\u2009", "٬", "，", "'", "’"):
    for whole in ("1{0}001", "0{0}123", "000{0}123", "12{0}345{0}678", "1234{0}567", "1{0}12", "1{0}23{0}456", "{0}123"):
        for suffix in ("", ".125kg", "   "):
            parse_strings.append(whole.format(grouping) + suffix)
for _ in range(140):
    n = randomizer.randint(-10**16, 10**16)
    frac = randomizer.randint(0, 9999999)
    exponent = randomizer.randint(-28, 22)
    parse_strings.append(f"{n:,}.{frac:07}e{exponent:+}kg")
for value in sorted(set(parse_strings)):
    add("parse", [value])
    add("parse", [value, 1])
    add("parse", [value, 2])
    add("parse", [value, 3])
    add("parse_int", [value])
    add("parse_float", [value])

locales = [
    "en", "en_GB", "en_IN", "en_US_POSIX", "de", "de_CH", "fr", "fr_CH", "es", "es_MX",
    "it", "nl", "pt_BR", "pt_PT", "sv", "pl", "ru", "tr", "ja", "zh", "zh_Hant_TW",
    "ko", "ar", "ar_EG", "ar_SA", "fa", "he", "hi", "bn", "as", "mr", "my", "dz", "ne",
    "ckb", "pa_Arab", "th", "uk", "fi", "fr_CA", "id", "km", "lo", "se", "yue",
]
amounts = [
    0, -0.0001, 0.005, -0.005, 1.015, 2.5, 3.5, -12.345, 999.995, 1000, -1000.135,
    10000, -1234.125, 1234567.875, -123456789.215, 9007199254740993, -9223372036854775808,
    1.7976931348623157e308, *special,
]
for locale in locales:
    for index, value in enumerate(amounts):
        add("format", [value, None, None, locale])
        add("format", [value, index % 4, None if index % 2 == 0 else index % 6, locale])
        add("percentage", [value, index % 4, None if index % 2 == 0 else index % 6, locale])

    for code in ("USD", "EUR", "JPY", "CHF", "KWD", "BHD", "CLF", "CAD", "AUD", "SEK", "CNY", "EGP",
                 "INR", "RUB", "ILS", "NOK", "XAF", "XXX", "RSD", "PTE", "ESP", "ZZZ", "Z Z", " ZZ",
                 "ZZ ", " Z ", "Z-$", "usd extra", "€€€", "", "0"):
        values = (-12345678.125, 1234.125, -0.005, special[1], special[2], special[0])
        indices = range(6) if locale in {"en", "de_CH", "fr", "ar_EG", "bn", "en_US_POSIX"} else (
            randomizer.choice((0, 2, 4)), randomizer.choice((1, 3, 5))
        )
        for index in indices:
            value = values[index]
            default = "EUR" if index % 2 == 0 else "JPY"
            add("currency", [value, code, locale, None if index % 2 == 0 else 3, default])

for locale, number, precision, maximum in [
    ("fr", 2560, 1, None), ("fr", 1250, 2, None), ("fr", 999.5, 0, None),
    ("de", 999950, 1, None), ("ar_EG", 0, 1, 2), ("ar_EG", 0, 0, 2),
    ("ar_EG", -0.01, 1, 2), ("bn", -1234, 1, 3), ("en", 1e18, 1, 3),
    ("fr", special[0], 1, None), ("en_IN", 921.6, 1, 2),
]:
    for function in ["file_size", "abbreviate", "for_humans"]:
        add(function, [number, precision, maximum, locale])

output = Path(__file__).resolve().parents[1] / "cases" / "number_ext.json"
with output.open("w", encoding="utf-8") as file:
    file.write('{"cases":[\n')
    file.write(",\n".join(f"  {json.dumps(case, ensure_ascii=False, separators=(',', ':'))}" for case in cases))
    file.write("\n]}\n")
print(f"{len(cases)} number_ext cases")
