#!/usr/bin/env python3
"""Regenerate str_pattern input cases.

CommonMark 0.31.2 examples: the CommonMark spec authors, CC BY-SA 4.0,
https://spec.commonmark.org/0.31.2/spec.json.
GFM examples: Yuki Izumi and cmark-gfm contributors, CC BY-SA 4.0,
https://github.com/github/cmark-gfm/blob/0.29.0.gfm.13/test/extensions.txt.
This generator adapts their Markdown inputs to the repository's case format.
"""
import argparse
import json
from pathlib import Path
import re
from urllib.request import urlopen


def read_source(path, url):
    if path:
        return Path(path).read_text(encoding="utf-8")
    with urlopen(url) as response:
        return response.read().decode("utf-8")


parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--commonmark", help="local CommonMark spec.json")
parser.add_argument("--gfm", help="local cmark-gfm extensions.txt")
args = parser.parse_args()
spec = json.loads(read_source(args.commonmark, "https://spec.commonmark.org/0.31.2/spec.json"))
gfm = read_source(args.gfm, "https://raw.githubusercontent.com/github/cmark-gfm/0.29.0.gfm.13/test/extensions.txt")
cases = []


def add(id_, function, *values):
    cases.append({"id": id_, "fn": function, "args": values})


regex_examples = [
    (r"(a+)(b)?", "aba aa aaaaab yyyy"),
    (r"(a+?)(b)?", "aba aa aaaaab yyyy"),
    (r"^([a-z]+)$", "foo\nBAR\nbaz\n"),
    (r"\A([a-z]+)\z", "abc"),
    (r"(a.b)", "a\nb a\rb a b"),
    (r"( a [bc] )", "a bc ab a c"),
    (r"(É|é|K|K|ſ|S)", "é É K k K ſ s S"),
    (r"(\p{L}+)", "Café Ελληνικά 中文 42"),
    (r"(\p{Greek}+)", "abc Ελληνικά abc Ω"),
    (r"(\w+)", "foo élève يوسُف १२३ 42"),
    (r"(\d+)", "0 ١٢٣ १२३ １２３"),
    (r"(\s+)", "a\t b\u00a0c\u202fd\u3000e"),
    (r"(\h+)", "a\t b\u00a0c\u202fd\u3000e"),
    (r"(\v+)", "a\r\nb\u2028c\u0085d"),
    (r"(?<word>[a-z]+)", "_abc délTA ABC"),
    (r"(?P<digit>[0-9])\k<digit>", "11 22 13 99"),
    (r"(?<=(id:))([0-9]+)", "id:42 id:5 ID:99"),
    (r"(?<![a-z])([a-z]{2})(?=\W|$)", "ab cd éfg ab_"),
    (r"(?:a(b)|([A-Z]+))", "a ab AB abc XY"),
    (r"([a-z]++)([a-z])", "abc xyz"),
    (r"(?>a|ab)c", "abc ac"),
    (r"(\bcat\b)", "cat bobcat CAT écat"),
    (r"\A(?:(a)|(b))+(?(1)c|d)\z", "abac"),
    (r"foo\K(bar)", "foobar fooBAR"),
    (r"((?:[0-9]|[a-z]){2,4}?)", "abcdef 12345 !!"),
    (r"(a{2,4})|bbb", "aaaaa bb bbb"),
    (r"a(*SKIP)(*FAIL)|([a-z]+)", "a bc a def"),
    (r"(?|(foo)|(bar))", "foo bar Foo"),
    (r"(a)(*MARK:ok)|b", "aba"),
    (r"[[:upper:]]+", "ÉÖ ΑΒ A B a"),
    (r"[[:digit:]]+", "0 ١٢ １２"),
    (r"(*CRLF)^([a-z]+)$", "abc\r\nxyz\nEND"),
    (r"[\x00-\x1f]+", "x\0a\tb\nc"),
    (r"(a(?:b|c)*+)", "abcc abcb cAc"),
    (r"(a+)(?=c)|b", "aaaaac B b"),
    (r"\G([0-9]+),?", "12,34, 56,78"),
    (r"(a*)(b*)", "abba aca"),
    (r"(?=a)|a", "aba"),
    (r"(a*?)", "aaa"),
    (r"(?<whole>23)|(?<extra>42)", "23 42 23"),
]
ascii_flags = ["", "i", "m", "s", "x", "im", "ms", "sx"]
unicode_flags = ["u", "iu", "mu", "su", "xu", "imu", "msu", "isux"]
for index, (body, subject) in enumerate(regex_examples):
    for flag_index, flags in enumerate(ascii_flags + unicode_flags):
        function = ["match_first", "match_all", "is_match", "replace_matches"][(index + flag_index) % 4]
        if not subject.isascii() and "u" not in flags:
            function = "is_match"
        values = [f"~{body}~{flags}", subject]
        if function == "replace_matches":
            values = [values[0], r"${1}<$0>\2", subject, flag_index % 4 - 1]
        add(f"regex-{index:02}-{flag_index:02}", function, *values)

