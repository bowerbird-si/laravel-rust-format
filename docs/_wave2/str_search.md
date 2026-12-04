## Guide

The `str` module provides Laravel's search, slicing, and validation helpers. Pass a borrowed `&str` for text and a slice of `&str` values for an array of needles. The slicing helpers return a borrowed view when the result is part of the original text.

```rust
use laravel_rust_format_core::str::{
    after_last, contains_any_with, excerpt_with, is_any, position_with, substr,
    substr_count_with, unwrap_with,
};

assert_eq!(after_last("été / 東京 / 京都", " / "), "京都");
assert!(contains_any_with("CAFÉ", &["tea", "fé"], true));
assert!(is_any(&["admin/*", "docs/*"], "docs/my-page"));
assert_eq!(unwrap_with("[[hello]]", "[", "]"), "[hello]");
assert_eq!(excerpt_with("Long prefix CAFÉ long suffix", "café", 0, "…").as_deref(), Some("…CAFÉ…"));

assert_eq!(position_with("é🙂z", "z", 0, None).unwrap(), Some(2));
assert_eq!(substr("é🙂z", -2), "🙂z");
assert_eq!(substr_count_with("ééx", "é", 1, Some(-1)).unwrap(), 1);
```

Positions and slices use UTF-8 scalar indices by default. `substr_count_with` uses byte ranges. To supply an explicit encoding, use `length_with`, `position_with`, or `substr_encoded`. Encoded slices return bytes because PHP may split a UTF-8 scalar when interpreting the string in a single-byte encoding.

## Migrating

| PHP/Blade call | Rust call |
| --- | --- |
| `Str::after($s, $n)` | `str::after(s, n)` |
| `Str::afterLast($s, $n)` | `str::after_last(s, n)` |
| `Str::before($s, $n)` | `str::before(s, n)` |
| `Str::beforeLast($s, $n)` | `str::before_last(s, n)` |
| `Str::between($s, $from, $to)` | `str::between(s, from, to)` |
| `Str::betweenFirst($s, $from, $to)` | `str::between_first(s, from, to)` |
| `Str::charAt($s, $index)` | `str::char_at(s, index)` |
| `Str::chopStart($s, $prefix)` | `str::chop_start(s, prefix)` |
| `Str::chopStart($s, $prefixes)` | `str::chop_start_any(s, prefixes)` |
| `Str::chopEnd($s, $suffix)` | `str::chop_end(s, suffix)` |
| `Str::chopEnd($s, $suffixes)` | `str::chop_end_any(s, suffixes)` |
| `Str::contains($s, $n)` | `str::contains(s, n)` |
| `Str::contains($s, $n, $ignoreCase)` | `str::contains_with(s, n, ignore_case)` |
| `Str::contains($s, $needles)` | `str::contains_any(s, needles)` |
| `Str::contains($s, $needles, $ignoreCase)` | `str::contains_any_with(s, needles, ignore_case)` |
| `Str::containsAll($s, $needles)` | `str::contains_all(s, needles)` |
| `Str::containsAll($s, $needles, $ignoreCase)` | `str::contains_all_with(s, needles, ignore_case)` |
| `Str::doesntContain($s, $n)` | `str::doesnt_contain(s, n)` |
| `Str::doesntContain($s, $n, $ignoreCase)` | `str::doesnt_contain_with(s, n, ignore_case)` |
| `Str::doesntContain($s, $needles)` | `str::doesnt_contain_any(s, needles)` |
| `Str::doesntContain($s, $needles, $ignoreCase)` | `str::doesnt_contain_any_with(s, needles, ignore_case)` |
| `Str::startsWith($s, $prefix)` | `str::starts_with(s, prefix)` |
| `Str::startsWith($s, $prefixes)` | `str::starts_with_any(s, prefixes)` |
| `Str::doesntStartWith($s, $prefix)` | `str::doesnt_start_with(s, prefix)` |
| `Str::doesntStartWith($s, $prefixes)` | `str::doesnt_start_with_any(s, prefixes)` |
| `Str::endsWith($s, $suffix)` | `str::ends_with(s, suffix)` |
| `Str::endsWith($s, $suffixes)` | `str::ends_with_any(s, suffixes)` |
| `Str::doesntEndWith($s, $suffix)` | `str::doesnt_end_with(s, suffix)` |
| `Str::doesntEndWith($s, $suffixes)` | `str::doesnt_end_with_any(s, suffixes)` |
| `Str::position($s, $n)` | `str::position(s, n)` |
| `Str::position($s, $n, $offset, $encoding)` | `str::position_with(s, n, offset, encoding)` |
| `Str::substr($s, $start)` | `str::substr(s, start)` |
| `Str::substr($s, $start, $length)` | `str::substr_with(s, start, length)` |
| `Str::substr($s, $start, $length, $encoding)` | `str::substr_encoded(s, start, length, encoding)` |
| `Str::substrCount($s, $n)` | `str::substr_count(s, n)` |
| `Str::substrCount($s, $n, $offset, $length)` | `str::substr_count_with(s, n, offset, length)` |
| `Str::substrReplace($s, $replacement)` | `str::substr_replace(s, replacement)` |
| `Str::substrReplace($s, $replacement, $offset, $length)` with strings and scalar offsets | `str::substr_replace_with(s, replacement, offset, length)` |
| `Str::substrReplace($s, $replacement, $offset, $length)` with array arguments | `str::substr_replace_values(&s, &replacement, &offset, &length)` using `PhpValue` |
| `Str::take($s, $limit)` | `str::take(s, limit)` |
| `Str::length($s)` | `str::length(s)` |
| `Str::length($s, $encoding)` | `str::length_with(s, encoding)` |
| `Str::excerpt($s, $phrase)` | `str::excerpt(s, phrase)` |
| `Str::excerpt($s, $phrase, ['radius' => $r, 'omission' => $o])` | `str::excerpt_with(s, phrase, r, o)` |
| `Str::finish($s, $cap)` | `str::finish(s, cap)` |
| `Str::start($s, $prefix)` | `str::start(s, prefix)` |
| `Str::wrap($s, $border)` | `str::wrap(s, border)` |
| `Str::wrap($s, $before, $after)` | `str::wrap_with(s, before, after)` |
| `Str::unwrap($s, $border)` | `str::unwrap(s, border)` |
| `Str::unwrap($s, $before, $after)` | `str::unwrap_with(s, before, after)` |
| `Str::is($pattern, $s)` | `str::is(pattern, s)` |
| `Str::is($pattern, $s, $ignoreCase)` | `str::is_with(pattern, s, ignore_case)` |
| `Str::is($patterns, $s)` | `str::is_any(patterns, s)` |
| `Str::is($patterns, $s, $ignoreCase)` | `str::is_any_with(patterns, s, ignore_case)` |
| `Str::isAscii($s)` | `str::is_ascii(s)` |
| `Str::isJson($s)` | `str::is_json(s)` |
| `Str::isUrl($s)` | `str::is_url(s)` |
| `Str::isUrl($s, $protocols)` | `str::is_url_with(s, protocols)` |
| `Str::isUuid($s)` | `str::is_uuid(s)` |
| `Str::isUuid($s, $version)` | `str::is_uuid_with(s, version)` using `UuidVersion::Number(n)`, `UuidVersion::Nil`, or `UuidVersion::Max` |
| `Str::isUlid($s)` | `str::is_ulid(s)` |
| `Str::counted($word, $count)` | `str::counted(word, count)` |
| `Str::parseCallback($callback)` | `str::parse_callback(callback)` |
| `Str::parseCallback($callback, $default)` | `str::parse_callback_with(callback, Some(default))` |

