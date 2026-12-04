#!/usr/bin/env python3
"""Regenerate the deterministic PHP string function cases."""

from collections import Counter
from html.entities import html5
import json
from pathlib import Path
from random import Random

OUTPUT = Path(__file__).resolve().parents[1] / "cases/php_strings.json"
RNG = Random(2941)
CASES = []
COUNTS = Counter()


def add(function, *args, name=None):
    COUNTS[function] += 1
    identifier = name or f"{function}-{COUNTS[function]:03}"
    CASES.append(dict(id=identifier, fn=function, args=args))


def php_map(*pairs):
    return {"t": "map", "v": pairs}


def sample(alphabet, size):
    return "".join(RNG.choices(alphabet, k=RNG.randrange(size)))


texts = ["", "a", "abc", "é", "猫犬🐈‍⬛", "a\0b", "Line\r\nline\n\rlast\r\r\n",
         "e\u0301", "😀🫨🛜🇧🇪", "\ufeff\x00\x7f\U0010ffff"]
for text in texts:
    for fn in ["strrev", "strlen", "mb_strlen", "mb_strwidth", "bin2hex", "crc32", "base64_encode"]:
        add(fn, text)
    for count in [-1, 0, 1, 5]:
        add("str_repeat", text, count)
    for length in [-1, 0, 1, 2, 7]:
        add("mb_str_split", text, length)
    for xhtml in [True, False]:
        add("nl2br", text, xhtml)
    for fn in ["addslashes", "stripslashes", "quotemeta", "urlencode", "rawurlencode"]:
        add(fn, text)

for value in [False, True, None, 123, 123.45, [{"t": "int", "v": "9223372036854775807"}]]:
    add("strlen", value)
    add("e", value)
add("e", "'<é>&amp;", False)
add("e", "'<é>&amp;", True)
add("mb_str_split", "abc", 2147483647)

for fn in ["substr", "mb_substr", "mb_strimwidth"]:
    for _ in range(70):
        text = RNG.choice(texts)
        start = RNG.choice([-9223372036854775808, -8, -3, -1, 0, 1, 3, 5, 6, 9, 9223372036854775807])
        length = RNG.choice([-8, -3, -1, 0, 1, 3, 5, 6, 9, 9223372036854775807])
        if fn == "mb_strimwidth":
            add(fn, text, start, length, RNG.choice(["", "…", "猫e", "!!!"]))
        else:
            add(fn, text, start, RNG.choice([length, None]))

for fn in ["str_pad", "mb_str_pad"]:
    for text in ["", "a", "é", "猫z"]:
        add(fn, text, 5)
    for _ in range(70):
        add(fn, RNG.choice(texts), RNG.randrange(-3, 14), RNG.choice(["", "!", "ab", "é猫", "😀", "\0é"]), RNG.choice([0, 1, 2, 99]))

for text in ["", "abc", "猫犬a", "e\u0301", "🇧🇪", "\x00猫", "👩‍💻"]:
    for start in [-2, 0, 1]:
        for width in [-2, -1, 0, 1, 2, 3, 5]:
            add("mb_strimwidth", text, start, width, RNG.choice(["", ".", "猫e"]))
add("mb_substr", "abc", 0, -9223372036854775808, name="mb-substr-minimum-length")
# Each range expands from width 1 in PHP 8.4 to width 2 in PHP 8.5.
for code in [0x16FF2, 0x187F8, 0x18D09, 0x18D80, 0x1F6D8, 0x1FA8A,
             0x1FA8E, 0x1FAC8, 0x1FACD, 0x1FAEA, 0x1FAEF]:
    add("mb_strwidth", "é" + chr(code) + "猫", name=f"mb-strwidth-{code:x}")
add("mb_strimwidth", "\U0001FAEFabc", 0, 3, "!", name="mb-strimwidth-php85-width")


for text, width, line_break, cut in [
    ("abc", 0, "", False), ("", 0, "", True), ("abc", 0, "|", True),
    ("abc", -1, "|", True), ("abc", -1, "|", False), (" a", 1, "|", True),
    ("猫abcé", 2, "<br>", True), ("aa\tbb\rcc\ndd", 3, "\n", True),
    ("first / second / third", 4, " / ", False),
]:
    add("wordwrap", text, width, line_break, cut)
for _ in range(125):
    add("wordwrap", sample("ab  c\n|é猫", 30), RNG.randrange(-1, 10), RNG.choice(["\n", "|", "a", "||", "é", " a"]), RNG.choice([True, False]))
add("wordwrap", "a" * 75 + " unit")

