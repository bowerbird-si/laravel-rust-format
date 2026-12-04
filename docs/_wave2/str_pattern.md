## Guide

Enable the core crate's `str-pattern` feature and import the helpers from `laravel_rust_format_core::str`.

The regex helpers accept delimited PHP expressions such as `/(\d+)/u`. `match_first` and `match_all`
return capture 1 when Laravel would select it. A miss returns an empty string or empty vector,
respectively. `is_match` accepts a single pattern or a slice and stops on the first match. Replacement
references use PHP's syntax, including `$1`, `${1}` and `\1`. A limit applies separately to each pattern.

```rust
use laravel_rust_format_core::str::{is_match, match_first, replace_matches_with_limit};

assert!(is_match(&["/^file:/", "/^https:/i"], "HTTPS://example.org").unwrap());
assert_eq!(match_first(r"/ID-(\d+)/", "ID-42").unwrap(), "42");
assert_eq!(replace_matches_with_limit("/x/", "y", "xxx", 1).unwrap(), "yxx");
```

`markdown` renders GFM blocks. `inline_markdown` renders inline formatting with ordinary block
markers left as text. It can still render GFM tables. Both expose `MarkdownOptions` for `html_input`,
`allow_unsafe_links` and `renderer.soft_break`. Like Laravel, the default allows raw HTML with the
GFM tag filter applied and allows unsafe link schemes. These helpers render HTML and do not provide
a general HTML sanitizer.

```rust
use laravel_rust_format_core::str::{inline_markdown, markdown};

assert_eq!(markdown("## Heading\n\n~~old~~"), "<h2>Heading</h2>\n<p><del>old</del></p>\n");
assert_eq!(inline_markdown("# **Hello**\n- ~~old~~"), "# <strong>Hello</strong>\n- <del>old</del>\n");
```

`random(16)` produces Laravel's default length. `password()` includes letters, numbers and symbols,
and `password_with` can enable spaces or choose a different length or set of pools. Pass an explicit
`jiff::Timestamp` to the timestamped ID helpers. Reuse an OS-backed `StrGenerator` when generating
multiple UUIDv7s or ULIDs within the same millisecond. An injected `RandomSource` or closure controls
the entropy for repeatable tests.

```rust
use laravel_rust_format_core::str::StrGenerator;

let mut fixture = StrGenerator::new(|bytes: &mut [u8]| { bytes.fill(0); Ok(()) });
assert_eq!(fixture.random(3).unwrap(), "AAA");
assert_eq!(fixture.uuid().unwrap(), "00000000-0000-4000-8000-000000000000");
```

## Migrating

| PHP/Blade call | Rust call |
| --- | --- |
| `Str::match($pattern, $subject)` | `str::match_first(pattern, subject)?` |
| `Str::isMatch($pattern, $value)` | `str::is_match(pattern, value)?` or `str::is_match(&[pattern, other], value)?` |
| `Str::matchAll($pattern, $subject)` | `str::match_all(pattern, subject)?` |
| `Str::replaceMatches($pattern, $replacement, $subject)` | `str::replace_matches(pattern, replacement, subject)?` |
| `Str::replaceMatches($pattern, $replacement, $subject, $limit)` | `str::replace_matches_with_limit(pattern, replacement, subject, limit)?` |
| `Str::replaceMatches($patterns, $replacements, $subject, $limit)` | `str::replace_matches_many(patterns, replacements, subject, limit)?` |
| `Str::replaceMatches($pattern, $callback, $subject, $limit)` | `str::replace_matches_with(pattern, subject, limit, callback)?` |
| `Str::markdown($text, $options)` | `str::markdown(text)` or `str::markdown_with(text, &options)` |
| `Str::inlineMarkdown($text, $options)` | `str::inline_markdown(text)` or `str::inline_markdown_with(text, &options)` |
| `Str::random($length)` | `str::random(length)?` |
| `Str::password($length, $letters, $numbers, $symbols, $spaces)` | `str::password()?` or `str::password_with(options)?` |
| `Str::uuid()` | `str::uuid()?` |
| `Str::uuid7($time)` | `str::uuid7(time)?` or `generator.uuid7(time)?` |
| `Str::orderedUuid()` | `str::ordered_uuid(time)?` |
| `Str::ulid($time)` | `str::ulid(time)?` or `generator.ulid(time)?` |

