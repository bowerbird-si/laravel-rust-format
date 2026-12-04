"""Regenerate the deterministic PHP value, sprintf, and JSON conformance inputs."""

import itertools
import json
import math
import random
import struct
from pathlib import Path

TARGET = Path(__file__).resolve().parents[1] / "cases"
MIN_INT = -(2**63)
MAX_INT = 2**63 - 1
RNG = random.Random(3075)


def floating(value):
    return {"t": "float", "bits": struct.pack(">d", value).hex()}


def mapping(*pairs):
    return {"t": "map", "v": pairs}


def save(group, cases):
    rows = (json.dumps(case, ensure_ascii=False, separators=(",", ": ")) for case in cases)
    (TARGET / f"{group}.json").write_text(
        '{\n    "cases": [\n        ' + ",\n        ".join(rows) + "\n    ]\n}\n",
        encoding="utf-8",
    )


def case(function, suffix, *args):
    return {"id": f"{function}-{suffix}", "fn": function, "args": args}


TEXT = "é🌍</script>&'\"/\\\n\t\r\b\f\0\x01\u2028\u2029"
FLOATS = [
    -0.0, 0.0, -0.1, 0.1 + 0.2, 1.0, -12.9, 1e-4, 1e-5, 1e14, 1e16, 1e17,
    float.fromhex("0x0.0000000000001p-1022"), float.fromhex("0x1.fffffffffffffp1023"),
    1e20, -1e20, float(2**63), float(2**64), math.nextafter(float(2**64), 0),
    1000000000000000.25, 1000000000000000.75, math.inf, -math.inf, math.nan,
]
STRINGS = [
    "", "0", "00", "0.0", " ", "01", "1", " 1", "1 ", " 12", "12abc", "  -.5a",
    ".1", "1.", "1e1", "10", "1e3", "1e+abc", "1.e-2", " -0", "-0abc", "-0.0",
    "+0", "\t\n\r\v\f1\t", "1\x00", "\x001", "0x20", "0b111", "2_000",
    "\u00a01", "１", "INF", "-INF", "NAN", "abc", "1e309", "2e309", "-1e309",
    " 1e309 ", "1e-9999", "-1e-9999", "1e20", "-1e20",
    str(MAX_INT), str(MAX_INT + 1), str(MAX_INT + 2), "0" + str(MAX_INT + 1),
    str(MAX_INT + 1) + ".0", str(MIN_INT), str(MIN_INT - 1), str(MIN_INT - 2),
    "9007199254740993", "9007199254740992.0", TEXT,
]
ARRAYS = [
    [], [0], [1], ["1"], [None, False, 0, floating(-0.0), "", "0", [], "00", "0.0", " "],
    mapping([2, "a"], ["01", "b"], [-5, "0"], ["empty", []], ["nested", [0]]),
    mapping(["01", "b"], [-5, False], [2, "a"], ["empty", []], ["nested", ["0"]]),
    mapping(["1", "old"], [1, "new"], ["-5", 1], ["01", 2], ["1.0", 3],
            [" 1", 4], ["-0", 5], ["+1", 6], [str(MAX_INT + 1), 7]),
    mapping([1, "first"], [0, "second"]),
    mapping([0, "second"], [1, "first"]),
    mapping([TEXT, [floating(1.0), 0]], ["a", mapping([2, None])]),
    [floating(math.nan)],
]