html = [
    "", "'\"<&> éΩ¥👋 \0 \x01 \x0c \x7f \u0080 \ufdd0 \ufffe",
    "&amp; &AMP; &apos; &quot; &QUOT; &unknown; &amp;amp; &lt without semicolon",
    "&#0; &#1; &#9; &#10; &#11; &#12; &#13; &#39; &#039; &#00038; &#X27; &#x1F600;",
    "&#xD800; &#xFFFE; &#xFDD0; &#x1FFFE; &#x10FFFF; &#x110000; &#x80; &#127;",
    "&; &&copy; \u226a\u20d2 <\u20d2 >\u20d2 fj ∩\ufe00 &nLt; &nvlt; &fjlig; &caps;",
    "&#-38; &#x; &#; &#00000000000000000000000000000039; &copy; &period; &hyphen;",
    "&NonBreakingSpace;&NoBreak;&NewLine;&Tab;&notinva;&Nonexistent;&eacute;&AElig;",
]
for fn in ["htmlspecialchars", "htmlspecialchars_decode", "html_entity_decode", "htmlentities"]:
    for text in html:
        add(fn, text)
        for document in [0, 16, 32, 48]:
            for quote_flags, double_encode in [(0, False), (2, True), (3, False), (3 | 8 | 128, True)]:
                flags = document | quote_flags
                add(fn, text, flags, "UTF-8", double_encode) if fn in ["htmlspecialchars", "htmlentities"] else add(fn, text, flags)

# Group all named aliases so the fixtures cover both canonical and alternate spellings.
names = ["&" + name for name in sorted(html5) if name.endswith(";")]
for start in range(0, len(names), 120):
    entities = "|".join(names[start:start + 120])
    add("html_entity_decode", entities, 51)
    add("htmlspecialchars", entities, 51, "UTF-8", False)

# Numeric references use different validity rules from literal characters.
for document, flags in [("html401", 0), ("xml1", 16), ("xhtml", 32), ("html5", 48)]:
    for label, text in [
        ("controls", "&#0; &#1; &#9; &#10; &#12; &#13; &#31; &#127; &#128; &#159; &#160;"),
        ("noncharacters", "&#xFDD0; &#xFDEF; &#xFFFD; &#xFFFE; &#xFFFF; &#x1FFFF; &#x10FFFF;"),
        ("surrogates", "&#xD7FF; &#xD800; &#xDBFF; &#xDC00; &#xDFFF; &#xE000;"),
        ("out-of-range", "&#1114112; &#x110000; &#9999999999;"),
    ]:
        add("htmlspecialchars", text, flags | 3 | 128, "UTF-8", False,
            name=f"htmlspecialchars-disallowed-{document}-{label}")

for text in [
    "<B a=\"x>y\">ok</B>", "<br/>hi<br />", "<p\0>x</p>", "before< after>after",
    "<p hi <p>text>done", "<p<q>x>y", "<<<p>>>x", "a<!-- <> -->b",
    "a<!DOCTYPE html>b", "a<!DOCTYPE p>b", 'a<?php echo ">"; ?>b', 'a<?xml version="1.0"?>b',
    "a< >b", "a<>b", "a</ b>c", "a<\t>b", "a<\0b>c", "<p\np>t</p>", "A<p/B>C",
    "A</p/>C", "A</p name>C", "a\x00 <p unclosed", "a<!-->z", "a<![CDATA[>]]>b",
    '<p attr="a< b>c">ok', '<p <q attr="a<b>c"> end>', "<>x</><1>x</1>",
    "a < b > c", "abc<", "<! DOCTYPE html>text", "é<É>猫</É>",
]:
    for allow in [None, "<b><p><br>", ["p", "<B>", "BR", "b", "É", None, True]]:
        add("strip_tags", text, allow)
for allow in ["p", "<p>", "<P>", "x<p>z", "<p >", "<p/>", ["p\0"], ["<p>"], [" p "],
              ["<p><b>"], ["p>"], ["<p"], "<x>\0<p>"]:
    add("strip_tags", "<p>text</p><b>B</b>", allow)

for _ in range(110):
    pieces = ["<", ">", "?", "'", '"', "=", "!", "[", "]", "/", "-", "x", " ", "p", "q",
              "DOCTYPE", "xml", "é", "\0", " text ", " b ", "(", ")", "<p", "<!--", "-->"]
    text = sample(pieces, 24)
    add("strip_tags", text, RNG.choice([None, ["p", "q", "x", "<>"], "<p><q><!>"]))

for fn in ["trim", "ltrim", "rtrim"]:
    for text in texts[:9]:
        add(fn, " \t\x0b\0" + text + "\0 \r\n")
    for mask in ["a..c", "", "a...c", "a..", "..a", "b..a", "a..c..e", "é", "\0",
                 "0..9a..z", ".ab", "a.b", "猫"]:
        for text in ["", "a.b.c..z.cba.", "a\0\x00\0a", "éàé", "èî猫", "abcxyz9"]:
            add(fn, text, mask)

for text in [
    "-abc", "abc-", "---", "'abc", "abc'", "a--b", "λaλb", "-x- -a-b-", "''hi''", "--", "-",
    "a - ' -- '' b", " a- ", " a-", "a- ", " a' ", "x2z", "1-2", "é猫🐈", "\0hey\0", "", "a_b",
]:
    for mask in [None, "0..9", "-'", "é", "_", "\0"]:
        add("str_word_count", text, mask)

