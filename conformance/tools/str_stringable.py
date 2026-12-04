"""Regenerate seeded Laravel 13.39.0 Stringable and PHP split/scan inputs (MIT)."""

import json
import random
from pathlib import Path

rng = random.Random(4510)
cases = []


def add(identifier, function, *args):
    cases.append({"id": identifier, "fn": function, "args": args})


steps = [
    ["after", ":"], ["afterLast", ":"], ["append", "-", True, 12, None],
    ["ascii", "de"], ["before", "/"], ["beforeLast", "/"], ["between", "[", "]"],
    ["betweenFirst", "[", "]"], ["camel"], ["chopEnd", ["::", "-"]],
    ["chopStart", ["::", "-"]], ["convertCase"], ["counted", 3],
    ["deduplicate"], ["finish", "/"], ["headline"], ["initials", True],
    ["kebab"], ["lcfirst"], ["limit", 5, "!", True], ["lower"], ["ltrim"],
    ["mask", "⭐", 1, 2], ["newLine", 2], ["numbers"], ["padBoth", 8, "+"],
    ["padLeft", 8, "-"], ["padRight", 8, "-"], ["pascal", True],
    ["plural", 2, False], ["plural", 1, True], ["pluralPascal", 2],
    ["pluralStudly", 2], ["prepend", "#", 7, False], ["remove", ["a", "—"], False],
    ["repeat", 2], ["replace", "a", "x", False], ["replaceArray", "?", ["a", "b"]],
    ["replaceEnd", "-", "+"], ["replaceFirst", "a", "x"], ["replaceLast", "a", "x"],
    ["replaceMatches", "/[0-9]+/", "*", 1], ["replaceStart", "-", "+"],
    ["reverse"], ["rtrim"], ["singular"], ["slug", "_", "de", {"t": "map", "v": [["@", "at"]]}],
    ["snake", "."], ["squish"], ["start", "/"], ["stripTags", "<b>"],
    ["studly", True], ["substr", -4, 3], ["substrReplace", "x", 1, 1],
    ["swap", {"t": "map", "v": [["a", "x"], ["ö", "o"]]}], ["take", -4], ["title"], ["toBase64"],
    ["transliterate", "?"], ["trim"], ["trim", "a..z"], ["ucfirst"],
    ["ucwords", " —"], ["upper"], ["unwrap", "[", "]"], ["words", 2, "!"],
    ["wrap", "[", "]"], ["apa"],
]
subjects = [
    "", "0", "go", "  Foo Bar\t\nbaz ", "  Café @ Berlin  ", "Äpfel und Öl",
    "[foo:bar][:baz/qux]", "ßİÉΣ", "::BookShelf::", "children",
    "🦋 aé東京", "—éclair—", "a---ab---a", "<b>test</b>", "one / two / three",
    "a  [b] c  [d]  e", "a?b?", "005 +3.14 -8", "hello\u200b world",
]
# Base64 decode can generate arbitrary PHP byte strings. Exercise decodes on valid text separately.
for index, first in enumerate(steps):
    add(f"chain-each-{index:02d}", "chain", rng.choice(subjects), [first, ["append", "!"]])
for index in range(220):
    chain = rng.choices(steps, k=rng.randint(2, 6))
    add(f"chain-seeded-{index:03d}", "chain", rng.choice(subjects), chain)

