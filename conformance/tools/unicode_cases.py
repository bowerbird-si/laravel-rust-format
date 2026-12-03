#!/usr/bin/env python3
"""Regenerate the deterministic str_case input cases. PHP generates the expected output."""

from collections import defaultdict
from pathlib import Path
import argparse
import json
import random

from unicode_tables import ROOT, span, ucd_rows


def cases(data_dir):
    entries = []

    def add(function, name, *args):
        entries.append({"id": name, "fn": function, "args": args})

    def cut_grid(function, examples):
        for name, value, counts in examples:
            for count in counts:
                add(function, f"{function}-{name}-{count}", value, count)

    cut_grid("limit", [
        ("empty", "", [0, 1, 100]),
        ("ascii", "Lisbon is great ", [0, 1, 7, 9, 10, 15, 16, 17]),
        ("spaces", "  \t\r\n\v\0a ", [0, 5, 6, 7, 8, 9]),
        ("form-feed", "a\f ", range(4)),
        ("cjk", "東京は素晴らしい都市です", [1, 2, 3, 5, 6, 7, 23, 24]),
        ("latin-accent", "é e\u0301 cola", [1, 2, 3, 4, 5, 8, 9, 10]),
        ("width-changes", "ＡＢ　ｶﾅ。", range(11)),
        ("hangul", "한글한글ﾡ", range(12)),
        ("family-zwj", "👨‍👩‍👧‍👦", range(13)),
        ("skin-tone", "👍🏾", range(6)),
        ("flags", "🇵🇹🇯🇵", range(6)),
        ("emoji-variation", "☀️✈️", range(6)),
        ("keycap", "1️⃣", range(5)),
        ("format-controls", "a\u200b\u200d\ufeffb", range(6)),
        ("ambiguous", "·Ω™Ⅳ☃", range(6)),
        ("new-in-unicode-16", "🫩x", range(4)),
        ("reserved-wide", "\U0003fffdz", range(4)),
        ("c1-controls", "\x7f\x85\x9fz", range(5)),
        ("non-breaking-space", "a\u00a0b", range(4)),
    ])
    add("limit_with", "empty-ending", "one two", 4, "")
    add("limit_with", "wider-ending-than-budget", "日本語", 1, "［省略］")
    add("limit_with", "no-truncation-with-custom-ending", "é", 1, "🔥")
    add("limit_with", "zero-with-custom-ending", "é", 0, "👍🏾")
    add("limit", "unicode-17-trombone-width", "x\U0001fa8ay", 2)

    cut_grid("limit_preserve_words", [
        ("ascii", "Visit Lisbon soon", [0, 1, 5, 6, 7, 8, 12, 13, 16, 17]),
        ("long-first-word", "extraordinary city", [2, 4, 13, 14, 17, 18]),
        ("wide-character-index", "東京 は美しい", range(11)),
        ("spaces", "ab  cd   ef", range(12)),
        ("line-breaks", "  red\n\r\nblue\r\ngreen\n ", [1, 4, 7, 8, 9, 10, 15, 21]),
        ("tabs", "red\tblue\tgreen", [3, 4, 6, 8, 10, 13, 14]),
        ("nbsp", "red\u00a0blue green", [3, 4, 6, 8, 9, 11, 14]),
        ("form-feed", "red\fblue green", [3, 4, 6, 8, 9, 12]),
        ("null-byte", "re\0d blu\0e", [3, 4, 5, 8, 9]),
    ])
    markup = {
        "element": "<p>  Lisbon <b>is great</b></p>",
        "text-fits-after-stripping": "<b>abc</b>",
        "entirely-tags": "<hr><div></div>",
        "angle-attribute": 'before <a title="> Hi <">after</a>',
        "literal-less-than": "a < b > c and <b>markup</b>",
        "non-ascii-space-after-angle": "a <\u00a0b> c",
        "unclosed-tag": "hi there <broken tag",
        "nested-angle": "pre <<b> attrs> text <b< c>d> post",
        "nested-quoted-close": 'pre <x <y title="A>B"> > post',
        "raw-comment": "pre <!-- <p> > hello </p> --> post",
        "unclosed-comment": "pre <!-- abc > post",
        "empty-comment": "pre <!--> post",
        "php-instruction": 'pre <?php echo "?>", (">"); ?> post',
        "nested-comment-leaves-angle-depth": "<x<!-->before>after> text",
        "xml-hyphen-before-close": "pre <?xml-->> post",
        "xml-with-nested-declaration": "pre <?xml<!>><->post",
        "quoted-apostrophe-in-instruction": "pre <?php echo \"It's a test\"; ?> post",
        "quoted-comment-marker": 'pre <x title="<!-->"> post',
        "xml-with-prefix": 'pre <?xml version="1.0"> post',
        "xml-at-start": '<?xml version="1.0"><x> post',
        "doctype": "pre <!DOCTYPE x [ <y> ]> post",
        "cdata": "pre <![CDATA[ a > b ]]> post",
        "entities": "pre &lt;b&gt; &amp; text",
        "script-content": "<script>alert(1)</script>more",
        "nul-in-tag": "pre <\0b>post",
        "adjacent-breaks": "<p>red\r</p>\n<p>green</p>",
    }
    for name, value in markup.items():
        for limit in (4, 7, 11, 100):
            add("limit_preserve_words", f"markup-{name}-{limit}", value, limit, "…")

    cut_grid("words", [
        ("empty", "", [0, 1, 10]),
        ("whitespace-only", " \t\u180e\u00a0\n", [0, 1]),
        ("punctuation", "  one, two-three ?four! \t", [0, 1, 2, 3, 4, 65535, 65536]),
        ("unicode-whitespace", "a\u180eb\u00a0c\u0085d\u2003e\u2028f\u202fg", range(9)),
        ("zero-width-non-space", "\ufeffa\u200bb\u200dc d", [0, 1, 2]),
        ("ascii-trims", "a\0 \t b\f c\r\n d\v e", range(6)),
        ("mixed", "東京 🧑🏻‍💻 БЕЛГИЯ Ελληνικά 你好𐐀", range(7)),
    ])
    add("words_with", "words-empty-ending", "a b", 1, "")
    add("words_with", "words-custom-ending", "\t一\u3000二 三", 2, "…")
    add("words_with", "words-count-zero", "abc def", 0, "x")

    case_examples = {
        "empty": "",
        "numbers": "1st 2ND №3abc",
        "ascii": "Lisbon is great ",
        "title-apostrophes": "O'NEIL'S MCDONALD-SMITH D’ANGELO",
        "case-ignorable-punctuation": "he.LLO he:LLO he\u00adLLO he\u200dLLO",
        "unicode-separation": "élan\u180eünicode\u00a0Élan\u3000Слово",
        "title-digraph": "ǆEMAL ǅEMAL Ǆemal ǳUNG",
        "initial-title-digraph-capital": "Ǆemal",
        "sharp-s": "ßTRAẞE",
        "ligature": "ﬁancé ﬃ",
        "turkish-dotted-i": "İSTANBUL ı i I\u0307",
        "turkish-dotless-i": "ıSTANBUL",
        "greek-final-sigma": "Σ ΟΣ ΟΣΑ AΣ\u0301 AΣ\u0301B AΣ' AΣ'B",
        "greek-context-digits": "1Σ A1Σ ΟΣ0Σ ΟΣ中Σ AΣ\u0345 AΣ\u0345B",
        "greek-ignorable-initial": "\u0345Σ Β\u0345Σ",
        "greek-special-casing": "ΐ ᾀ ᾈ ᾇ",
        "cyrillic": "ёЛКА ъ Ъ Straße",
        "uncased-mixed": "東京한글É漢A字",
        "deseret": "𐐷𐐏𐐨",
        "georgian": "ᲗᲑᲘᲚᲘᲡᲘ თბილისი",
        "cherokee": "ᎠꭰᏸᏰ",
        "nko": "ߓߊߡߊ A É",
        "combining-first": "\u0301eLAN ɛ",
        "case-ignorable-cased": "A\u02b0B \u02b0B A\u0345B \u0345B",
        "fullwidth": "ｆｕｌｌＷＩＤＴＨ ｶﾅ",
        "emoji": "👩‍🚀Space👋🏿 A",
        "unicode-16-latin": "ƛꟜɤꟋꟌꟍ",
        "unicode-16-garay": "\U00010d70\U00010d50",
        "acronym-plus-word": "EU-blue card",
        "acronym-one-token": "EU-blue",
        "zero-filter": "0_00--0_000 zero",
        "only-zero": "0",
        "only-separators": "-_ _--",
        "camel-case": "digitalNomadVisa",
        "underscore-separated-initials": "laravel_p_h_p_framework",
        "camel-case-with-outer-spacing": " \u00a0digitalNomadVisa\t",
        "headline-multitoken": "digitalNomadVisa URLBase",
        "headline-roman-numerals": "aⅠB aⅰb",
        "headline-separators": "foo\u2002bar\r\nbaz__--quux",
        "headline-controls": "\x00like\x00This\u200bß",
    }
    case_functions = ("title", "headline", "ucfirst", "lcfirst", "upper", "lower", "ucsplit")
    for function in case_functions:
        for name, value in case_examples.items():
            add(function, f"{function}-{name}", value)
    for length in (62, 63, 64, 65, 128):
        marks = "\u0301" * length
        for function in ("lower", "title"):
            add(function, f"{function}-sigma-block-behind-{length}", f"A{marks}Σ")
            add(function, f"{function}-sigma-block-behind-cased-mark-{length}", f"\u0345{marks}Σ")
            add(function, f"{function}-sigma-block-ahead-{length}", f"AΣ{marks}\u0345!")

    for function in ("upper", "title", "ucfirst"):
        add(function, f"unicode-17-beria-{function}", "\U00016ebb!")
    for function in ("lower", "lcfirst"):
        add(function, f"unicode-17-beria-{function}", "\U00016ea0!")

    randomizer = random.Random(2958)

    width_classes = defaultdict(list)
    for code, width in ucd_rows("EastAsianWidth.txt", data_dir):
        start, end = span(code)
        if not (0xd800 <= start <= 0xdfff):
            width_classes[width].append((start, end))
    for width, ranges in sorted(width_classes.items()):
        for index in range(24):
            value = ""
            for start, end in randomizer.choices(ranges, k=8):
                value += chr(randomizer.randint(start, end))
            add("limit", f"sample-width-{width}-{index}", value, randomizer.randrange(17))

    case_classes = defaultdict(list)
    for row in ucd_rows("UnicodeData.txt", data_dir):
        if row[2] in {"Lu", "Lt", "Ll", "Lm", "Lo", "Mn", "Cf", "Nd"}:
            case_classes[row[2]].append(int(row[0], 16))
        elif row[12] or row[13] or row[14]:
            case_classes["mapped-other"].append(int(row[0], 16))
    for point, _, _, _, condition, *_ in ucd_rows("SpecialCasing.txt", data_dir):
        if not condition:
            case_classes["full-mapping"].append(int(point, 16))
    for field, name, *_ in ucd_rows("DerivedCoreProperties.txt", data_dir):
        if name in {"Cased", "Case_Ignorable"}:
            start, end = span(field)
            case_classes[name].extend(range(start, end + 1))

    for name, codepoints in sorted(case_classes.items()):
        for index in range(8):
            sample = "".join(map(chr, randomizer.choices(codepoints, k=10)))
            for function in case_functions:
                add(function, f"sample-{function}-{name}-{index}", sample)
            add("lower", f"sample-sigma-{name}-{index}", f"AΣ{sample}Σ")
    return entries


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--data-dir", type=Path, help="parent directory with versioned UCD subdirectories for offline generation")
    options = parser.parse_args()
    output = ROOT / "conformance/cases/str_case.json"
    lines = [
        "{",
        '    "description": "Illuminate Support Str width, word limits and Unicode case. Generated by conformance/tools/unicode_cases.py.",',
        '    "cases": [',
        ",\n".join("        " + json.dumps(case, ensure_ascii=False) for case in cases(options.data_dir)),
        "    ]",
        "}",
    ]
    output.write_text("\n".join(lines) + "\n", encoding="utf-8")