## Limits

### Regex

The `regex` crate omits lookaround and pattern backreferences. `fancy-regex` adds those constructs
but uses a different engine, with different syntax, byte-mode and Unicode semantics. We chose the
safe `pcre2` bindings because Laravel uses PCRE2 and the corpus exercises backreferences, lookaround,
branch reset, conditionals, atomic and possessive groups, and PCRE control verbs. This brings a
native dependency. `pcre2-sys` can use PCRE2 discovered through `pkg-config` or compile its bundled
PCRE2 with a C toolchain. Use `PCRE2_SYS_STATIC=1` for the tested bundled 10.46 build. Nomad
production PHP 8.4.27 uses PCRE2 10.44 with Unicode 15.0. Debian's PHP 8.4 and 8.5 use PCRE2 10.45
with Unicode 16.0. The ICU version in the fixture directory identifies the PHP build.

Patterns use byte offsets. Without `u` or a leading `(*UTF)` (also spelled `(*UTF8)`), PCRE
interprets the pattern and subject byte by byte. For example, `/^..$/` matches `é`, and `/^é$/i`
matches `é` but misses `É`. The `u` modifier enables UTF mode and Unicode character classes.
An explicit `(*UTF)` enables UTF mode, and `(*UCP)` selects Unicode character classes independently.

