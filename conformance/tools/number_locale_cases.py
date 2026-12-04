"""Generate localized Number cases. Run conformance/generate.sh number_parse number_spell."""
import json
import random
from pathlib import Path

cases_dir = Path(__file__).resolve().parents[1] / "cases"
rng = random.Random(4511)

# Decimal point/grouping are explicit inputs to the oracle, including deliberately mixed forms.
locales = {
    "ar": (".", ","), "ar_EG": ("٫", "٬"), "bn": (".", ","),
    "cs": (",", "\u00a0"), "da": (",", "."), "de": (",", "."),
    "de_CH": (".", "’"), "el": (",", "."), "en": (".", ","),
    "en_IN": (".", ","), "es": (",", "."), "es_MX": (".", ","),
    "fa": ("٫", "٬"), "fi": (",", "\u00a0"), "fr": (",", "\u202f"),
    "fr_CA": (",", "\u00a0"), "fr_CH": (",", "\u202f"), "he": (".", ","),
    "en_AU": (".", ","), "en_CA": (".", ","), "en_GB": (".", ","), "en_US": (".", ","),
    "hi": (".", ","), "hi_IN": (".", ","), "id": (",", "."), "it": (",", "."),
    "ja": (".", ","), "ko": (".", ","), "nb": (",", "\u00a0"),
    "nl": (",", "."), "pl": (",", "\u00a0"), "pt": (",", "."),
    "pt_BR": (",", "."), "pt_PT": (",", "\u00a0"), "ru": (",", "\u00a0"),
    "sv": (",", "\u00a0"), "th": (".", ","), "tr": (",", "."),
    "uk": (",", "\u00a0"), "vi": (",", "."), "zh": (".", ","),
    "zh_Hans": (".", ","), "zh_Hant": (".", ","),
}

parse = []
spell = []


def add(cases, case_id, func, *args):
    cases.append({"id": case_id, "fn": func, "args": args})


for locale, (point, group) in locales.items():
    samples = {
        "grouped": f"1{group}234{point}50kg",
        "space": f"1 234{point}50",
        "nbsp": f"1\u00a0234{point}50",
        "narrow-nbsp": f"1\u202f234{point}50",
        "invalid-group": f"12{group}34",
        "mixed-groups": f"1{group}234 567",
        "fraction-only": f"{point}75",
        "exponent": f"1{point}25e+3text",
        "exponent-minus": f"1{point}25E−3",
        "incomplete-exponent": f"42{point}5e-",
        "leading-garbage": "usd 42",
        "trailing-garbage": "42usd",
        "leading-space": " 42",
        "leading-plus": "+42",
        "leading-minus": f"−42{point}1",
        "negative-zero": "-0",
        "empty": "",
        "unicode-digits": f"−١٢٣{point}٤٥",
        "unicode-sign": f"\u061c-१२३{point}४५",
        "integer-overflow": "9223372036854775808",
        "int32-overflow": "2147483648",
        "integer-exponent": "12e3",
        "random-group": f"{rng.randint(1, 999)}{group}{rng.randint(0, 999):03}{point}{rng.randint(0, 999):03}",
    }
    for label, sample in samples.items():
        modes = ("parse_float", "parse_int") if label in ("grouped", "leading-minus", "negative-zero") else ("parse_float",)
        if label == "integer-overflow":
            modes = ("parse_int",)
        for func in modes:
            add(parse, f"{locale}-{label}-{func}", func, sample, locale)
    add(parse, f"{locale}-typed-int32", "parse", "2147483648", 1, locale)
    add(parse, f"{locale}-typed-int64", "parse", f"9{point}99", 2, locale)
    add(parse, f"{locale}-typed-double", "parse", f"9{point}99", 3, locale)
    if locale in ("ar_EG", "fa"):
        exponent = {"ar_EG": "أس", "fa": "×۱۰^"}[locale]
        add(parse, f"{locale}-localized-exponent", "parse_float", "١" + exponent + "٣", locale)
    if locale in ("hi", "en_IN", "bn"):
        add(parse, f"{locale}-indian-grouping", "parse_float", "12,34,567.89", locale)
        add(parse, f"{locale}-western-grouping", "parse_float", "1,234,567.89", locale)

    numbers = [
        0, 1, 2, 12, 21, 100, 101, 200, 201, 1000, 1001, 2000, 5000,
        1234567, 12000000, 21000000, -25, -1001, 0.05, 0.5, 1.25, 2.5,
        -1.25, 123.456, 0.125, 10.001, 10**18, 1234567890123456, -(2**63),
        rng.randint(10000, 99999), rng.randint(-9999999, -1000000),
        2**63 - 1, 1e18, -1e18, {"t": "float", "v": "-0"},
    ]
    for func in ("spell", "spell_ordinal", "ordinal"):
        for i, number in enumerate(numbers):
            args = (number, None, None, locale) if func == "spell" else (number, locale)
            add(spell, f"{locale}-{func}-{i:02}", func, *args)
    for label, number, after, until in [
        ("at-after", -1234.5, -1234, None),
        ("inside", 2, 1, 3),
        ("at-until", 1234, None, 1234),
        ("inverted", 20, 30, 10),
    ]:
        add(spell, f"{locale}-threshold-{label}", "spell", number, after, until, locale)

for locale in ("af", "bg", "ca", "et", "eu", "hu", "is", "lt", "lv", "ro", "sk", "sl", "sr", "ta"):
    for func in ("spell", "spell_ordinal", "ordinal"):
        for i, number in enumerate([0, 1, 12, 105, 12345, -12345, 0.25, 6.75]):
            args = (number, None, None, locale) if func == "spell" else (number, locale)
            add(spell, f"extra-{locale}-{func}-{i:02}", func, *args)

for group, cases in (("number_parse", parse), ("number_spell", spell)):
    rows = ",\n".join("  " + json.dumps(case, ensure_ascii=False, separators=(",", ":")) for case in cases)
    (cases_dir / f"{group}.json").write_text('{\n"cases":[\n' + rows + "\n]}\n")