for name, pattern, subject in [
    ("paired-brackets", "[(a[bc])]", "abc"),
    ("paired-braces", "{a{2,4}}", "aaaaa"),
    ("paired-parens", "(a(b))", "abc"),
    ("paired-angles", "<(?<name>b)>", "abc"),
    ("escaped-delimiter", r"/(https:\/\/[^ ]+)/", "https://a https://b"),
    ("outer-space", " \t\n/aaa/ \r\n", "bbb aaa"),
    ("duplicate-names", "/(?<x>a)|(?<x>b)/J", "abba"),
    ("ungreedy", "/(a.*b)/U", "a1b a2b"),
    ("no-auto-capture", "/(a)(?<word>b)/n", "ab"),
    ("caseless-restrict", "/(k)/iur", "Kk"),
    ("utf-directives", r"/(*UTF)(*UCP)(?:|\p{L})/", "é中"),
    ("grapheme", r"/(\X)/u", "👩‍👩‍👧‍👦 e\u0301\r\n"),
    ("linebreak", r"/(\R)/u", "a\r\nb\u2028c\nd"),
    ("byte-no-capture", "//", "é"),
    ("unicode-no-capture", "//u", "é"),
    ("trailing-optional", "/a(b)?/", "a"),
    ("internal-optional", "/a(b)?(c)/", "ac"),
    ("group-outside-match", r"/(?<=(a))b/", "ab"),
    ("null-byte-body", "/a\0b/", "a\0b"),
    ("end-before-final-newline", "/(a)$/", "a\n"),
    ("skip-and-fail", "/a(*SKIP)(*FAIL)|a?/", "aaabca"),
    ("zero-with-crlf", "/(*CRLF)(?:|.)/", "a\r\nb"),
    ("zero-start-anchor", r"/\G(?:|a)/", "baa"),
    ("zero-extended-comment", "/(?:|a) # comment/x", "ba"),
]:
    add(name + "-first", "match_first", pattern, subject)
    add(name + "-all", "match_all", pattern, subject)

for index, replacement in enumerate([
    "$0", "$1", r"\1", "${1}", "$2", "$12", "$123", "${123}", "${foo}", r"\${1}",
    r"\$1", r"\\1", r"\\$1", "$$1", "$01", r"\01", r"\x", r"\\",
    "${1}2", r"\12", r"\\\1", "$1\\", "€😀",
]):
    add(f"replacement-token-{index:02}", "replace_matches", "/(a)(b)?/", replacement, "a ab", -1)
for limit in [-9, -1, 0, 1, 2, 9]:
    add(f"replace-limit-{limit}", "replace_matches", "/(?:|a)/", "X", "aaa", limit)
    add(f"replace-list-{limit}", "replace_matches", ["/a/", "/Z/"], "Z!", "aaa", limit)
    add(f"replace-many-{limit}", "replace_matches_many", ["/a/", "/b/", "/c/"], ["b", "c"], "abc", limit)
    add(f"replace-callback-{limit}", "replace_matches_callback", [r"/(?<word>\w+)(!)?/", "/[a-z]+/"], "fox! dog", limit)
add("replace-callback-named-gap", "replace_matches_callback", "/(?<word>a)?(b)/", "b ab", -1)
add("replace-byte-substitution", "replace_matches", "/./", "X", "é", -1)
add("replace-byte-backreference", "replace_matches", "/(.)/", "$1", "é", -1)
add("replace-callback-duplicate-names", "replace_matches_callback", "/(?<word>a)|(?<word>b)/J", "abba", -1)
add("replace-empty-unicode", "replace_matches", "//u", "-", "été", -1)
add("replace-empty-byte-valid-output", "replace_matches", "//", "", "é", -1)
add("match-list", "is_match", ["/no/", "/YES/i"], "yes")
add("match-list-empty", "is_match", [], "yes")
add("match-list-short-circuit", "is_match", ["/yes/", "/invalid["], "yes")
for name, pattern, subject in [
    ("modifier-anchored", "/a/A", "ba"),
    ("modifier-dollar-end", "/a$/D", "a\n"),
    ("non-ascii-delimiter", "§a§", "a"),
    ("broken-delimiter", "/foo", "foo"),
    ("broken-expression", "/[a/", "a"),
    ("retired-eval", "/a/e", "a"),
    ("byte-output", "/./", "é"),
    ("byte-unicode-backslash-c", r"/\C/u", "é"),
]:
    add(name, "match_first_limit", pattern, subject)


