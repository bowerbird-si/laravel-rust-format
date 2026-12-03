# Strings

Import `laravel_rust_format_core::str` for the supported `Illuminate\Support\Str` helpers.

## Limit text by display width or by words

```rust
use laravel_rust_format_core::str::{self, Limit};

assert_eq!(str::limit("東京", 2), "東...");
assert_eq!(str::limit_with("東京は", 4, "…"), "東京…");
assert_eq!(
    Limit::new(8).end("…").preserve_words().apply("<b>Visit Lisbon</b>"),
    "Visit…",
);
assert_eq!(str::words("one, two three", 2), "one, two...");
assert_eq!(str::words_with("Visit Lisbon soon", 2, "…"), "Visit Lisbon…");
```

`limit` counts wide and fullwidth scalars as two. Every other scalar counts as one, including combining marks and joiners. The ending is added after truncation, outside the width budget. A fitting input is returned verbatim. On the truncation path, `preserve_words()` also strips tags, collapses runs of carriage returns and line feeds and tries to keep whole words. Use it for text layout. Apply escaping separately when rendering HTML.

`words` keeps up to the requested number of whitespace-delimited words. Both helpers default to `...`. Use the `_with` form for a different ending. `words_with` returns the input unchanged for a count of zero or above PCRE’s quantifier limit of 65,535.

## Case and headlines

```rust
use laravel_rust_format_core::str;

assert_eq!(str::upper("Straße ﬁ"), "STRASSE FI");
assert_eq!(str::lower("ΟΣ ΟΣΑ İ"), "ος οσα i\u{307}");
assert_eq!(str::title("ǆEMAL 1st"), "ǅemal 1St");
assert_eq!(str::ucfirst("élan"), "Élan");
assert_eq!(str::lcfirst("İSTANBUL"), "i\u{307}STANBUL");
assert_eq!(str::ucsplit("aLElan"), ["a", "L", "Elan"]);
assert_eq!(str::headline("emailNotificationSent"), "Email Notification Sent");
```

`title` follows mbstring’s title-case rules. `ucfirst` titlecases the initial scalar and `lcfirst` lowercases it, each leaving the rest alone. `ucsplit` returns borrowed slices split before uppercase letters. `headline` handles whitespace or splits a single word at uppercase boundaries, and recognizes hyphens and underscores.

## Transliteration and slugs

```rust
use laravel_rust_format_core::str::{self, Slug};

assert_eq!(str::ascii("Ünïcödé Straße"), "Unicode Strasse");
assert_eq!(str::ascii_with("Ärger", "DE-DE"), "Aerger");
assert_eq!(str::slug("Café Mañana & Co."), "cafe-manana-co");
assert_eq!(str::slug_with("São Tomé and Príncipe", "_"), "sao_tome_and_principe");
assert_eq!(
    Slug::new().separator("_").language(None).dictionary([("&", "and")])
        .apply("Café & 北京"),
    "café_and_北京",
);
```

`ascii` uses English transliteration tables. Give `ascii_with` a language code to select another table. `slug` defaults to English, a hyphen separator and an `@` → `at` dictionary entry. `Slug::language(None)` skips transliteration, so Unicode letters can survive. A custom dictionary replaces the default dictionary. For slugs used as permanent identifiers, keep the same language, separator and dictionary across deployments.

## English inflection

```rust
use laravel_rust_format_core::str;

assert_eq!(str::plural("city", 2), "cities");
assert_eq!(str::plural("city", -1.5), "city");
assert_eq!(str::pluralize("octopus"), "octopuses");
assert_eq!(str::singular("CHILDREN"), "CHILD");
assert_eq!(str::plural_studly("blogPost", 2), "blogPosts");
assert_eq!(str::plural_pascal("StepChild", 2), "StepChildren");
assert_eq!(str::plural_with_count("source", 1234), "1,234 sources");
```

`plural` follows Laravel’s count rule. It keeps the word as supplied when the absolute integer part of the count is one. Pass a collection’s length explicitly. `pluralize` supplies the default count of two. Use `plural_studly` or `plural_pascal` to inflect the final segment of a compound identifier. Use `plural_with_count` for PHP’s `Str::plural($value, $count, prependCount: true)`.

See [parity](parity.md) for the Unicode and PCRE versions behind these behaviors.
