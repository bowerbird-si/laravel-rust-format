#!/usr/bin/env python3
"""Regenerate the deterministic Laravel Number inputs. Use generate.sh for outputs."""

import json
import math
from pathlib import Path
import random
import struct

SEED = 2954
rng = random.Random(SEED)
cases = []


def float_value(value):
    """Preserve the exact double and its type across both JSON decoders."""
    return {"t": "float", "v": repr(value), "bits": struct.pack(">d", value).hex()}


def add(function, name, *args):
    cases.append(
        {
            "id": f"{function}-{name}",
            "fn": function,
            "args": [float_value(x) if isinstance(x, float) else x for x in args],
        }
    )


int_min = -(2**63)
int_max = 2**63 - 1
neg_zero = -0.0
inf = math.inf
nan = math.nan
edge = [
    ("zero", 0), ("negative-zero", neg_zero), ("tiny-negative", -0.00005),
    ("positive-infinity", inf), ("negative-infinity", -inf), ("nan", nan),
    ("empty-fraction", 1234.0), ("grouped", -1234567.89), ("large-int", 2**53 + 1),
    ("int-min", int_min), ("int-max", int_max), ("float-at-2-to-53", float(2**53)),
    ("huge-float", 1.0000000000000002e20),
]
for function in ["format", "file_size", "percentage", "currency", "abbreviate", "for_humans", "ordinal", "trim"]:
    for name, value in edge:
        add(function, name, value)

for name, value, precision in [
    ("half-even-low", 2.5, 0), ("half-even-high", 3.5, 0),
    ("exact-binary-half", 0.125, 2), ("decimal-odd-half", 0.135, 2),
    ("decimal-half-below-binary", 2.675, 2), ("decimal-even-half", 2.685, 2),
    ("decimal-half-below-one", 1.005, 2), ("big-roundtrip-even", 111111111111111.125, 20),
    ("big-roundtrip-odd", 111111111111111.375, 20), ("big-roundtrip-quarter", 562949953421312.25, 20),
    ("smallest-double", math.ulp(0.0), 326), ("subnormal", 1.23456789012345e-310, 326),
    ("largest-double", float.fromhex("0x1.fffffffffffffp1023"), 1),
    ("int-fixed", int_max, 10), ("negative-precision", 1 / 7, -1), ("unlimited", 1 / 7, -2),
    ("wrapped-precision", 1 / 7, 2**32 + 3),
]:
    for function in ["format", "percentage"]:
        add(function, name, value, precision)
add("format", "max-overrides-precision", 1.031, 4, 2)
add("format", "max-keeps-no-trailing-zeros", 1.3, None, 2)
add("format", "negative-max", -1 / 7, None, -1)
add("format", "long-precision", 0.125, 1000)
add("percentage", "exact-large-division", 9223372036854775800, 2)
add("percentage", "max-overrides-precision", 12.31, 4, 2)

for function in ["file_size", "abbreviate", "for_humans"]:
    bounds = ([0.9 * 1024**k for k in range(1, 10)] if function == "file_size"
              else [999.5, 1000, 999500, 1000000, 999500000, 1e9, 1e12, 1e15, 1e18, 1e30])
    for index, boundary in enumerate(bounds):
        samples = [math.nextafter(boundary, -inf), boundary, math.nextafter(boundary, inf), -boundary]
        for offset, sample in enumerate(samples):
            add(function, f"boundary-{index}-{offset}", sample)
    add(function, "negative-max-precision", -0.0001, 3, 2)
    add(function, "bytes-half-tie", 2560)
    add(function, "largest-double", float.fromhex("0x1.fffffffffffffp1023"))
add("for_humans", "abbreviate-option", 1200, 0, 2, True)
add("for_humans", "zero-with-negative-precision", 0, -(2**32) + 2)
add("for_humans", "negative-rounded-zero-with-wrapped-precision", -0.001, -(2**32) + 2)

currencies = """
    USD EUR GBP CAD AUD NZD HKD SGD BRL INR JPY CNY TWD KRW VND NGN THB ILS PHP MXN
    CHF KWD JOD BHD OMR TND IQD LYD CLF UYW USN SEK NOK DKK ISK PLN CZK RON HUF
    RUB UAH RSD BGN BYN TRY RWF XAF XOF XPF XCD XTS XXX ZZZ AOA MGA KMF DJF
    CLP MRO MRU TMM VEF VES WST XAU ADP ESP FRF ITL DEM BEF LUF PTE COP CZK
    ATS BGL BIF BYR CRC CYP EEK GRD GNF HNL IDR IRR KHR LAK LBP LKR LTL LVL
    MMK MNT MUR PYG SLL SLE SOS STD STN SYP UGX UZP YER ZMK ZMW ZWD ZWL SCR
""".split()
for code in sorted(set(currencies)):
    add("currency", f"code-{code}", 1234.56789, code)
    add("currency", f"negative-{code}", -1234.5, code)
    add("currency", f"override-{code}", -1234.5, code, 1)