In byte mode, Rust preserves production's Script_Extensions sets for the 16 scripts that gained
U+00B7 MIDDLE DOT in Unicode 16. For example, Debian PHP matches `\p{Greek}` against the byte
`B7` inside the UTF-8 bytes `CE B7` for `η`. Production and Rust miss. The fixtures record
the Debian difference for the affected byte-mode cases. The script sets come from the Unicode
[15.0](https://www.unicode.org/Public/15.0.0/ucd/ScriptExtensions.txt) and
[16.0](https://www.unicode.org/Public/16.0.0/ucd/ScriptExtensions.txt) data.

In UTF mode Rust follows the linked PCRE2 Unicode tables. With bundled PCRE2 10.46 it matches
U+00B7 with `\p{Greek}`, recognizes U+1C89 as a letter, and folds U+1C89 and U+1C8A together.
Those results differ from production. Other properties and folds changed between Unicode
versions can also differ. Older system builds may reject `r` or use different Unicode classes
and boundaries. PCRE resource limits and locale tables follow the linked engine, independently
of PHP's runtime INI or locale configuration.

The supported suffix modifiers are `i`, `m`, `s`, `u`, `x`, `J`, `U`, `n` and `r`. `S` and `X`
are accepted compatibility flags. The safe builder lacks PHP's `A` and `D` compile options, so those
modifiers give `ErrorKind::Unsupported`. Delimiters are ASCII punctuation, including PHP's paired
delimiters. Invalid patterns return an error where PHP emits a warning and returns a fallback.
An invalid pattern encountered before a match therefore stops a pattern-list search. PHP's `u`
rejects `\C`; the Rust check can also reject that token in extended-mode comments. After an empty
match, the compatibility retry anchors the whole expression with a noncapturing wrapper. In a
whole-pattern recursive expression such as `(?R)`, this wrapper can change the recursion on retry.

Input strings are UTF-8. Byte-mode matching and numeric replacements operate on bytes internally.
A returned capture or final replacement that cannot be represented as UTF-8 gives a typed error.
For array subjects, map the replacement helper across the Rust collection to retain its keys.
Callback captures expose numbered and named groups. PHP's associative `MARK` metadata and the
arbitrary scalar coercion of PHP arguments are outside this API.

### Markdown

Laravel 13.39.0 uses League CommonMark's GFM converter for block Markdown. Its inline path uses
GFM with the inlines-only extension, which disables most block syntax but retains the table
extension. Rust results are **not byte-exact** for both methods. We measured both candidates
against League CommonMark 2.10.7 using 652 CommonMark 0.31.2 examples, 30 pinned cmark-gfm extension
examples, 19 curated inputs and six option cases per method.

| Candidate and settings | Block matches of 707 | Inline matches of 707 |
| --- | ---: | ---: |
| Comrak 0.57.0 with GFM options and raw HTML | 683 | 419 |
| pulldown-cmark 0.13.6 with its GFM, table, task list and strikethrough options | 638 | 374 |
| Comrak with the Rust compatibility renderer | 704 | 703 |

For the first two inline comparisons, the baseline removed paragraph wrappers from each
candidate's block rendering. Comrak provided the closer default output, including bare GFM
autolinks. The Rust renderer adjusts the task inputs, HTML handling, URLs, image alt text and
inline block behavior. It builds Comrak with default features disabled.

Seven corpus outputs still differ. The exact PHP and Rust HTML for each case is checked in
[`conformance/tools/str_pattern_markdown_differences.json`](../../conformance/tools/str_pattern_markdown_differences.json).

- CommonMark 602, both modes. Comrak autolinks the URL portion inside an invalid angle-bracket autolink containing a space. League CommonMark leaves it literal.
- GFM 019, both modes. Bare autolinks differ around quoted URLs, trailing punctuation in parentheses, host underscore and emoji handling, attached `mailto:` and `xmpp:` prefixes, and Unicode serialization in bare hrefs.
- GFM 020, both modes. League CommonMark recognizes the email-like input with underscores as an autolink. Comrak parses part of it as emphasis.
- CommonMark 082, inline mode. Comrak removes a literal tab at the end of the line before the soft break.

League CommonMark options besides the exposed three, and PHP extension instances, are unavailable.
Inline mode adapts a block-capable parser, so additional differences are possible where inline
syntax spans lines that could open blocks, particularly multiline code, references and raw HTML.

The [CommonMark 0.31.2 examples](https://spec.commonmark.org/0.31.2/) from the CommonMark spec authors
and the [cmark-gfm extension examples](https://github.com/github/cmark-gfm/blob/0.29.0.gfm.13/test/extensions.txt)
from Yuki Izumi and cmark-gfm contributors are CC BY-SA 4.0. Their Markdown inputs are adapted to the
conformance case format under that license.

### Entropy and identifiers

The PHP oracle checks 24 samples per random case for length, allowed characters and coverage of
enabled password pools. When the length is shorter than the number of pools, Laravel chooses a
subset, using each chosen pool once. An all-disabled selection raises an error even at length zero.
For UUIDs and ULIDs the oracle checks uniqueness, alphabets, timestamp prefixes, version and variant
bits where applicable, and strict same-millisecond ordering for UUIDv7 and ULID. The exact sampled
IDs and password contents are deliberately excluded from fixtures.

The Rust implementation uses `getrandom` for OS entropy, unbiased sampling, and small explicit
encoders. A single generator increments its UUIDv7 and ULID entropy fields within a millisecond.
This preserves the ordering property. Ramsey's internal UUIDv7 generator uses random increments,
so the increments and sequences are different. In Rust, a changed explicit timestamp starts a new
sequence. Independent convenience calls have independent entropy and state. Ordered UUIDs are v4
COMBs with a leading 48-bit timestamp in 10-microsecond ticks, and only sort by tick. Rust rejects
timestamps outside the unsigned 48-bit range, including dates before the Unix epoch.

The PHP 8.4.27 and PHP 8.5.12 ICU 76 fixtures have identical outputs in this group. Fixture
generation also requires the optional PHP packages `league/commonmark:2.10.7`,
`ramsey/uuid:4.9.4` and `symfony/uid:8.1.9`. These can be supplied from a separate Composer
autoload file using `STR_PATTERN_ORACLE_AUTOLOAD` while the shared Composer manifest is being
integrated. The production PHP 8.4 / ICU 72 fixture is generated separately by CI.