## Limits

- Rust text arguments take valid UTF-8. Callers handle PHP's mixed input coercions, including null haystacks and non-string values passed to the predicates. The array overload of `substrReplace` accepts typed PHP strings and integer offsets or lengths, with null for defaults.
- The explicit encoding helpers support UTF-8, UTF-16, UTF-32, UCS-2, UCS-4, and the PHP single-byte encodings (including aliases). Legacy multibyte and transfer encodings such as SJIS, Big5, UTF-7, and Base64 return `ErrorKind::Unsupported`.
- `is`, `excerpt` and `is_url` use UTF mode and Unicode character classes, as Laravel does. The bundled Rust PCRE2 10.46 uses Unicode 16.0. Nomad production PHP 8.4.27 uses PCRE2 10.44 with Unicode 15.0. Unicode 16 added U+1C89 and U+1C8A as a case pair, so Rust matches `is_with("Ᲊ*", "ᲊ", true)` and `excerpt("before ᲊ after", "Ᲊ")`. Production misses both. Rust also accepts `https://Ᲊ.example` because its URL pattern sees U+1C89 as a letter. Other Unicode property or case-folding changes and differences in PCRE resource limits can affect results.
- `is_url_with` treats the protocol list as raw PCRE alternatives per Laravel. PHP warnings for invalid expressions become a false result.
- `is_json` applies PHP's 512 depth argument, so at most 511 arrays and objects can be nested. It accepts numbers with exponents outside Rust floating-point range and validates surrogate pairs without decoding the document.
- `counted` uses the crate's English number and pluralization rules. Pass the length of a Rust collection for a PHP countable argument.
- The local PHP 8.4 and 8.5 oracle outputs are identical across the search cases.