# Isolate byte offsets, property tests and caseless literals from the rotating examples.
for flags in ("", "u"):
    mode = "utf" if flags else "byte"
    add(f"regex-mode-{mode}-dot", "is_match", f"~^.$~{flags}", "é")
    add(f"regex-mode-{mode}-dot-pair", "match_first", f"~^(..)$~{flags}", "é")
    add(f"regex-mode-{mode}-dot-replacement", "replace_matches", f"~.~{flags}", "X", "éΩ", -1)
    add(f"regex-mode-{mode}-literal-caseless", "match_first", f"~^(é)$~i{flags}", "É")
    add(f"regex-mode-{mode}-literal-repeat", "match_all", f"~(é+)~{flags}", "éé é")
    add(f"regex-mode-{mode}-letters", "is_match", rf"~^\p{{L}}+$~{flags}", "é")
    add(f"regex-mode-{mode}-letter-classes", "is_match", rf"~^\w+$~{flags}", "é")

# η is CE B7 in UTF-8. In byte mode choose a whole-string capture so both oracles
# can encode their outputs even when PCRE2 10.45 sees B7 as Greek (or Latin).
add("regex-byte-script-capture", "match_first", r"~(\xCE\p{Greek})~", "η")
add("regex-byte-script-class", "match_all", r"~(\xCE[\p{Script_Extensions=Grek}])~", "η")
add("regex-byte-script-replace", "replace_matches", r"~\xCE[\p{gre_k}]~JUnr", "X", "η", -1)
add("regex-byte-script-negated", "replace_matches", r"~\xCE\P{Greek}~", "X", "η", -1)
add("regex-byte-script-negated-caret", "is_match", r"~\xCE\p{^scx:Grek}~", "η")
add("regex-byte-script-ucp", "is_match", r"~(*UCP)\p{scx:Grek}~i", "η")
add("regex-byte-script-latin", "is_match", r"~\xCE\p{Latin}~", "η")
add("regex-byte-script-primary", "is_match", r"~\p{sc:Greek}~", "η")
add("regex-byte-script-quoted", "match_first", r"~\Q\p{Greek}\E~", r"\p{Greek}")
add("regex-byte-script-escaped", "match_first", r"~\\p\{Greek\}~", r"\p{Greek}")
add("regex-byte-script-comment", "is_match", r"~(?x:# \Q" + "\n" + r"\p{Greek})~", "η")
add("regex-byte-script-verb", "is_match", r"~(*MARK:\p{Greek})a(*SKIP:\p{sc:Greek})(*FAIL)|a~", "a")
add("regex-utf-script-directive", "match_all", r"~(*UTF8)(?:|\p{Greek})~", "η")
add("regex-utf-middle-dot", "is_match", r"~\p{Greek}~u", "·")
add("regex-utf-new-letter", "is_match", r"~\p{L}~u", "Ᲊ")
add("regex-utf-new-caseless-pair", "is_match", r"~Ᲊ~iu", "ᲊ")

for example in spec:
    for function in ["markdown", "inline_markdown"]:
        add(f"{function}-commonmark-{example['example']:03}", function, example["markdown"])
gfm_examples = re.findall(r"^\x60{8,} example\n(.*?)^\.\n.*?^\x60{8,}\s*$", gfm, re.MULTILINE | re.DOTALL)
for index, example in enumerate(gfm_examples, 1):
    for function in ["markdown", "inline_markdown"]:
        add(f"{function}-gfm-{index:03}", function, example.replace("→", "\t"))
for index, example in enumerate([
    "", "# **heading**\n\n- ~~old~~", "https://example.org/a www.example.org/a user@example.org",
    "- [ ] no\n- [x] yes", "<script>hi</script>\n\n<b>ok</b>", "<scripty>yes</scripty> <STYLE>no</STYLE>",
    "[x](javascript:foo) ![alt](vbscript:foo)", "[image](data:image/png;base64,abc)",
    "a\r\nb  \r\nc", "|l|c|r|\n|:-|:-:|-:|\n|a|b|c|",
    "  hi\n   there\n\n    code\n", "[foo]\n\n[foo]: /url", "~~a~~ and ~b~",
    "# Heading\n> quote\n1. ordered\n---\n\n\x60\x60\x60js\nx\n\x60\x60\x60",
    "&amp; **中文** é \x60&\x60", "[a](<https://例.example/é?q=中文&y=%2f#x>)",
    "![one\ntwo](a'b) [x](a \"\")", "\ufeffa\0b", "| a |\n| - |",
]):
    for function in ["markdown", "inline_markdown"]:
        add(f"{function}-curated-{index:02}", function, example)
for function in ["markdown", "inline_markdown"]:
    add(f"{function}-numeric-entity-e000", function, "&#57344;0&#57345;")