add("chain-base64-roundtrip", "chain", "Café", [["toBase64"], ["fromBase64"], ["upper"]])
add("chain-replacements", "chain", "aba : z : c", [
    ["replace", ["a", "z"], ["x", "q"], True],
    ["replaceFirst", "x", "Y"], ["replaceLast", "x", "Z"],
    ["replaceStart", "Y", "A"], ["replaceEnd", "c", "C"], ["remove", " "],
])
add("chain-regex-replacement", "chain", "id:42 id:43", [
    ["replaceMatches", "/id:([0-9]+)/", "$1", 1],
    ["replaceArray", ":", ["/"]], ["prepend", "#", 7, ":"],
])
add("chain-wordwrap", "chain", "hello world", [["wordWrap", 4, "|", True], ["upper"]])
add("chain-markdown", "markdown_chain", "**bold**", [["append", " and *italic*"], ["markdown"], ["trim"]])
add("chain-inline-markdown", "markdown_chain", "_one_", [["inlineMarkdown"], ["append", "!"]])
add("chain-callbacks", "callback_chain", " egg ")
for name, chain in {
    "contains": [["trim"], ["contains", ["b", "G"], True]],
    "contains-all": [["squish"], ["containsAll", ["e", "g"]]],
    "is": [["trim"], ["is", "*gg"]],
    "length": [["upper"], ["trim"], ["length"]],
    "position": [["trim"], ["position", "g", 2]],
    "substr-count": [["trim"], ["substrCount", "g"]],
    "test": [["trim"], ["test", "/^eg+$/"]],
    "match": [["trim"], ["match", "/(g+)/"], ["upper"]],
    "match-all": [["trim"], ["matchAll", "/[eg]/"]],
    "ucsplit": [["studly"], ["ucsplit"]],
    "word-count": [["trim"], ["wordCount"]],
    "char-at": [["trim"], ["charAt", -1]],
    "parse-callback": [["trim"], ["parseCallback", "index"]],
    "excerpt": [["trim"], ["excerpt", "gg"]],
    "starts-with": [["trim"], ["startsWith", ["b", "e"]]],
    "ends-with": [["trim"], ["endsWith", ["b", "g"]]],
    "doesnt-contain": [["trim"], ["doesntContain", "a"]],
    "doesnt-end-with": [["trim"], ["doesntEndWith", "a"]],
    "doesnt-start-with": [["trim"], ["doesntStartWith", "a"]],
    "is-ascii": [["trim"], ["isAscii"]],
    "is-json": [["trim"], ["isJson"]],
    "is-url": [["trim"], ["isUrl"]],
    "is-uuid": [["trim"], ["isUuid"]],
    "is-ulid": [["trim"], ["isUlid"]],
    "empty": [["trim"], ["isEmpty"]],
    "not-empty": [["trim"], ["isNotEmpty"]],
    "exactly": [["trim"], ["exactly", "egg"]],
}.items():
    add(f"chain-terminal-{name}", "chain", " egg ", chain)

for index, value in enumerate([
    "", "0", "1", "on", " Off ", "yes", " no ", " TRUE ", "FaLsE", "00", "01",
    "1.0", "élan", "yes please", "YES\0", "\vyes\v", "\fyes\f",
    "\t1\r\n", "\u00a0yes", "\u200byes", "yEs", "Y",
]):
    add(f"boolean-{index:02d}", "to_boolean", value)
for index, value in enumerate([
    " -0xFF", "0b10", "-0B11", "01009", "1e3", "7.0", "99999999999999999999999999",
    "-99999999999999999999999999", "123_456", "--4", "-0", "1e9999", "0b", "0x", "\v42",
]):
    for base in [0, 2, 8, 10, 16, 36, 37, 4294967306]:
        add(f"integer-{index:02d}-{base}", "to_integer", value, base)
    add(f"float-{index:02d}", "to_float", value)

patterns = ["/,+/", "/(,)/", "/(-)|(,)(x)?/", "/()(?=.)/u", "//", "//u",
            "/(?=a)|a/", "/(?:|a)/", "/(?=(a))/u", "/[,;]+/u", "/\\s+/u",
            "/(🚄)/u", "/^|$/u", "/(*CRLF)(?:)/", "/(*UTF)/", "/a\\K/", "/z/"]
for index in range(240):
    pattern = rng.choice(patterns)
    subject = rng.choice(["", ",", "-,a,-", "a,,,b", "aa", "é;東京🚄z", "a\r\nb", "a\0b", "a  b"])
    add(f"preg-split-seeded-{index:03d}", "preg_split", pattern, subject,
        rng.choice([-5, -2, -1, 0, 1, 2, 3, 10]), rng.randrange(8))
for index, pattern in enumerate(["missing-delimiter", "/[/", "/x/Q", "/unterminated"]):
    add(f"preg-split-invalid-{index}", "preg_split", pattern, "text", 0, 0)
