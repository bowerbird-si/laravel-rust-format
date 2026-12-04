"""Generate deterministic inputs for the PHP core conformance group.

Run with python3 conformance/tools/php_cases.py, then conformance/generate.sh php.
Exact IEEE 754 inputs use tagged bit patterns, including the floats beside decimal ties.
"""

import collections
from decimal import Decimal
import json
import math
from pathlib import Path
import random
import struct
import sys


def float_arg(value):
    return {"t": "float", "bits": struct.pack(">d", value).hex()}


def int_arg(value):
    return {"t": "int", "v": str(value)}


def main():
    cases = []
    rng = random.Random(2952)

    def case(function, name, *args):
        cases.append({"id": f"{function}-{name}", "fn": function, "args": args})

    def rounding(name, value, precision):
        case("round", name, value, precision)
        case("number_format", name, value, precision)

    case("round", "default", float_arg(-1.5))
    case("number_format", "default", float_arg(2.5))

    ties = [
        ("half", "0.5", 0),
        ("two-half", "2.5", 0),
        ("one-005", "1.005", 2),
        ("point-285", "0.285", 2),
        ("one-45", "1.45", 1),
        ("one-955", "1.955", 2),
        ("five-055", "5.055", 2),
        ("two-675", "2.675", 2),
        ("tenths", "12.35", 1),
        ("tens", "155", -1),
        ("hundreds", "1250", -2),
        ("thousands", "1500", -3),
        ("big", "1000000000000000.5", 0),
        ("scaled-cutoff", "100000000000000.125", 2),
        ("small", "5e-309", 308),
        ("large", "5e307", -308),
        ("large-scale", "5e22", -23),
        ("small-scale", "5e-29", 29),
    ]
    for name, midpoint, precision in ties:
        value = float(midpoint)
        for label, sample in (
            ("lower", math.nextafter(value, 0)),
            ("at", value),
            ("higher", math.nextafter(value, math.inf)),
        ):
            rounding(f"{name}-{label}", float_arg(sample), precision)
            rounding(f"negative-{name}-{label}", float_arg(-sample), precision)

    for name, value, precisions in [
        ("negative-zero", -0.0, [-309, -2, 0, 3, 309]),
        ("negative-rounds-to-zero", -0.4, [-23, -22, 0]),
        ("negative-precision", 1234.5678, [-3, -2, -1]),
        ("negative-decimals", 1234.5, [-2]),
        ("million-carry", 999999.99999, [2, 4]),
        ("high-precision", 1.005, [15, 16, 20, 53, 319]),
        ("high-precision-negative", -1.001, [15, 20, 23, 308]),
        ("exact-binary-fraction", 1 / 128, [5, 6, 7, 45]),
        ("tiny", 1.23456789012345e-306, [300, 308, 309, 318, 319, 400]),
        ("negative-subnormal", -1e-310, [308, 309, 318, 325]),
        ("min-subnormal", math.ulp(0.0), [308, 309, 318, 324]),
        ("min-normal", sys.float_info.min, [306, 308, 310, 318, 350]),
        ("large-integral-float", 1e20, [-21, -19, 0, 2]),
        ("large-even-float", float(2**52), [0, 1]),
        ("scaled-large-float", 9e14, [0, 1, 2]),
        ("large-integral-float-rounding", 365_511_840_078_993_024.0, [-4, -3, -1]),
        ("large-integral-float-shift-tie", 162_428_133_551_878_496.0, [-3]),
        ("min-signed-int-float", float(-2**63), [-19, -3, -1]),
        ("beyond-max-signed-int-float", float(2**63), [-19, -3, -1]),
        ("large-inexact-float", 1e23, [-23, 0, 2]),
        ("largest-float", sys.float_info.max, [-309, -308, -307, 0, 20]),
        ("negative-largest-float", -sys.float_info.max, [-309, -308, -307, 0, 20]),
        ("infinite", math.inf, [-2, 0, 3]),
        ("negative-infinite", -math.inf, [-2, 0, 3]),
        ("nan", math.nan, [-2, 0, 3]),
    ]:
        for precision in precisions:
            rounding(f"{name}-{precision}", float_arg(value), precision)

    integers = [
        -2**63,
        2**63 - 1,
        -2**53 - 1,
        2**53 + 1,
        2**53 + 3,
        45_000_000_000_000_005,
        900_000_000_000_000,
        499_999_999_999_999_999,
        4_999_999_999_999_999_999,
        5_000_000_000_000_000_000,
        -50,
        -45,
        -4,
        0,
        5,
        15,
    ]
    for value in integers:
        case("echo", f"int-{value}", int_arg(value))
        for precision in [-2147483648, -20, -19, -18, -3, -2, -1, 0, 1, 25]:
            rounding(f"int-{value}-{precision}", int_arg(value), precision)

    for index in range(72):
        precision = rng.choice([-295, -51, -29, -23, -22, -9, -4, -1, 0, 1, 2, 5, 12, 21, 22, 23, 29, 51, 295])
        # Include scaled values near the point at which PHP keeps the original float.
        units = rng.randrange(10 ** rng.randrange(0, 17))
        offset = rng.choice([".0", ".125", ".5", ".875"])
        value = float(Decimal(f"{units}{offset}").scaleb(-precision))
        if rng.randrange(2):
            value = -value
        value = math.nextafter(value, rng.choice([-math.inf, math.inf, value]))
        rounding(f"sampled-decimal-{index}", float_arg(value), precision)

    for index in range(64):
        bits = rng.getrandbits(64)
        value = struct.unpack(">d", bits.to_bytes(8, "big"))[0]
        if not math.isfinite(value) or value == 0:
            continue
        exponent = math.floor(math.log10(abs(value)))
        precision = rng.choice([-exponent + rng.randrange(-2, 18), rng.randrange(-17, 18)])
        rounding(f"sampled-bits-{index}", float_arg(value), precision)
        case("echo", f"sampled-bits-{index}", float_arg(value))

    for name, number in [
        ("sum", 0.1 + 0.2),
        ("integral-float", 4.0),
        ("negative-zero", -0.0),
        ("fixed-small", 1e-4),
        ("carry-to-fixed-small", math.nextafter(1e-4, 0)),
        ("scientific-small", 1e-5),
        ("scientific-large", 1e14),
        ("scientific-larger", 1e15),
        ("carry-to-scientific", 99_999_999_999_999.5),
        ("fixed-large", 99_999_999_999_999.48),
        ("even-decimal-tie", 123_456_789_012_345.0),
        ("odd-decimal-tie", 123_456_789_012_355.0),
        ("smallest-float", math.ulp(0.0)),
        ("largest-float", sys.float_info.max),
        ("infinity", math.inf),
        ("negative-infinity", -math.inf),
        ("nan", math.nan),
        ("negative-nan", -math.nan),
    ]:
        case("echo", name, float_arg(number))

    for name, number, precision, point, separator in [
        ("arabic-separators", float_arg(-1234.5), 3, "٫", "٬"),
        ("thin-grouping", int_arg(12345678), 2, ",", "\u202f"),
        ("multi-character", float_arg(1234567.983), 2, "·.", "🐈|"),
        ("empty-both", float_arg(1234.5), 2, "", ""),
        ("empty-thousands", float_arg(-1234.5), 2, ",", ""),
        ("empty-decimal", int_arg(1234), 2, "", "|"),
        ("null-defaults", float_arg(1234.5), 2, None, None),
        ("embedded-null-float", float_arg(1234.5), 2, "\0", "a\0b"),
        ("embedded-null-int", int_arg(1234), 2, "\0", "a\0b"),
        ("no-fraction", float_arg(1234.5), -1, "?", "___"),
        ("rounded-int-overflow", int_arg(-2**63), -19, "|", "·"),
    ]:
        case("number_format", name, number, precision, point, separator)

    for function in ["ucfirst", "lcfirst", "ucwords", "strtolower", "strtoupper"]:
        for name, word in [
            ("empty", ""),
            ("ascii", "hELLO wOrLd"),
            ("uppercase-ascii", "ABC XYZ"),
            ("ascii-prefix", "café élan"),
            ("non-ascii-prefix", "ÉLAN café"),
            ("combining-mark", "e\u0301lan e\u0301lan"),
            ("non-ascii", "ßﬀ İı Σσς Привет مرحبا 東京"),
            ("punctuation", "one-two_some/thing\tat.the"),
            ("spaces", "  alpha\tbeta\ngamma\rdelta\fepsilon\vomega"),
            ("non-delimiters", "\0abc\u00a0def\u202fgamma\u2003delta"),
            ("emoji", "🧭road quest"),
        ]:
            case(function, name, word)

    for name, word, delimiters in [
        ("dash", "one-two three", "-"),
        ("none", "one two", ""),
        ("only-null", "one\0two three\0four", "\0"),
        ("multibyte", "aébçbγc", "éç"),
        ("matching-case", "aaa-aBa-aAa", "a"),
        ("letter-range", "foo-aab.azb", "a..z"),
        ("digit-range", "word9other2third", "0..9"),
        ("descending-range", "foo-aab.azb", "z..a"),
        ("leading-delimiter", "-one-two", "-"),
    ]:
        case("ucwords", name, word, delimiters)

    case("echo", "scientific-midpoint-retains-zero", {"t": "float", "v": "100000000000005.0"})

    output = Path(__file__).resolve().parents[1] / "cases" / "php.json"
    lines = ",\n".join(f"        {json.dumps(item, ensure_ascii=False)}" for item in cases)
    output.write_text(f'{{\n    "cases": [\n{lines}\n    ]\n}}\n', encoding="utf-8")
    print(len(cases), "cases:", dict(collections.Counter(item["fn"] for item in cases)))


if __name__ == "__main__":
    main()
