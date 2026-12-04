#!/usr/bin/env python3
"""Regenerate the Str search inputs and the URL literals from Laravel 13.39.0 (MIT)."""

import json
from pathlib import Path
import random

ROOT = Path(__file__).resolve().parents[2]
CASES = []


def add(function, *args, name=None):
    CASES.append({
        "id": f"{function}-{name or len(CASES)}",
        "fn": function,
        "args": args,
    })


def tagged_map(*pairs):
    return {"t": "map", "v": pairs}


def generate_cases():
    spans = [
        ("あaあa", "あa"), ("aaaaa", "aa"), ("a\0a\0a", "\0"), ("🙂", "🙂"),
        ("abc", ""), ("", "b"), ("", ""), ("no match", "x"), ("e\u0301", "é"),
        ("a\nb\n", "\n"), ("Résumé", "é"), ("same same same", "same"),
    ]
    for function in ("after", "after_last", "before", "before_last",
                     "chop_start", "chop_end", "finish", "start"):
        for text, needle in spans:
            add(function, text, needle)
    for function in ("between", "between_first"):
        for args in [
            ("a<b>c<dé>f", "<", ">"), ("été<fin", "<", ">"), ("début>fin", "<", ">"),
            ("été", "", ">"), ("été", "<", ""), ("[a]b]", "[", "]"),
            ("xxxy", "x", "x"), ("abc", "[", "]"), ("🙂été🙂", "🙂", "🙂"),
            (">abc<", "<", ">"), ("", "x", "x"),
        ]:
            add(function, *args)
    for function in ("chop_start", "chop_end"):
        for needles in [["", "α", "αβ"], ["αβ", "α"], ["β", "αβ"], [], [""]]:
            add(function, "αβ", needles)
    for value, cap in [("xaaa", "aa"), ("x\n\n\n", "\n"), ("x\nA\nA\n", "A\n"),
                       ("xaaa\naaa\n", "a\n"), ("ababababab", "abab"), ("", "é")]:
        add("finish", value, cap)
        add("start", value, cap)

    for function in ("contains", "doesnt_contain", "starts_with", "ends_with",
                     "doesnt_start_with", "doesnt_end_with", "contains_all"):
        for text, needle in spans + [
            ("Straße", "STRASSE"), ("İstanbul", "i\u0307"), ("ΟΣ", "Σ"),
            ("ΟΣ", "ος"), ("ẞ", "ß"), ("K", "k"), ("Σ", "ς"), ("0", "0"),
        ]:
            args = [text, [needle] if function == "contains_all" else needle]
            add(function, *args)
            if function in ("contains", "doesnt_contain", "contains_all"):
                add(function, *args, True)
        for needles in [[], [""], ["él", ""], ["É", "ÉTÉ"], ["é", "été"], ["é", "étéx"], ["x", "été"]]:
            add(function, "été", needles)
            if function in ("contains", "doesnt_contain", "contains_all"):
                add(function, "été", needles, True)

    samples = ["", "a", "é", "a🙂café", "e\u0301", "a\0b", "abc", "👩‍👩‍👧‍👦", "中é中é", "aaaaa"]
    rng = random.Random(2941)
    for text in samples:
        add("length", text)
        for encoding in ("8bit", "UTF8", "binary", "ISO-8859-1", "US-ASCII"):
            add("length", text, encoding)
        for index in (-10, -3, -1, 0, 1, 2, 4, 10):
            add("char_at", text, index)
            add("take", text, index)
            add("substr", text, index)
        for _ in range(12):
            start = rng.randint(-10, 10)
            count = rng.choice([None, 0, -1, 1, rng.randint(-10, 10)])
            add("substr", text, start, count)
            add("substr_replace", text, "ø", start, count)
            if text or count != 0:
                needle = rng.choice(samples + ["中", "🙂", "aa", "a", "café"])
                add("position", text, needle, start)
                add("substr_count", text, needle, start, count)
        for encoding in ("UTF8", "8Bit", "latin1", "ANSI_X3.4-1968", "7bit"):
            add("position", text, "é", 0, encoding)
            add("position", text, "ø", -1, encoding)
            add("substr_encoded", text, 1, 1, encoding)
            add("substr_encoded", text, -2, -1, encoding)
    for encoding in (
        "UTF-16", "UTF-16BE", "UTF-16LE", "UTF-32", "UTF-32BE", "UTF-32LE",
        "UCS-2", "UCS-2BE", "UCS-2LE", "UCS-4", "UCS-4BE", "UCS-4LE",
        "Windows-1252", "IBM866", "KOI8U", "ISO-8859-3", "ISO-8859-7", "ArmSCII8",
    ):
        for text in ("abc", "\x00A\x00B", "ؠܑAB", "𐐀🙂", "¥®"):
            add("length", text, encoding)
            for needle, offset in [("", -2), (text, 0), ("¥", -1), ("®", 0)]:
                add("position", text, needle, offset, encoding)
            for start, count in [(0, None), (0, 1), (0, -1), (1, None), (-1, 1)]:
                add("substr_encoded", text, start, count, encoding)
    add("length", "abc", "invalid-encoding")
    add("position", "abc", "a", 0, "invalid-encoding")
    add("substr_encoded", "abc", 0, None, "invalid-encoding")
    for fn in ("position", "substr_count"):
        for args in [("", ""), ("é", ""), ("abc", "", 3), ("abc", "", -3), ("ab", "a", -3),
                     ("ééé", "é", 1), ("é.", "é", -2), ("abcabc", "abc"), ("aa", "a", 0, "ASCII")]:
            if fn == "substr_count" and isinstance(args[-1], str) and len(args) == 4:
                continue
            add(fn, *args)
    for offset in (-4, -3, -2, -1, 0, 1, 3, 4):
        for count in (None, -4, -3, -2, -1, 0, 1, 2, 3, 4):
            add("substr_count", "éé", "é", offset, count)

    for args in [
        ("café", "X"), ("é🙂x", "X", -1, -3), ("é🙂x", "X", -3, 0),
        (["été", "🙂z"], "X", 1, 1), (["été", "🙂z"], [], 0),
        (["été", "🙂z", "z"], ["€"], [-2], [1, 2]), ("abc", ["X", "Y"], 1), ("abc", [], 1),
        (tagged_map(["x", "éx"], [7, "🙂z"]), ["Y", "X"], tagged_map([7, -1], [1, 1]), [None, 0]),
        ("abc", "X", [1]), ("abc", "X", 1, [1]),
    ]:
        add("substr_replace", *args)

    for fn in ("wrap", "unwrap"):
        for args in [
            ("🙂", "'"), ("é", ""), ("", "α"), ("", "α", "β"), ("[x", "[", "]"),
            ("x]", "[", "]"), ("[[x]]", "[", "]"), ("aa", "a", "a"), ("abc", "ab", "bc"),
            ("a", "a"), ("😊z😊", "😊", ""), ("😊z😊", "😊", None),
        ]:
            add(fn, *args)
    for haystack, needle in [
        (" ​ Z CAFÉ  quiche  ", "café"), ("x\nCAFÉ y", "café"),
        ("xCAFÉ y\n", "café"), ("x\nCAFÉ y", "\ncafé"), ("aaa", "aa"),
        (" \t A 🙂 z ", ""), ("é", "z"), ("Kelvin", "kelvin"),
        ("te\0st", "\0"), ("te\x0cst", "st"), ("xx İ", "i"),
        ("xx ß y", "SS"), ("éΣςz", "σ"), ("", ""), ("x\r\n", "\r"),
        ("<x/y> a#b", "#"), ("xxxx €🍎中文", "🍎"),
    ]:
        add("excerpt", haystack, needle)
        for radius in (-3, -1, 0, 1, 2, 4, 30):
            add("excerpt", haystack, needle, tagged_map(["radius", radius], ["omission", "…"]))
    for radius in (-1.9, -0.5, 0.5, 1.5, 2.9):
        add("excerpt", "aéé🙂HERE y☺é", "here", tagged_map(["radius", radius], ["omission", "…"]))
    for pattern, text in [
        ("", ""), ("", "\n"), ("*", "é\n\0"), ("*.txt", "foo\nbar.txt"), ("a*b*c", "abc"),
        ("a*a*a*b", "aaaaabc"), ("abc", "abc\n"), ("a?b", "acb"), ("[ab]", "a"),
        ("a\\*b", "a\\anythingb"), ("a\\*b", "a*b"), ("a.#*?", "a.#?"),
        ("a**z", "az"), ("a\0*z", "a\0 9z"), ("Σ*", "ς!"), ("İ", "i\u0307"),
        ("K*", "kelvin"), ("ſ*", "sun"), ("ß*", "SS"), ("ẞ*", "ß"),
        ("é", "e\u0301"), ("Ᲊ*", "ᲊ"), ("𐐀*", "𐐨"), ([], "x"), (["", "x*"], "xy"),
    ]:
        add("is", pattern, text)
        add("is", pattern, text, True)

    for character in map(chr, range(0, 128)):
        add("is_ascii", character)
    for text in ("", "あ", "é", "a🙂b", "\x80", "\u00a0"):
        add("is_ascii", text)
    for value in [
        "", " ", "null", "true", "false", "0", "-0", "1e9999", "-1E-99999", "123456789" * 50,
        "01", "+1", "-01", "1.", ".1", "1e", "1e+-1", "NaN", "INF", "null\x0b", "null\x0c",
        "null\0", "\ufeffnull", "\u00a0null", " null\r\n\t", "null true",
        "[]", "{}", "[0,2.4e-2,true]", "[1,]", "[,1]", "{\"a\":1,\"a\":2}", "{\"a\":1,}",
        "{42:0}", "{\"\\u0000\":0}", '"\\u0000"', '"\\uD83D\\ude42"', '"\\ud83d"',
        '"\\ude42"', '"\\ud83d\\ud83d"', '"\\ud83d\\n"', '"\\x01"', '"\\u001"',
        '"\\u002g"', '"\\uFFFE"', '"\\uFFFF"', '"\\n\\r\\t\\b\\f\\/\\\\"', '"🙂"', '"\x1f"', '"\0"',
    ]:
        add("is_json", value)
    for depth in (127, 128, 510, 511, 512, 513):
        add("is_json", "[" * depth + "0" + "]" * depth)
        add("is_json", "[" * depth + "]" * depth)
        add("is_json", '{"a":' * depth + "null" + "}" * depth)

    for url in [
        "https://example.com", "HTTPS://example.COM./a#b", "https://localhost",
        "https://例子.中国/パス?x=夏", "https://δοκιμή.ελ/path", "http://例子", "http://☃.example",
        "http://example.☃", "http://e\u0301.test/a\u0301", "http://e\u0301.test/é",
        "http://[::1]:8080/x", "http://[::ffff:192.0.2.1]", "http://[::ffff:192.0.02.1]",
        "http://[fe80::a%25en0]", "http://[a:b:c:d:e:f:1:2]", "http://[a:b:c:d:e:f:1]",
        "http://999.1000.000.1:80000", "http://user:pass@example.com", "http://user:@example.com",
        "http://:pass@example.com", "http://%40:%20@example.com", "http://a%20b.com",
        "https://x/a%20b?q[]=val#hash", "http://x/%ZZ", "http://x/a[2]", "http://x/#a[2]",
        "http://x/a\\b", "http://x/😃", "http://x\n", "http://x\r\n", " http://x",
        "http://x:", "http://x:0000", "http://x:∞", "http://x?", "http://x/#",
        "http://x//y", "http://x/ a", "http://x/#x#y", "ftp://server", "file:///etc",
        "file://host/a", "data://host", "mailto://user@example.com", "mailto:user@example.com",
        "coap+tcp://x", "coaptcp://x", "iris.beep://x", "irisXbeep://x", "z39.50r://x",
        "dev://x", "custom://localhost", "http:///x", "", "x", "://x",
        "https://a.xn--a", "https://a.xn--", "https://a..a", "https://a._a",
        "http://a.１２３", "http://ª.é", "http://foo_bar.test",
    ]:
        add("is_url", url)
    for url, protocols in [
        ("https://x", []), ("HTTP://x", ["http"]), ("https://x", ["http", "sftp"]),
        ("DEV://x", ["dev"]), ("dev://x", [""]), ("://x", [""]), ("dev://x", ["d.v"]),
        ("dev+https://x", ["dev+https"]), ("dev+https://x", [r"dev\+https"]), ("https://x", ["https?"]),
        ("x~y://host", [r"x\~y"]), ("x~y://host", ["x~y"]), ("http://x", ["("]),
        ("http://x", ["http # comment"]), ("http://x", ["http # comment\n"]),
    ]:
        add("is_url", url, protocols)
    for version in "0123456789abcdef":
        for variant in "0589abcf":
            canonical = f"00000000-0000-{version}000-{variant}000-000000000001"
            add("is_uuid", canonical)
            add("is_uuid", canonical, int(version, 16))
    for value in [
        "00000000-0000-0000-0000-000000000000", "FFFFFFFF-FFFF-FFFF-FFFF-FFFFFFFFFFFF",
        "urn:UUID:00000000-0000-4000-8000-000000000000", "{00000000-0000-4000-8000-000000000000}",
        "00000000000040008000000000000000", "{00000000}{0000-4000-8000-000000000000}",
        "00000000-0000-4000-8000-000000000000\n", "urn:uuid:ffffffffffffffffffffffffffffffff",
        "٠0000000-0000-4000-8000-000000000000", "00000000-0000-4000-8000-00000000000g", "",
    ]:
        add("is_uuid", value)
        for version in (0, "nil", "max", 4, "4", 9):
            add("is_uuid", value, version)
    for value in [
        "", "01ARZ3NDEKTSV4RRFFQ69G5FAV", "01arz3ndektsv4rrffq69g5fav",
        "81ARZ3NDEKTSV4RRFFQ69G5FAV", "7ZZZZZZZZZZZZZZZZZZZZZZZZZ", "0" * 26,
        "01ARZ3NDEKTSV4RRFFQ69G5FAV\n", "00000000-0000-4000-8000-000000000000",
        "7" + "🤖" + "Z" * 21, "0" * 16, "0" * 22, "0" * 25, "0" * 27,
    ]:
        add("is_ulid", value)
    for symbol in "ILOUilou":
        add("is_ulid", "7" + symbol + "Z" * 24)
    for word in ("apple", "city", "child", "person", "élève", "", "API"):
        for count in (-2, -1, 0, 1, 2, 1000, [], [1], [1, 2]):
            add("counted", word, count)
    for callback in ("C", "", "C@", "@m", "@", "C@method", "C@m@n", "C@anonymous\0",
                     "C@anonymous\0/path@file@m", "C@anonymous", "C@anonymous\0@"):
        add("parse_callback", callback)
        add("parse_callback", callback, "default")


    # Laravel selects UTF mode for all three helpers. Check both established folds
    # and Unicode 16 additions with stable IDs for the runtime-specific expectations.
    add("is", "é*ω", "É🙂Ω", True, name="utf-wildcard")
    add("is", "é*ω", "É🙂Ω", name="utf-wildcard-sensitive")
    add("excerpt", "a🙂Σz", "ς", name="utf-caseless")
    add("excerpt", "before ᲊ after", "Ᲊ", name="utf-new-caseless-pair")
    add("is_url", "ΔΟΚΙΜΉ://é.example/東京", ["δοκιμή"], name="utf-protocol-and-host")
    add("is_url", "https://Ᲊ.example", name="utf-new-letter")


def generate_url_patterns():
    path = ROOT / "conformance/php/vendor/illuminate/support/Str.php"
    fragment = path.read_text().split("public static function isUrl(", 1)[1]
    protocols = fragment.split("? '", 1)[1].split("'\n", 1)[0]
    pattern = fragment.split("$pattern = '~", 1)[1].split("~ixu';", 1)[0].replace(r"\'", "'")
    header = "# Generated from illuminate/support v13.39.0 Str.php (MIT).\n"
    directory = ROOT / "crates/core/src/str/search"
    (directory / "url_protocols.txt").write_text(header + protocols + "\n")
    attribution = "# Generated from Laravel v13.39.0 (MIT), based on Symfony UrlValidator 5.0.7 (MIT), © Fabien Potencier.\n"
    (directory / "url_pattern.txt").write_text(attribution + pattern + "\n")


if __name__ == "__main__":
    generate_cases()
    generate_url_patterns()
    output = ROOT / "conformance/cases/str_search.json"
    output.write_text(json.dumps({"cases": CASES}, ensure_ascii=False, indent=2) + "\n")