def values():
    scalars = [None, False, True, 0, 1, -1, 10, MIN_INT, MAX_INT, 2**53 + 1]
    inputs = scalars + [floating(v) for v in FLOATS] + STRINGS + ARRAYS
    cases = [
        case(fn, index, value)
        for fn in ("boolval", "intval", "floatval", "echo", "strval")
        for index, value in enumerate(inputs)
    ]
    cross_types = [
        [None], [False, True], [0, 1, 10, MIN_INT, MAX_INT],
        [floating(v) for v in (-0.0, 1.0, math.nan, math.inf, float(2**63))],
        ["", "0", "01", "1e1", "abc", "NAN", "INF", " 1 ", str(MAX_INT + 1), "1e309"],
        ARRAYS,
    ]
    pairs = [(a, b) for a, b in itertools.combinations(cross_types, 2)]
    cross = [(a, b) for left, right in pairs for a, b in itertools.product(left, right)]
    cross.extend((b, a) for a, b in cross[:])
    cross.extend(itertools.product(cross_types[3], repeat=2))
    cross.extend(itertools.product(ARRAYS, repeat=2))
    cross.extend(RNG.sample(list(itertools.combinations(STRINGS, 2)), 210))
    cross.extend([
        ("1e309", "2e309"), ("1e309", " 1e309 "), ("01", "1"),
        (str(MAX_INT + 1), str(MAX_INT + 2)), (str(MAX_INT + 1), str(MAX_INT + 1) + ".0"),
        (str(MAX_INT), str(MAX_INT + 1)), (str(MIN_INT), str(MIN_INT - 1)),
        (str(MIN_INT - 1), str(MIN_INT - 2)), (str(MIN_INT - 1), " " + str(MIN_INT - 1)),
        ([floating(math.nan)], [floating(math.nan)]),
    ])
    cases.extend(case("loose_eq", i, a, b) for i, (a, b) in enumerate(cross))
    cases.extend(case(fn, i, v) for fn in ("array_filter", "array_values")
                 for i, v in enumerate([*ARRAYS, None, False, 0, "0", floating(1.2)]))
    cases.extend(case("loose_eq_self", i, v)
                 for i, v in enumerate([floating(math.nan), [floating(math.nan)], [[floating(math.nan)]]]))
    appends = [
        [], mapping(["key", 2]), mapping([-5, 1], [-10, 2]), mapping([MIN_INT, 1]),
        mapping([0, 1], [-5, 2]), mapping(["-5", 1], [4, 2], [-10, 3]),
        mapping([MAX_INT - 1, 1]), mapping([MAX_INT, 1]), mapping(["01", 1]),
        mapping([0, 1], [100, 0]), mapping([-100, 1], [-20, 0]),
    ]
    cases.extend(case("array_append", i, v, "first", "second") for i, v in enumerate(appends))
    cases.extend(case("filter_append", i, v, "result") for i, v in enumerate(appends))
    save("php_values", cases)