for text, pairs in [
    ("abcabc", php_map(("a", "x"), ("ab", "a"), ("abc", "ab"))),
    ("01 +1 10 -1", php_map((1, "X"), ("01", "Y"), (-1, 9))),
    ("猫犬猫", php_map(("猫", "犬"), ("猫犬", "😀"), ("犬", "猫"), ("", "empty"))),
    ("aABxyxyz", php_map(("a", None), ("A", False), ("B", True), ("xy", [1]), ("xyz", 1.25))),
    ("abc", []),
]:
    add("strtr", text, pairs)

for fn in ["str_replace", "str_ireplace"]:
    for args in [
        ("a", "X", "AAAaaa"), ("aé", "!", "Aé aé AÉ"), ("", "ignored", "abc"),
        (["ab", "a"], ["a", "b"], "abab"), (["a", "b", "c"], ["x"], "abcabc"),
        (["a", "", "c"], "abc", "ac"), ("a", ["b"], "a"), ([], [], [None, False, [1]]),
        ("x", "y", php_map(("p", [1]), (-1, "xxx"), ("01", "x"))),
        (["a"], ["B"], php_map(("k", ["a"]), ("b", False), ("c", 123), ("d", "abr"))),
        (php_map(("a", True), ("b", None)), php_map(("b", False)), "a1"),
        (None, None, "a"), (["a"], "z", None), (["a"], "z", 123), ("猫", "犬", "猫犬猫"),
        (["é", "😀"], ["!", ""], ["Éé", "😀😀", 3, ""]),
    ]:
        add(fn, *args)
    for _ in range(35):
        search = [sample("aBbç猫", 4) for _ in range(RNG.randrange(6))]
        replacements = [sample("aBç", 5) for _ in range(RNG.randrange(6))]
        add(fn, search, replacements if RNG.choice([True, False]) else "a", sample("aAbBçÇ猫", 30))

for text in ["\\", "\\x\\0\\\0\\é\\", "\\'\\\"\\\\", "\\# .+*?[^]$() /|{}=-", "é\0a'\"\\"]:
    for fn in ["addslashes", "stripslashes", "quotemeta"]:
        add(fn, text)
for text in ["%FF%2b+%GG", "+%20%2F%7e%C3%A9", "%", "%F", "%0x", "%004", "猫+é", "%25%32%30", "%u1234", "", "a%00\0"]:
    add("urldecode", text)
    add("rawurldecode", text)
for text in ["", "Zg==", "Zg", "Zg=", "Z", "Z=", "====", "Zg===", "Zm=8", "Zm8= \n",
             "Zg\x0bz", "Zg\x0c==", "Zh==", "Zg==d", "Zg= =", "Zg=A", "A!A", "Zg\r\n\t==",
             "Zg\x00==", "/wA=", "YQBi", "bV8t", "8J+YgA==", "Z~g_", "éZg=="]:
    for strict in [False, True]:
        add("base64_decode", text, strict)
for _ in range(65):
    text = sample("ABCDefgh012+/= \t\v\r\nä!儿", 43)
    add("base64_decode", text, False)
    add("base64_decode", text, True)

queries = [
    [], [False, True, None, [], php_map(("nested", []), ("leaf", None)), "a b~", "a+b"],
    [123.456, -0.5, 1.234567890123456, 1e17, 1e-8, {"t": "float", "v": "-0"}, {"t": "float", "v": "INF"}],
    php_map((0, False), (-2, 2), ("01", 3), ("nested", php_map((2, 1), (0, 2), ("a b", [1, None, True])))),
    php_map(("", ""), ("é?[]", php_map(("", ["é"]), ("01", "\0+~"), (-1, "！"))), ("-0", "retained")),
    php_map(("4", 1), (4, 2), ("01", 3), ("012", 4), ("-2", 5), ("-02", 6), ("+2", 7)),
]
for query in queries:
    add("http_build_query", query)
    for prefix, separator, mode in [("N", "&", 1), ("a é~\0", " | ", 2), ("", "", 2), ("x", None, 2), ("", "~", 999)]:
        add("http_build_query", query, prefix, separator, mode)

for separator in ["", ",", "x", "猫", "::"]:
    for text in ["", "x", "a,b,c", ",a,,b,", "::a::::b::", "猫a猫b猫", "xx"]:
        for limit in [-5, -1, 0, 1, 2, 4, 9223372036854775807, -9223372036854775808]:
            add("explode", separator, text, limit)
for parts in [[], ["a", "b", ""], [None, False, True, 12, 1.234567890123456, [1]],
              php_map(("m", "é"), (2, "猫"), ("n", 4), (-2, False))]:
    for separator in ["", ",", "\0", "🐈"]:
        add("implode", separator, parts)

for invalid_array in [None, False, 2, 1.25, ""]:
    add("http_build_query", invalid_array)
    add("implode", ",", invalid_array)
    add("strtr", "abc", invalid_array)

OUTPUT.write_text(
    '{"cases": [\n' + ",\n".join("  " + json.dumps(case, ensure_ascii=False) for case in CASES) + "\n]}\n",
    encoding="utf-8",
)
print(f"{len(CASES)} cases across {len(COUNTS)} functions")
