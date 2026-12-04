#!/usr/bin/env python3
"""Regenerate the seeded Laravel Str transformation cases."""

import json
from pathlib import Path
import random

ROOT = Path(__file__).resolve().parents[2]
rng = random.Random(2941)
cases = []


def add(function, args, suffix=None):
    cases.append({"id": f"{function}-{suffix or len(cases) + 1}", "fn": function, "args": args})


samples = [
    "", "camelCase", "HTMLParser", "getHTTPResponse", "___multiple___words--", "xéY",
    " foo\u00a0bar ", "XML ÉLAN HTTP2 a_B DÉJÀ", "ǆǄǅ ﬃßẞİıı", "ΟΣ ΟΣΑ AΣ2B",
    "a\u0301🧑\u200d💻🇧🇪", "a\x00TEST", "éLÈVE déjà", "\r\n\t A\u180eB",
    "XML_HTML-PARSER", "a\nZ", "Café de LA Gare: OU Une Étude— ET up-to-DATE",
    "and-or and words", "a Ｔｉｔｌｅ — or an A/B test", "\U00010d70\U00010d50",
]
for value in samples:
    for fn in ["camel", "kebab", "snake", "studly", "pascal", "numbers", "reverse", "squish", "apa", "initials", "ucwords"]:
        suffix = "pcre-garay" if fn == "ucwords" and value.startswith("\U00010d70") else None
        add(fn, [value], suffix)
    add("studly", [value, True])
    add("pascal", [value, True])
    add("initials", [value, True])
    add("convert_case", [value])
    for mode in range(8):
        add("convert_case", [value, mode])

for name, value in [("beria", "\U00016ea0\U00016ebb"), ("double-thorn", "ꟓ"), ("pharyngeal", "ʕⳘ")]:
    for mode in range(8):
        add("convert_case", [value, mode], f"{name}-{mode}")

for delim in ["::", "9", "$0", "$1", r"\0", r"\$", "${0}", "${1}x", "Σ", ""]:
    add("snake", ["aBÉCDeF", delim])

for separators in ["•-", "Éa", "a", "", "[]-/^", "\x00", "\u00a0"]:
    for value in ["aaab aaa", "élan•ßa-β", "éÉé α\u00a0β", "a\x00β /ǆ /ǅ"]:
        add("ucwords", [value, separators])

for fn in ["trim", "ltrim", "rtrim"]:
    for value in ["", "\r\n\t\0", "\u200b\u2065\u3164x\U000e0020\u034f", "\u2066 a \u2069",
                  "a\u200b\n", "\u2028\u180e\x0b x \x0c\u0085", "\u2800\ufeff\u200b",
                  "\u200ba\n\u200b", "ééï", "éù", "012hello345", "a.z", "xyz"]:
        add(fn, [value])
        for charlist in ["", "é", "0..9", "a..z", "z..a", "\0\r\n", "x...z"]:
            add(fn, [value, charlist])

for value, chars in [
    ("a   b", None), ("a---b______c", ["-", "_"]), ("abbb abab abb", "ab"),
    ("🦋🦋c🦋🦋", ["🦋"]), ("$0$00$000", "$0"), (r"\0\00", r"\0"),
    ("a", ""), ("a", ["", "a"]), ("a", ["a", ""]), ("a", []), ("....¹¹¹", [".", "¹"]),
]:
    add("deduplicate", [value] if chars is None else [value, chars])

for value in ["", "ab🦋céd", "a\u0301", "👨\u200d👩\u200d👧\u200d👦"]:
    for start in [-2**63, -12, -3, -1, 0, 1, 5, 12, 2**63 - 1]:
        for length in [-2**63, -12, -3, -1, 0, 1, 3, None]:
            add("mask", [value, "⭐!", start, length])
    add("mask", [value, "", 1, 5])

for fn in ["pad_both", "pad_left", "pad_right"]:
    for value, length, pad in [
        ("", 3, None), ("é🦋", 7, "🦋é"), ("🤷🏽", 3, "a\u0300"), ("a", 9, "🌞abc"),
        ("abc", -1, ""), ("abc", 9, ""), ("🌞", 1, ""), ("abc", 6, "🦋"), ("", 0, ""),
    ]:
        add(fn, [value, length] if pad is None else [value, length, pad])

for value in ["abc", "", "é🦋", " x\0 "]:
    for count in [-1, 0, 1, 2, 5]:
        add("repeat", [value, count])

for fn in ["replace_first", "replace_last", "replace_start", "replace_end"]:
    for term, replacement, subject in [
        ("", "b", "abc"), ("aa", "Z", "aaa"), ("é", "È", "éé"), ("\0", ".", "\0é🦋\0"),
        ("💻", "🦋", "💻🧑\u200d💻x"), ("missing", "X", "abc"), ("x", "", "xhello"),
        ("hel", "LOL", "hello"), ("a", "X", "a a"),
    ]:
        add(fn, [term, replacement, subject])