def sprintf():
    numbers = [None, True, False, 0, 64, -64, MAX_INT, MIN_INT, " 12abc", "-2.25",
               "2e3", "abc", "0", [], [False], mapping(["key", 0])]
    trims = ["%", "%0$s", "%00$d", "%d %d", "%Q", "%l", "%'","%.", "%...d", "%#d",
             "%3$d", "%2147483648$d", "%2147483648d", "%.2147483648f", "%llx"]
    cases = [case("sprintf", f"errors-{i}-{j}", fmt, *args)
             for i, fmt in enumerate(trims) for j, args in enumerate([[], [7], [7, 2]])]
    for i, spec in enumerate("bcdouxXseEfFgGhH"):
        inputs = numbers + [floating(v) for v in FLOATS if spec != "c"]
        for j, value in enumerate(inputs):
            fn = "sprintf_bytes" if spec == "c" else "sprintf"
            cases.append(case(fn, f"types-{i}-{j}", "%" + spec, value))
    for i, (spec, fmt) in enumerate(itertools.product("bcdouxXseEfFgGhH",
            ["08", "-08", "+08", " 08", "'_9", "'09", "0 9", "_", "+", ".0", ".2", "12.2", ".60", ".", "l"])):
        value = RNG.choice([0, 65, -12, floating(1.005), floating(-0.0), floating(math.nan), floating(math.inf)])
        cases.append(case("sprintf_bytes", f"flag-{i}", "%" + fmt + spec, value))
    dynamics = ["%*d", "%2$*d", "%2$*1$d", "%*2$d", "%.*f", "%.*2$f", "%3$*1$.*2$f",
                "%2$d %d %d", "%3$*d %d", "%2$*d %d", "%*% %d", "%1$% %d", "%4%",
                "%.*% %d", "%% %d %%", "%.*g", "%.*H", "%.*s", "%*.*f", "%*.*e"]
    for i, fmt in enumerate(dynamics):
        for j, a in enumerate([0, 1, 7, -1, -2, "3", floating(3.0), True, None, 2**31, []]):
            cases.append(case("sprintf", f"dynamic-{i}-{j}", fmt, a, 2, 65, 34))
    cases.extend(case("sprintf_bytes", f"bytes-{i}", fmt, arg) for i, (fmt, arg) in enumerate([
        ("%c", 255), ("%c", -1), ("%c", 256), ("%08c", 65), ("%.1s", "é"),
        ("%2s", "é"), ("%-4.2s", "éé"), ("%'.8.2s", "a\0b"),
    ]))
    rounding = [0.5, 1.5, 2.5, 3.5, 1.005, 0.285, 9.95, 99.95, 1.2345678901234567,
                0.0000999, 0.00009999, 999.9, -0.0, -1e-5, 1e-5, 1e15, 1e16, 1e17, 1e308, *FLOATS[:13]]
    for spec in "eEfFgGhH":
        cases.append(case("sprintf", f"bare-dot-{spec}", "%." + spec, floating(65.25)))
    for i in range(240):
        bits = RNG.getrandbits(64)
        value = struct.unpack(">d", bits.to_bytes(8, "big"))[0]
        spec = RNG.choice("eEfFgGhH")
        places = RNG.choice([0, 1, 2, 6, 14, 17, 53])
        cases.append(case("sprintf", f"random-float-{i}", f"%.{places}{spec}", floating(value)))
    for i, value in enumerate(rounding):
        for j, spec in enumerate("eEfFgGhH"):
            cases.append(case("sprintf", f"round-{i}-{j}", f"%.*{spec}",
                              RNG.choice([0, 1, 2, 3, 6, 14, 17, 50, 53, 54, 100, 400]), floating(value)))
    for i, value in enumerate([2.5, 3.5, 1.005, 9.999, 0.00125, -2.5]):
        for j, adj in enumerate([math.nextafter(value, -math.inf), value, math.nextafter(value, math.inf)]):
            for places in range(5):
                cases.append(case("sprintf", f"exp-tie-{i}-{j}-{places}", f"%.{places}e", floating(adj)))
    cases.append(case("sprintf", "general-midpoint-retains-zero", "%.3g", 1005))
    for name, fmt, args in [
        ("empty", "", []),
        ("literal", "a\0é🚩", []),
        ("positional", "%2$s %1$04d %%", [7, "café"]),
        ("strings", "%s/%s/%s", [None, False, [1]]),
        ("widths", "%3$*1$.*2$f", [7, 2, floating(1.005)]),
        ("missing", "ready %s %d", ["é"]),
        ("specifier", "ready %Q", [1]),
    ]:
        cases.append(case("printf", name, fmt, *args))
        cases.append(case("fprintf", name, fmt, *args))
        cases.append(case("vprintf", name, fmt, args))
    cases.extend([
        case("vprintf", "values-in-order", "%2$s %1$d", mapping(["two", 12], [0, "α"])),
        case("vprintf", "type-error", "%s", None),
        case("fprintf", "arbitrary-bytes", "%c%.1s", 255, "é"),
    ])
    save("php_sprintf", cases)