for code in ["USD", "EUR", "CHF", "KWD", "JPY", "ZZZ"]:
    for name, value in [("inf", inf), ("negative-inf", -inf), ("nan", nan), ("negative-zero", -0.001)]:
        add("currency", f"{name}-{code}", value, code)
for index, code in enumerate(["", "0", "US", "💰", "usd", "usD💰", "ZZZ-extra", " A1", "AB ", "AA+", "A$B", "A\x00B"]):
    add("currency", f"unusual-code-{index}", 12.5, code)
add("currency", "implicit-precision", 1 / 7, "KWD", -1)
add("currency", "negative-precision", 1 / 7, "KWD", -2)
add("currency", "clamped-precision", 0.125, "KWD", 1001)

for value in range(-115, 116):
    if abs(value) <= 23 or abs(value) >= 97:
        add("ordinal", f"integer-{value}", value)
for index, value in enumerate([
    0.49, math.nextafter(0.5, -inf), 0.5, 0.99, -0.49, -0.5, -0.99, 1.9, -1.9, 2.5,
    3.5, 10.9, 11.9, 12.9, 20.9, 21.9, 999.9, 1000.9, 2**31 - 7.0, 2**32 + 1.0,
    -(2**32 + 1.0), -(2**32 + 1.1), 2**54 + 4.0, -(2**54 + 4.0),
    2**32 + 1, 2**32 - 1, 2**53 - 1, int_min + 1, int_max - 2,
]):
    add("ordinal", f"edge-{index}", value)

for index, value in enumerate([1e16, 1e17, 1e-7, 99999999999999980.0, -0.0, 1.0, -1.0, 1.25]):
    add("trim", f"json-number-{index}", value)
for name, args in [
    ("low", (-1, 0, 4)), ("within", (2.5, 0, 4)), ("high", (5, 0, 4.0)),
    ("max-tie", (1.0, 0, 1)), ("min-tie", (0.0, 0, 1.0)), ("inverted", (1, 2, 0)),
    ("nan-number", (nan, 0, 1)), ("nan-min", (0, nan, 1)), ("nan-max", (0, 1, nan)),
    ("negative-zero", (0, -0.0, -0.0)), ("large-int", (2**53 + 1, 0, 2**53)),
]:
    add("clamp", name, *args)
for name, args in [
    ("inclusive", (10, 5)), ("remainder", (11, 5)), ("negative-by", (11, -5)),
    ("empty", (10, 5, 10)), ("offset", (10, 5, 0, 0)), ("overflow", (int_max, 10, int_max - 5)),
    ("floats", (1.5, 0.5, 0.0, 0.1)), ("zero-by", (1, 0)), ("negative-zero-by", (1, -0.0)),
    ("negative-start", (5, 3, -5)), ("nan-by", (4, nan)), ("inf-by", (4, inf)),
    ("long-step", (4, int_min)), ("step-overflow-to-inf", (inf, 1e308)),
]:
    add("pairs", name, *args)

for index in range(120):
    digits = rng.choice([0, 1, 2, 3, 4, 7, 12, 18])
    denominator = 10 ** digits
    n = (rng.randrange(-999999, 999999) + 0.5) / denominator
    n = math.nextafter(n, rng.choice([-inf, n, inf]))
    function = rng.choice(["format", "percentage", "currency", "file_size", "abbreviate", "for_humans"])
    extra = (rng.choice(currencies), digits) if function == "currency" else rng.choice([(digits,), (0, digits)])
    add(function, f"seeded-halfway-{index}", n, *extra)

for index in range(200):
    bits = rng.getrandbits(64)
    double = struct.unpack(">d", bits.to_bytes(8, "big"))[0]
    value = rng.choice([double, rng.randrange(int_min, int_max + 1), rng.uniform(-5e12, 5e12)])
    function = rng.choice(["format", "percentage", "currency", "file_size", "abbreviate", "for_humans", "ordinal", "trim"])
    digits = rng.choice([0, 1, 2, 5, 9, 18])
    if function == "currency":
        extra = (rng.choice(currencies), rng.choice([None, digits]))
    elif function in ["ordinal", "trim"]:
        extra = ()
    else:
        extra = rng.choice([(), (digits,), (0, digits)])
    add(function, f"seeded-wide-{index}", value, *extra)

nan = {"t": "float", "v": "NAN"}
add("clamp", "nan-inexact-integer-min", nan, -9007199254740993, 0)
add("clamp", "inexact-integer-nan-min", -9007199254740993, nan, 0)

out = Path(__file__).resolve().parents[1] / "cases" / "number.json"
lines = ",\n".join(f"    {json.dumps(case, ensure_ascii=False)}" for case in cases)
out.write_text(f'{{\n  "cases": [\n{lines}\n  ]\n}}\n')
print(f"{len(cases)} cases (seed {SEED})")
