#!/usr/bin/env python3
"""Generate the Rust tables from the pinned Unicode Character Database files."""

from hashlib import sha256
from pathlib import Path
from urllib.request import urlopen
import argparse

ROOT = Path(__file__).resolve().parents[2]
VERSION = "16.0.0"
SOURCE = f"https://www.unicode.org/Public/{VERSION}/ucd/"
SHA256 = {
    "UnicodeData.txt": "ff58e5823bd095166564a006e47d111130813dcf8bf234ef79fa51a870edb48f",
    "SpecialCasing.txt": "8d5de354eef79f2395a54c9c7dcebbaf3d30fc962d0f85611ea97aa973a0c451",
    "DerivedCoreProperties.txt": "39d35161f2954497f69e08bdb9e701493f476a3d30222de20028feda36c1dabd",
    "EastAsianWidth.txt": "43adc76c0686a42cb370764eb8cfe2b2a45b10b855e5572a2db4a0eecce15d5b",
}
PCRE_UNICODE_VERSION = "15.0.0"
PCRE_UNICODE_DATA_SHA256 = "806e9aed65037197f1ec85e12be6e8cd870fc5608b4de0fffd990f689f376a73"

UNICODE_LICENSE = """\
UNICODE LICENSE V3

COPYRIGHT AND PERMISSION NOTICE

Copyright © 1991-2026 Unicode, Inc.

NOTICE TO USER: Carefully read the following legal agreement. BY
DOWNLOADING, INSTALLING, COPYING OR OTHERWISE USING DATA FILES, AND/OR
SOFTWARE, YOU UNEQUIVOCALLY ACCEPT, AND AGREE TO BE BOUND BY, ALL OF THE
TERMS AND CONDITIONS OF THIS AGREEMENT. IF YOU DO NOT AGREE, DO NOT
DOWNLOAD, INSTALL, COPY, DISTRIBUTE OR USE THE DATA FILES OR SOFTWARE.

Permission is hereby granted, free of charge, to any person obtaining a
copy of data files and any associated documentation (the "Data Files") or
software and any associated documentation (the "Software") to deal in the
Data Files or Software without restriction, including without limitation
the rights to use, copy, modify, merge, publish, distribute, and/or sell
copies of the Data Files or Software, and to permit persons to whom the
Data Files or Software are furnished to do so, provided that either (a)
this copyright and permission notice appear with all copies of the Data
Files or Software, or (b) this copyright and permission notice appear in
associated Documentation.

THE DATA FILES AND SOFTWARE ARE PROVIDED "AS IS", WITHOUT WARRANTY OF ANY
KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF
MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT OF
THIRD PARTY RIGHTS.

IN NO EVENT SHALL THE COPYRIGHT HOLDER OR HOLDERS INCLUDED IN THIS NOTICE
BE LIABLE FOR ANY CLAIM, OR ANY SPECIAL INDIRECT OR CONSEQUENTIAL DAMAGES,
OR ANY DAMAGES WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS,
WHETHER IN AN ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION,
ARISING OUT OF OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THE DATA
FILES OR SOFTWARE.

Except as contained in this notice, the name of a copyright holder shall
not be used in advertising or otherwise to promote the sale, use or other
dealings in these Data Files or Software without prior written
authorization of the copyright holder."""



def ucd_rows(name, data_dir, version=VERSION):
    checksum = SHA256[name] if version == VERSION else PCRE_UNICODE_DATA_SHA256
    if data_dir is None:
        with urlopen(f"https://www.unicode.org/Public/{version}/ucd/{name}", timeout=30) as response:
            data = response.read()
    else:
        data = (data_dir / version / name).read_bytes()
    if sha256(data).hexdigest() != checksum:
        raise ValueError(f"{name} does not match the pinned Unicode {version} file")
    for line in data.decode("utf-8").splitlines():
        content = line.split("#", 1)[0].strip()
        if content:
            yield [field.strip() for field in content.split(";")]


def span(field):
    start, _, end = field.partition("..")
    return int(start, 16), int(end or start, 16)


def merge_ranges(ranges):
    merged = []
    for start, end in sorted(ranges):
        if merged and start <= merged[-1][1] + 1:
            merged[-1] = merged[-1][0], max(end, merged[-1][1])
        else:
            merged.append((start, end))
    return merged


def code_points(field):
    return tuple(int(item, 16) for item in field.split())


def escaped(point):
    return rf"\u{{{point:x}}}"


def generate(data_dir):
    upper, lower, title = {}, {}, {}
    for row in ucd_rows("UnicodeData.txt", data_dir):
        point = int(row[0], 16)
        for table, field in zip((upper, lower, title), row[12:15]):
            if field:
                table[point] = code_points(field)

    for code, low, tit, up, condition, *_ in ucd_rows("SpecialCasing.txt", data_dir):
        if not condition:
            point = int(code, 16)
            for table, field in ((lower, low), (title, tit), (upper, up)):
                table[point] = code_points(field)

    properties = {"Cased": [], "Case_Ignorable": []}
    for area, name, *_ in ucd_rows("DerivedCoreProperties.txt", data_dir):
        if name in properties:
            properties[name].append(span(area))
    wide = [
        span(area) for area, width in ucd_rows("EastAsianWidth.txt", data_dir)
        if width in {"F", "W"}
    ]

    uppercase_letters = [
        (int(row[0], 16), int(row[0], 16))
        for row in ucd_rows("UnicodeData.txt", data_dir, PCRE_UNICODE_VERSION)
        if row[2] == "Lu"
    ]

    lines = [
        "// @generated by conformance/tools/unicode_tables.py. Do not edit.",
        f"// Source: {SOURCE} (Unicode Character Database {VERSION}).",
        "// PHP 8.4 production uses PCRE2 10.44 for the Lu category:",
        f"// https://www.unicode.org/Public/{PCRE_UNICODE_VERSION}/ucd/UnicodeData.txt",
        "// Unicode License v3: https://www.unicode.org/license.txt",
        "//",
        *(f"// {line}" if line else "//" for line in UNICODE_LICENSE.splitlines()),
        "",
    ]

    for name, ranges in (
        ("WIDE", wide),
        ("CASED", properties["Cased"]),
        ("CASE_IGNORABLE", properties["Case_Ignorable"]),
        ("UPPERCASE_LETTER", uppercase_letters),
    ):
        lines += [f"pub(in crate::str) static {name}: &[(u32, u32)] = &["]
        lines += [f"    (0x{start:x}, 0x{end:x})," for start, end in merge_ranges(ranges)]
        lines += ["];", ""]

    title_overrides = {
        point: title.get(point, (point,))
        for point in title.keys() | upper.keys()
        if title.get(point, (point,)) != upper.get(point, (point,))
    }
    for name, table in (
        ("UPPER", {point: result for point, result in upper.items() if result != (point,)}),
        ("LOWER", {point: result for point, result in lower.items() if result != (point,)}),
        ("TITLE_OVERRIDES", title_overrides),
    ):
        lines += [f"pub(super) static {name}: &[(char, &str)] = &["]
        for point, result in sorted(table.items()):
            output = "".join(map(escaped, result))
            lines.append(f'''    ('{escaped(point)}', "{output}"),''')
        lines += ["];", ""]
    return "\n".join(lines)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--data-dir", type=Path, help="parent directory with versioned UCD subdirectories for offline generation")
    options = parser.parse_args()
    output = ROOT / "crates/core/src/str/case/tables.rs"
    output.write_text(generate(options.data_dir), encoding="utf-8")