def json_encode():
    flags = [0, 1, 2, 4, 8, 15, 64, 128, 256, 1024, 15 | 128 | 1024, 64 | 128 | 256]
    inputs = [None, True, False, 0, MIN_INT, MAX_INT, "0", "", TEXT, *ARRAYS,
              *[floating(value) for value in FLOATS]]
    cases = [case("json_encode", f"{i}-{j}", v, f)
             for i, v in enumerate(inputs) for j, f in enumerate(flags)]
    for i in range(320):
        bits = RNG.getrandbits(64)
        value = struct.unpack(">d", bits.to_bytes(8, "big"))[0]
        cases.append(case("json_encode", f"random-float-{i}", floating(value), RNG.choice([0, 1024])))
    cases.extend(case("json_depth", n, n) for n in (0, 511, 512, 513))
    cases.extend([
        case("json_encode_with", "force-object", [[], [3]], 16 | 128, 2),
        case("json_encode_with", "numeric-strings", [" +001 ", "1.0", "1e999", "-0.0", "7×", "9223372036854775808"], 32 | 1024, 1),
        case("json_encode_with", "numeric-keys", {"t": "map", "v": [["01", "01"]]}, 32, 1),
        case("json_encode_with", "partial", [floating(math.inf), [floating(math.nan)]], 512 | (1 << 22), 1),
        case("json_encode_with", "recursive-partial", None, 512, 8),
        case("json_encode_with", "line-terminators", "é\u2028\u2029", 256 | 2048, 0),
        case("json_encode_with", "line-terminators-require-unicode", "é\u2028\u2029", 2048, 0),
        case("json_encode_with", "valid-utf8-flag", "é", (1 << 20) | (1 << 21), 0),
        case("json_encode_with", "negative-depth-scalar", 42, 0, -1),
        case("json_encode_with", "negative-depth-array", [], 1 << 22, -1),
        case("json_encode_with", "depth-error", [[1]], 1 << 22, 1),
        case("json_encode_with", "depth-wraps-to-zero", [], 1 << 22, 1 << 32),
        case("json_encode_with", "depth-wraps-to-one", [1], 0, 1 - (1 << 32)),
        case("json_encode_with", "depth-wraps-to-negative", [], 0, 1 << 31),
        case("json_encode_with", "depth-wrapped-partial", [1], 512 | (1 << 22), 1 << 32),
        case("json_encode_with", "no-throw-error", [floating(math.inf)], 0, 1),
        case("js_from", "string", "</script>'&\"é", 0, 512),
        case("js_from", "numeric-string", "1234", 32, 512),
        case("js_from", "list", ["</script>", True, None, floating(1.0)], 1024 | 128, 2),
        case("js_from", "empty-array", [], 0, 1),
        case("js_from", "empty-force-object", [], 16, 1),
        case("js_from_object", "empty", [], 0, 1),
        case("js_from_object", "properties", [["0", "é"], ["a", [3]]], 64, 2),
        case("js_from", "bool", False, 0, 0),
        case("js_from", "null", None, 0, 0),
        case("js_from", "number", floating(-0.0), 1024, 0),
        case("js_from", "depth-error", [[1]], 0, 1),
    ])
    for i, mask in enumerate([32, 32 | 1024, 16 | 32 | 128 | 1024, 0, 1024]):
        cases.append(case("json_encode", f"numeric-precision-{i}",
                          [" -0 ", "-0.0", "12e+3", "-1e-9999", "1e9999", "1e-7", "1.e-2", "1.0x",
                           "9007199254740993", "9007199254740993.0", "9223372036854775808",
                           floating(0.1 + 0.2), floating(1.2345678901234567), floating(1e17)], mask))
    for mask in [0, 256, 2048, 256 | 2048, 15 | 64 | 256 | 2048]:
        cases.append(case("json_encode", f"line-terminators-{mask}", mapping([TEXT, TEXT]), mask))

    for name, data in [
        ("valid", TEXT.encode()),
        ("valid-numeric", b"-1.2e3"),
        ("numeric-after-ignore", b"1\xff2"),
        ("isolated-continuations", bytes.fromhex("8081")),
        ("illegal-leads", bytes.fromhex("c080c180f5808080ff")),
        ("overlong", bytes.fromhex("e08080f0808080")),
        ("surrogate", bytes.fromhex("eda080")),
        ("too-large", bytes.fromhex("f4908080")),
        ("partial-at-eof", bytes.fromhex("61e282")),
        ("partial-before-ascii", bytes.fromhex("61e2825a")),
        ("partial-before-valid", bytes.fromhex("e2e28080")),
        ("mixed", bytes.fromhex("61ff62c2a2ff3c2622272fe280a8")),
    ]:
        for mask in [0, 1 << 22, 512, 512 | (1 << 22), 1 << 20, 1 << 21,
                     (1 << 20) | (1 << 21), (1 << 21) | 256, (1 << 20) | 32 | 1024,
                     (1 << 21) | 15 | 64 | 256 | 2048]:
            cases.append(case("json_encode_bytes", f"{name}-{mask}", data.hex(), mask))
    save("php_json", cases)


if __name__ == "__main__":
    values()
    sprintf()
    json_encode()