for term, replacement, subject in [
    ("ék", "$0", "ÉK éK eK"), ("k", "Q", "K k K"), ("s", "Q", "ſsS"),
    ("ÉS", "Q", "éſ És és"), ("ß", "ẞ", "Straße STRASSE Straẞe"),
    ("Σ", "z", "Σσς"), ("İ", "z", "Iıİi"), ("ǅ", "!", "Ǆǅǆ"),
    ("é", "x", "xÉé"), ("IΣ", "I", "iσ iς iΣ"), ("é", "", ""),
    ("\0k", "x", "a\0K\0K"), ("\U00010d50", "x", "\U00010d70"),
    (["a", "b"], ["b", "c"], "aba"), (["a", "b"], ["x"], "abcba"),
    (["", "é", "A"], ["x", "", "o", "!"], "Éé A aa"),
    (["é", "x"], "X", "é x É X"), ([], [], "x"),
]:
    for case_sensitive in [False, True]:
        suffix = "pcre-garay" if term == "\U00010d50" and not case_sensitive else None
        add("replace", [term, replacement, subject, case_sensitive], suffix)
        add("remove", [term, subject, case_sensitive], suffix)

for term, replacements, subject in [
    ("?", ["a", None, "c"], "? or ? or ? or ?"),
    ("?!", [], "?!?!!"), ("é", ["", "e"], "éé"), ("", ["a"], "hello"),
    ("🦋", ["⭐", "θ", "φ"], "🦋a🦋"), ("x", [None], ""), ("aa", ["z"], "aaa"),
]:
    add("replace_array", [term, replacements, subject])

for pairs, subject in [
    ([["a", "b"], ["aa", "a"], ["b", "c"]], "aaab"),
    ([["é", "É"], ["éé", "🔥"]], "ééé"), ([["", "zero"], [0, "none"]], "0abc"),
    ([["🦋", ""], ["👩", "!",], ["👩\u200d💻", "?"]], "👩\u200d💻👩🦋"),
    ([["foo", "a"], ["foo", "b"], [" ", ""]], "foo foo"),
]:
    add("swap", [{"t": "map", "v": pairs}, subject])

for value in ["", "-", "'", "''", "-a-", "'a'", "--a--", "a -- b", "a -", "- -",
              "été déjà", "élan", "a\0b", "éé ñ東京", "123dog a2 Z4", "e\u0301lan", "---"]:
    for charlist in [None, "", "0..9", "-", "'", "é", "\0", "é-'", "z..a"]:
        add("word_count", [value] if charlist is None else [value, charlist])

for value in ["", " A ", "A A A", "a\tb\nc", "猫 yes 犬", "ab||cd", "cat\n猫\ndog", "   ",
              "a\u00a0longword", "a\0\0b", "\x1a🦋c", "emoji 👩\u200d💻work", "a very " + "x" * 100]:
    add("word_wrap", [value])
    for width in [-1, 0, 1, 2, 4, 8]:
        for line_break, cut in [("|", False), ("||", False), ("\n", False), ("||", True), ("", True)]:
            add("word_wrap", [value, width, line_break, cut])

for value in ["", "easy 123", "déjà σσς iıii", "北京 東京", "北魏", "Україна Ё", "Αθήνα",
              "Ærøskøbing åø", "مرحبا", "🇪🇺🦋", "흐음", "ǅeǆlem",
              "\u200b“hi”!\u202f— «tu»", "e\u0301", "\u0301\u0378",
              "a\0\x7fb\x0b\x0c\r\x0c", "a\u200eb\x13", "%01abc",
              "\u2066a%0%011\u2069", "a\u2028b\u2029c", "x\u10ff",
              "x\U0010ffff", "x\u034f", "ꙮ", "㌀①ǖ"]:
    add("transliterate", [value])
    for unknown in [None, "", "<?>"]:
        add("transliterate", [value, unknown])

# Direct ICU-stage outputs are stable for these inputs between ICU 72 and 76.
# They stand in for the host's ICU callback and leave PHP Str::transliterate as the final oracle.
for value, cleaned, direct_icu in [
    ("é", "é", "e"), ("vöku 🦋", "vöku 🦋", "voku 🦋"), ("② ﬁ", "② ﬁ", "2 fi"),
    ("北京", "北京", "bei jing"), ("“北京”", '"北京"', '"bei jing"'),
    ("e\u0301", "e\u0301", "e"), ("—\u00a0", None, None), ("ascii", None, None),
    ("Ⅲ", "Ⅲ", "III"),
]:
    add("transliterate_strict", [value, "?", cleaned, direct_icu])

for value in ["", "é", "🦋", "a", "ab", "abc", "ab\0c", "x\n", "all ASCII"]:
    add("to_base64", [value])
for value in ["", "=", "===", "Y", "YQ", "YQ=", "YQ==", "YQ===", "YQ==x", "Y=Q=", "YQ = =",
              "YWJj=", "YWJj\x0b", "YWJj\x0c", "YWJj\r", "-_8", "AA==", "YR==", "/wA=", "éYQ"]:
    add("from_base64", [value])
    add("from_base64", [value, True])

alphabet = ["a", "b", "z", " ", " ", "é", "\u00a0", "🧑", "\n", "|", "\0", "\t"]
for _ in range(250):
    value = "".join(rng.choices(alphabet, k=rng.randrange(1, 30)))
    add("word_wrap", [value, rng.randrange(-2, 8), rng.choice(["\n", "|", "||", "→", "\0", "é"]), rng.choice([False, True])])

add("flush_cache", [])

for function in ["append", "prepend"]:
    add(function, ["猫"])
    add(function, ["chat", "🐈", 12, 1.5, True, False, None, " fin"])
    add(function, ["x", "a", "", "b"])
    add(function, ["", [4], ".", {"t": "float", "v": "-0"}])

(ROOT / "conformance/cases/str_transform.json").write_text(
    json.dumps({"cases": cases}, indent=2, ensure_ascii=False) + "\n", encoding="utf-8"
)
