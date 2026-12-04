## Guide

The `php-strings` feature exposes PHP 8.4 string helpers through `laravel_rust_format_core::php`. The string primitives take borrowed UTF-8. Helpers that take mixed or array operands use `AsPhpValue`, so a template engine can pass its own borrowed view of the values. The crate provides `PhpArray` and `PhpValue` when you need to construct these values in Rust.

```rust
use laravel_rust_format_core::php::{
    ENT_HTML5, ENT_QUOTES, Pad, e, htmlspecialchars_with, mb_str_pad_with, str_pad_with,
};

assert_eq!(e("<p>&amp;").unwrap(), "&lt;p&gt;&amp;amp;");
assert_eq!(
    htmlspecialchars_with("&AMP; &bogus; '", ENT_HTML5 | ENT_QUOTES, false),
    "&AMP; &amp;bogus; &apos;"
);
assert_eq!(str_pad_with("x", 2, "é", Pad::Right).unwrap(), [b'x', 0xc3]);
assert_eq!(mb_str_pad_with("x", 4, "猫犬", Pad::Both).unwrap(), "猫x猫犬");
```

Byte-oriented calls preserve PHP's output even when it splits a multibyte character. Use the byte result directly when writing to a byte stream, or try `std::str::from_utf8` or `String::from_utf8` at a UTF-8 boundary. The `mb_*` calls operate on UTF-8 scalars. `mb_strwidth` counts combining marks as one column and uses PHP's wide-character ranges.

`str_replace` and `str_ireplace` return the result and the replacement count. For multiple search terms, PHP applies each term to the output of the previous one. `strtr` with a replacement array matches the longest key first and skips rescanning the inserted text. `http_build_query` walks PHP array entries in insertion order. It drops null values and applies the numeric prefix to top-level integer keys only.

## Migrating

| PHP/Blade call | Rust call |
| --- | --- |
| `nl2br($s, $is_xhtml)` | `php::nl2br_with(s, is_xhtml)` or `php::nl2br(s)` |
| `str_pad($s, $n, $pad, $side)` | `php::str_pad_with(s, n, pad, side)` or `php::str_pad(s, n)` |
| `mb_str_pad($s, $n, $pad, $side, 'UTF-8')` | `php::mb_str_pad_with(s, n, pad, side)` or `php::mb_str_pad(s, n)` |
| `wordwrap($s, $width, $break, $cut)` | `php::wordwrap_with(s, width, line_break, cut)` or `php::wordwrap(s)` |
| `htmlspecialchars($s, $flags, 'UTF-8', $double)` | `php::htmlspecialchars_with(s, flags, double)` or `php::htmlspecialchars(s)` |
| `htmlspecialchars_decode($s, $flags)` | `php::htmlspecialchars_decode_with(s, flags)` or `php::htmlspecialchars_decode(s)` |
| `html_entity_decode($s, $flags, 'UTF-8')` | `php::html_entity_decode_with(s, flags)` or `php::html_entity_decode(s)` |
| `htmlentities($s, $flags, 'UTF-8', $double)` | `php::htmlentities_with(s, flags, double)` or `php::htmlentities(s)` |
| `e($value, $double)`, Blade `{{ $value }}` for scalar values | `php::e_with(&value, double)` or `php::e(&value)` |
| `strip_tags($s, $allowed)` | `php::strip_tags(s, &allowed)`, with `PhpValue::Null` for the default |
| `trim($s, $mask)` | `php::trim_with(s, mask)` or `php::trim(s)` |
| `ltrim($s, $mask)` | `php::ltrim_with(s, mask)` or `php::ltrim(s)` |
| `rtrim($s, $mask)` | `php::rtrim_with(s, mask)` or `php::rtrim(s)` |
| `str_repeat($s, $times)` | `php::str_repeat(s, times)` |
| `strrev($s)` | `php::strrev(s)` |
| `substr($s, $offset, $length)` | `php::substr(s, offset, length)`, with `None` to take the tail |
| `strlen($value)` | `php::strlen(&value)` |
| `mb_substr($s, $start, $length, 'UTF-8')` | `php::mb_substr(s, start, length)`, with `None` to take the tail |
| `mb_strlen($s, 'UTF-8')` | `php::mb_strlen(s)` |
| `mb_strwidth($s, 'UTF-8')` | `php::mb_strwidth(s)` |
| `mb_strimwidth($s, $start, $width, $marker, 'UTF-8')` | `php::mb_strimwidth(s, start, width, marker)` |
| `mb_str_split($s, $length, 'UTF-8')` | `php::mb_str_split(s, length)` |
| `str_word_count($s, 0, $characters)` | `php::str_word_count(s, characters)`, with `None` for the default mask |
| `strtr($s, $pairs)` | `php::strtr(s, &pairs)` |
| `str_replace($search, $replace, $subject, $count)` | `php::str_replace(&search, &replace, &subject)` |
| `str_ireplace($search, $replace, $subject, $count)` | `php::str_ireplace(&search, &replace, &subject)` |
| `addslashes($s)` | `php::addslashes(s)` |
| `stripslashes($s)` | `php::stripslashes(s)` |
| `quotemeta($s)` | `php::quotemeta(s)` |
| `urlencode($s)` | `php::urlencode(s)` |
| `rawurlencode($s)` | `php::rawurlencode(s)` |
| `urldecode($s)` | `php::urldecode(s)` |
| `rawurldecode($s)` | `php::rawurldecode(s)` |
| `http_build_query($data, $prefix, $separator, $mode)` | `php::http_build_query_with(&data, prefix, separator, mode)` or `php::http_build_query(&data)` |
| `base64_encode($s)` | `php::base64_encode(s)`, also accepts raw bytes |
| `base64_decode($s, $strict)` | `php::base64_decode_with(s, strict)` or `php::base64_decode(s)` |
| `bin2hex($s)` | `php::bin2hex(s)`, also accepts raw bytes |
| `crc32($s)` | `php::crc32(s)`, also accepts raw bytes |
| `implode($separator, $parts)` | `php::implode(separator, &parts)`, with `""` for PHP's implicit separator |
| `explode($separator, $s, $limit)` | `php::explode(separator, s, limit)`, with `i64::MAX` for PHP's default limit |

## Limits

- Borrowed `&str` input guarantees valid UTF-8. PHP's invalid-input handling via `ENT_SUBSTITUTE` and `ENT_IGNORE` has no effect on that input. HTML and mbstring use UTF-8. The caller supplies application defaults such as the query separator when they differ from PHP's standard defaults.
- `AsPhpValue` supplies UTF-8 scalars and arrays. The caller resolves Laravel Htmlable values, deferred displayable values and backed enums before calling `e`. Object properties and cyclic arrays are outside the query builder's array model.
- `str_word_count` uses PHP's C-locale rules and format 0. `strtr` supports the replacement array form. PHP warnings and deprecations, including malformed character-mask warnings and the negative-width deprecation in `mb_strimwidth`, have no Rust diagnostic.
- `md5` and `sha1` are outside this module's dependency-free scope. `crc32` returns the unsigned 32-bit checksum that 64-bit PHP exposes as a positive integer.
- The HTML entity and mbstring width data were measured against PHP 8.4.27. Local PHP 8.5.12 widens 157 additional scalars, including U+1FAEF, from one column to two. This affects width measurement and truncation. The Rust helpers use the PHP 8.4 widths. The production PHP 8.4 / ICU 72 fixtures are generated by the repository's CI.