for mode in ["allow", "escape", "strip"]:
    for function in ["markdown", "inline_markdown"]:
        add(f"{function}-html-{mode}", function, "a <b>HTML</b>\nb\n\n<script>bad</script>",
            mode, False, "<wbr>")
        add(f"{function}-unsafe-links-{mode}", function,
            "[label](javascript:foo) ![image](file:///a) [safe](/test)",
            mode, False, "\n")

for name, example in [
    ("angle-autolink-valid", "<https://foo.bar/baz>"),
    ("angle-autolink-invalid", "É <https://foo.bar/baz bim> and https://foo.bar/ok"),
    ("angle-autolink-unclosed", "<http://foo.bar"),
    ("angle-autolink-explicit", "[http://foo.bar](<http://foo.bar>)"),
    ("angle-autolink-uppercase-invalid", "<HTTPS://foo.bar bim>"),
    ("angle-autolink-uppercase-valid", "<HTTPS://foo.bar>"),
    ("angle-autolink-www", "<www.foo.bar bim> <WWW.foo.bar bim> <www.foo.bar>"),
    ("angle-autolink-entity", "<http://foo.bar/x&amp;y bim>"),
    ("angle-autolink-emphasis", "<https://foo.bar/*em* x>"),
    ("angle-autolink-crossing-emphasis", "*<https://foo.bar/* x>"),
    ("angle-autolink-multiple", "<HTTPS://foo.bar x> <ftp://foo.bar x> <https://foo.bar>"),
    ("tab-soft-break", "foo\t\nbar"),
    ("tab-soft-break-crlf", "foo \t \r\nbar"),
    ("tab-hard-break", "foo\t \t  \nbar"),
    ("space-soft-break", "foo \nbar"),
    ("space-hard-break", "foo  \nbar"),
    ("backslash-hard-break", "foo\\\nbar"),
    ("tab-soft-break-image-alt", "![foo\t\nbar](x)"),
]:
    for function in ["markdown", "inline_markdown"]:
        add(f"{function}-{name}", function, example)

for name, *args in [
    ('autolink-source-boundaries', '"http://example.org" \'http://example.org\' &lt;http://example.org <span>http://example.org</span> <http://example.org bad> HTTP://example.org WWW.example.org'),
    ('autolink-node-boundaries', '`http://code.example/_x_` [http://label.example](http://dest.example) ![http://alt.example](http://src.example) <span title="http://html.example">tag</span>'),
    ('autolink-email-delimiters', '(_A_@_.A mailto:a@b.c/.d@e.f xmpp:a@b.c/message a@b.c- a@b.c_ a@b.c..'),
    ('autolink-unicode-and-punctuation', '<http://a.example/å> http://a.example/å www.github.com/á http://🍄.ga/ (http://a.example/ok.) http://a.example/ok. http://a.example/a_b_c'),
    ('autolink-table-escaped-pipe', '| Head | Tail |\n| --- | --- |\n| a\\\\|b http://a.example/é | _A_@_.A |'),
    ('autolink-html-options', 'one <span>http://a.example</span>\nhttp://b.example/å [bad](javascript:foo)', 'escape', False, '<wbr>'),
]:
    for function in ["markdown", "inline_markdown"]:
        add(f"{function}-{name}", function, *args)

add("random-default", "random_properties")
for length in [-3, 0, 1, 2, 3, 16, 17, 64, 257, 2048]:
    add(f"random-{length}", "random_properties", length)
add("password-default", "password_properties")
for mask in range(16):
    for length in [-1, 0, 1, 2, 3, 4, 18, 301]:
        add(f"password-{mask:02}-{length}", "password_properties", length,
            *[bool(mask & (1 << bit)) for bit in range(4)])
add("uuid4-samples", "uuid_properties")
add("ordered-uuid-samples", "ordered_uuid_properties")
for name, instant in [
    ("epoch", "1970-01-01T00:00:00Z"),
    ("sub-second", "1970-01-01T00:00:00.123999Z"),
    ("contemporary", "2026-12-04T11:22:33.456789+01:00"),
    ("future", "2099-12-31T23:59:59.999999Z"),
    ("negative-ulid", "1969-12-31T23:59:59.500000Z"),
]:
    for function in ["uuid7_properties", "ulid_properties"]:
        if name != "negative-ulid" or function == "ulid_properties":
            add(f"{function}-{name}", function, instant)

out = Path(__file__).resolve().parents[1] / "cases" / "str_pattern.json"
with out.open("w", encoding="utf-8") as file:
    file.write('{"cases":[\n')
    file.write(",\n".join("  " + json.dumps(case, ensure_ascii=False) for case in cases))
    file.write("\n]}\n")
print(f"{len(cases)} cases, including {len(spec)} CommonMark and {len(gfm_examples)} GFM examples per Markdown function")