add("preg-split-unmatched-offset", "preg_split", "/(-)|(,)(x)?/", "-,a,-", -1, 6)
add("preg-split-bytes", "preg_split", "//", "é🔥", -1, 4)
add("preg-split-utf8", "preg_split", "//u", "é🔥", -1, 4)
add("preg-split-empty-retry", "preg_split", "/(?=a)|a/", "aa", -1, 4)
add("preg-split-nonempty-limit", "preg_split", "/(,)/", ",a,,b,c", 2, 7)
add("stringable-split-regex", "stringable_split", "é, a, b", "/, */u", 2, 4)
add("stringable-split-integer", "split_chars", "é東京都", 2)
add("stringable-explode-negative-limit", "explode", "a::b::é", "::", -1)

scan_cases = [
    ("", "%d"), ("", "%n%d"), ("x", "%d%d"), ("a", "b%d"), ("a", "a%d"),
    ("10 x", "%d%d%s"), ("123", "%*d"), ("", ""), ("abc", "abc"),
    ("a", "%2c"), ("a ", "%3c"), (" a", "%c"), ("foo bar", "%2s%n%s"),
    ("-3 +4 -3", "%u%o%x"), ("0x 0xg 0xA", "%x%s%s"), ("08 08", "%i%i"),
    ("0x1p2", "%f%s"), ("-Inf NaN", "%f%s"), ("1e+x", "%f%n%s"),
    ("1e", "%f%n%s"), ("+x", "%d%n%s"), ("-z", "%i%n%s"), (".x", "%f%n%s"),
    ("aBc99", "%[a-zA-Z]%d"), ("123", "%D"), ("1", "%hd"), ("1", "%ld"),
    ("1", "%Lf"), ("1", "%F"), ("1", "%g"), ("1", "%0d"), ("12 34", "%2$d %1$d"),
    ("12 34", "%2$d %d"), ("a", "%["), ("a", "%[]"), ("a", "%p"), ("a", "%"),
    ("a\0b", "%3c%n"), ("a", "%[^]"), ("a", "%*2$d"), ("a", "%3$d"),
    ("0", "%2$d"), ("0", "%256$d"), ("0", "%1$d %1$d"), ("a", "%0$d"),
    ("% 10", "%% %d"), ("", "%%"), ("   ", " "), ("", " %n"),
    ("", "%*n%d"), ("x", "%*n%d"), ("a", "%*s%d"), ("", "%*d"), ("x", "x %d"),
    ("é 😀", "%s %s"), ("0b11 0x10 012", "%i%s%i%i"), ("0xFF", "%2x%n%s"),
    ("0xFF", "%3x%n%s"), ("-0xFF", "%3x%n%s"), ("-0.0", "%f"),
    ("1e9999", "%f"), ("9" * 100, "%d%n%s"), ("0." + "4" * 100, "%f%n%s"),
    ("a123", "%[z-a]%d"), ("]ab", "%[]a]%c"), ("ab", "%[^z]%n"),
    ("abcde", "%[a-c-e]%n"), ("-ab", "%[a--]%n"), ("a", "%$d"),
    ("x\t  hi", "%c%c%n%s"), (" 12", "%2d%n"), ("a", "%hhd"),
    ("-18446744073709551615 18446744073709551616", "%u%u"),
    ("ffffffffffffffff 8000000000000000 fffffffffffffffff", "%x%x%x"),
]
for index, (subject, fmt) in enumerate(scan_cases):
    add(f"scan-edge-{index:02d}", "scan", subject, fmt)
for index in range(120):
    integer = str(rng.randint(-1000, 1000))
    decimal = rng.choice(["-0", "0.1245", "-0.34", "5E+22", "1.", "12e-8"])
    word = rng.choice(["abc", "hello", "jane", "éclair", "東京"])
    templates = [
        (f"{integer},{decimal},{word}", "%d,%f,%s%n"),
        (f"{integer} {word} {decimal}", "%2$d %3$s %1$f"),
        (f"ID={integer}; name={word}", "ID=%d; name=%s"),
        (f"{word}-{integer}", "%[^-]-%d"),
        (f"{word}:{integer}", "%*[^:]:%d"),
        (f"{word} {integer}", "%[a-z] %i"),
        (f"{word}/", "%[^/]/%d"),
        (f"  {decimal}  {word}", "%*f %s%n"),
    ]
    add(f"scan-seeded-{index:03d}", "scan", *rng.choice(templates))

output = Path(__file__).resolve().parents[1] / "cases" / "str_stringable.json"
output.write_text(json.dumps({"cases": cases}, indent=2, ensure_ascii=False) + "\n")
