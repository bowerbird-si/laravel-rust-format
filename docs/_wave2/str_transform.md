## Guide

The `str` module takes UTF-8 strings and follows Laravel 13's case and string transformations. Use the short calls for PHP defaults and the corresponding `_with` functions to pass options.

```rust
use laravel_rust_format_core::str::{
    CaseMode, Replacements, convert_case_with, mask_with, replace_many,
    snake, studly_with, to_base64, trim, word_wrap_with,
};

assert_eq!(snake("getHTTPResponse"), "get_h_t_t_p_response");
assert_eq!(studly_with("XML_parser", true), "XmlParser");
assert_eq!(convert_case_with("Straße", CaseMode::Fold), "strasse");
assert_eq!(mask_with("a🦋éb", "⭐!", 1, Some(-1)).unwrap(), "a⭐⭐b");
assert_eq!(replace_many(&["a", "b"], Replacements::Each(&["b", "c"]), "aba", true), "ccc");
assert_eq!(trim("\u{feff}hello\u{200b}"), "hello");
assert_eq!(word_wrap_with("猫鳥馬 犬", 2, "|", true).unwrap(), "猫鳥|馬|犬");
assert_eq!(to_base64("é"), "w6k=");
```

Replacement lists are ordered. Each search term sees the preceding replacements. `replace_array` handles separate replacements for individual occurrences of one term, while `swap` selects the longest matching term at each position and emits replacement text directly. For a PHP array of subject strings, apply the scalar function to each value and retain the array's keys in the caller.

Default trimming includes Laravel's invisible characters. A supplied charlist uses PHP's byte rules and supports ranges such as `a..z`. The `_with` trim functions take byte slices because a charlist can remove part of a UTF-8 encoding. Base64 decoding also returns bytes.

## Migrating

| PHP/Blade call | Rust call |
| --- | --- |
| `Str::camel($s)` | `str::camel(s)` |
| `Str::kebab($s)` | `str::kebab(s)` |
| `Str::snake($s, $delimiter)` | `str::snake(s)` or `str::snake_with(s, delimiter)` |
| `Str::studly($s, $normalize)` | `str::studly(s)` or `str::studly_with(s, normalize)` |
| `Str::pascal($s, $normalize)` | `str::pascal(s)` or `str::pascal_with(s, normalize)` |
| `Str::convertCase($s, $mode)` | `str::convert_case(s)` or `str::convert_case_with(s, mode)` |
| `Str::deduplicate($s, $characters)` | `str::deduplicate(s)` or `str::deduplicate_with(s, characters)` |
| `Str::mask($s, $char, $index, $length)` | `str::mask(s, ch, index)` or `str::mask_with(s, ch, index, length)` |
| `Str::numbers($s)` | `str::numbers(s)` |
| `Str::padBoth($s, $length, $pad)` | `str::pad_both(s, length)` or `str::pad_both_with(s, length, pad)` |
| `Str::padLeft($s, $length, $pad)` | `str::pad_left(s, length)` or `str::pad_left_with(s, length, pad)` |
| `Str::padRight($s, $length, $pad)` | `str::pad_right(s, length)` or `str::pad_right_with(s, length, pad)` |
| `Str::repeat($s, $times)` | `str::repeat(s, times)` |
| `Str::replace($search, $replace, $s, $caseSensitive)` | `str::replace(search, replacement, s)`, `str::replace_with(search, replacement, s, case_sensitive)` or `str::replace_many(searches, replacements, s, case_sensitive)` |
| `Str::replaceArray($search, $replace, $s)` | `str::replace_array(search, replacements, s)` |
| `Str::replaceFirst($search, $replace, $s)` | `str::replace_first(search, replacement, s)` |
| `Str::replaceLast($search, $replace, $s)` | `str::replace_last(search, replacement, s)` |
| `Str::replaceStart($search, $replace, $s)` | `str::replace_start(search, replacement, s)` |
| `Str::replaceEnd($search, $replace, $s)` | `str::replace_end(search, replacement, s)` |
| `Str::remove($search, $s, $caseSensitive)` | `str::remove(search, s)` or `str::remove_with(searches, s, case_sensitive)` |
| `Str::reverse($s)` | `str::reverse(s)` |
| `Str::swap($map, $s)` | `str::swap(pairs, s)` |
| `Str::squish($s)` | `str::squish(s)` |
| `Str::trim($s, $charlist)` | `str::trim(s)` or `str::trim_with(s.as_bytes(), charlist)` |
| `Str::ltrim($s, $charlist)` | `str::ltrim(s)` or `str::ltrim_with(s.as_bytes(), charlist)` |
| `Str::rtrim($s, $charlist)` | `str::rtrim(s)` or `str::rtrim_with(s.as_bytes(), charlist)` |
| `Str::ucwords($s, $separators)` | `str::ucwords(s)` or `str::ucwords_with(s, separators)` |
| `Str::wordCount($s, $characters)` | `str::word_count(s)` or `str::word_count_with(s, characters)` |
| `Str::wordWrap($s, $width, $break, $cut)` | `str::word_wrap(s)` or `str::word_wrap_with(s, width, line_break, cut)` |
| `Str::initials($s, $capitalize)` | `str::initials(s)` or `str::initials_with(s, capitalize)` |
| `Str::apa($s)` | `str::apa(s)` |
| `Str::transliterate($s, $unknown, $strict)` | `str::transliterate(s)`, `str::transliterate_with(s, unknown)` or `str::transliterate_strict(s, unknown, intl)` |
| `Str::toBase64($s)` | `str::to_base64(s)` |
| `Str::fromBase64($s, $strict)` | `str::from_base64(s)` or `str::from_base64_with(s, strict)` |
| `Str::flushCache()` | `str::flush_cache()` |

## Limits

- Case conversion and masking use UTF-8. These APIs do not expose mbstring's alternate encodings or PHP's implicit scalar coercions. Replacement helpers accept typed strings and slices, and `replace_array` accepts null entries through `Option<&str>`.
- `word_count` follows PHP's default C locale and treats custom characters as bytes. Unicode-aware reversal, masking, padding and wrapping count Unicode scalars.
- The production case profiles are PHP 8.4 mbstring with Unicode 16 and PCRE2 10.44 with Unicode 15. The local PHP builds link PCRE2 10.45 with Unicode 16, adding Garay lowercase matches to `ucwords` and Garay case equivalence to case-insensitive replacement. PHP 8.5 mbstring uses Unicode 17, including new Beria Erfe and double thorn mappings and different title boundaries around U+0295. The fixture runner adapts the known differences explicitly.
- Non-strict transliteration uses voku/portable-ascii 2.1.1 tables. Rust computes each call independently, so it follows the uncached PHP pipeline when a prior call would affect voku's warm map. Strict transliteration requires a caller-supplied ICU adapter configured for `NFKC; [:Nonspacing Mark:] Remove; NFKC; Any-Latin; Latin-ASCII;`. Production uses ICU 72. The adapter returns errors to Rust callers.
- `flush_cache` is a no-op. The casing transforms keep no mutable caches.
