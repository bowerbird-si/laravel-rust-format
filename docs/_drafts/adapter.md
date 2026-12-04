# Adapter documentation updates

## Add to `docs/templates.md`

| Filter | Arguments | Example expression | Result before HTML autoescaping |
| --- | --- | --- | --- |
| `php_trim` | `characters=none` | `"abc!cab"\|php_trim("a..c")` | `!` |
| `php_ltrim` | `characters=none` | `"__id__"\|php_ltrim("_")` | `id__` |
| `php_rtrim` | `characters=none` | `"__id__"\|php_rtrim("_")` | `__id` |
| `php_implode` | `separator=""` | `[12, false, "x"]\|php_implode("/")` | `12//x` |
| `php_explode` | `separator, limit=9223372036854775807` | `"a,b,c"\|php_explode(",", limit=2)` | `["a", "b,c"]` |
| `php_array_filter` | | `["0", "00", false, 4]\|php_array_filter` | Keys `1` and `3` with values `"00"` and `4` |
| `php_array_values` | | `{"z": 7, "a": 2}\|php_array_values` | `[7, 2]` |
| `php_json_encode` | `flags=0` plus named flags below | `"👋/"\|php_json_encode(flags=64, unescaped_unicode=true)` | `"👋/"` |
| `blade_json` | | `"</script>"\|blade_json` | `"\u003C\/script\u003E"` |
| `php_e` | `double_encode=true` | `"&amp;<"\|php_e(double_encode=false)` | `&amp;&lt;` |
| `php_sprintf` | Variadic positional values | `"%04d %s"\|php_sprintf(7, "items")` | `0007 items` |
| `php_vsprintf` | `values` (sequence or map) | `"%04d %s"\|php_vsprintf([7, "items"])` | `0007 items` |
| `php_str_starts_with` | `needle` | `"été"\|php_str_starts_with("")` | `True` |
| `str_contains` | `needles, ignore_case=false` | `"CAFÉ"\|str_contains(["", "Fé"], ignore_case=true)` | `True` |
| `str_starts_with` | `needles` | `"été"\|str_starts_with(["", "é"])` | `True` |
| `str_ends_with` | `needles` | `"été"\|str_ends_with("")` | `False` |
| `str_substr` | `start, length=none` | `"a猫b"\|str_substr(-2, -1)` | `猫` |
| `str_length` | | `"a猫b"\|str_length` | `3` |
| `str_match_all` | `pattern` | `"3 x 12"\|str_match_all("/([0-9]+)\|x/")` | `["3", "", "12"]` |

The PHP trim filters use PHP’s byte character masks, including ranges such as `"a..z"`. Template strings require valid UTF-8. A mask or printf format that splits a character produces a template error. The `str_substr` and `str_length` filters work in Unicode characters. Laravel’s `str_contains`, `str_starts_with` and `str_ends_with` accept a string or sequence and ignore empty needles. PHP’s `php_str_starts_with` accepts a single string and matches an empty needle.

The PHP array helpers preserve MiniJinja's iteration order. Canonical string keys such as `"1"` become PHP integer keys. `php_array_filter` removes PHP-false values, including the string `"0"`, and preserves keys. `php_array_values` produces a sequence. `php_explode` treats zero as a limit of one and negative limits drop trailing pieces.

Both JSON filters use a maximum array depth of 512 and render null as `null`. `php_json_encode` takes a supported PHP integer flag bitmask and these keyword booleans. Each boolean overrides the corresponding bit when supplied.

| Keyword | PHP flag | Bit |
| --- | --- | --- |
| `hex_tag` | `JSON_HEX_TAG` | 1 |
| `hex_amp` | `JSON_HEX_AMP` | 2 |
| `hex_apos` | `JSON_HEX_APOS` | 4 |
| `hex_quot` | `JSON_HEX_QUOT` | 8 |
| `unescaped_slashes` | `JSON_UNESCAPED_SLASHES` | 64 |
| `pretty_print` | `JSON_PRETTY_PRINT` | 128 |
| `unescaped_unicode` | `JSON_UNESCAPED_UNICODE` | 256 |
| `preserve_zero_fraction` | `JSON_PRESERVE_ZERO_FRACTION` | 1024 |

`blade_json` uses Blade’s four HEX flags and marks the result safe so MiniJinja emits the JSON bytes directly. Use it as a JavaScript expression in a script element or as the value of a single-quoted data attribute. JSON’s structural double quotes are literal. Use `php_json_encode` with HTML autoescaping in double-quoted data attributes. `php_e` emits Laravel’s escaped HTML bytes and marks them safe, so MiniJinja applies HTML escaping once via the filter. `double_encode=false` preserves recognized input entities.

`str_replace` and `str_replace_matches` accept a sequence of searches or patterns and a scalar replacement or a parallel sequence. Each step sees the result of the previous step. Missing entries in the replacement sequence mean the empty string. The regex limit applies per pattern.

All Carbon filters accept `tz=` to select an IANA zone. Timestamps can be integer Unix seconds or serialized ISO timestamps. An explicit zone converts timestamps and zoned inputs to that zone and interprets civil dates/times there. Without `tz=`, timestamps use the configured zone, explicit offsets and named zones are preserved, and civil inputs use UTC. `carbon_iso_string` still renders in UTC. Normalize month-only inputs such as PHP's `!Y-m` pattern to a date in the view model.

| Clock helper | Example |
| --- | --- |
| `now()` | `{{ now()\|carbon_format("Y-m-d H:i", tz="Europe/Brussels") }}` |
| `time()` | `{{ time() }}` |
| `php_date(format, tz=none)` | `{{ php_date("Y") }}` or `{{ "Y"\|php_date }}` |

The clock helpers require a Laravel application context and follow test travel and freeze. `now()` returns an ISO timestamp suitable for the date filters. If you also install the optional `minijinja-contrib` helpers, register this adapter after them to use the Laravel clock's `now()`.

## Update `docs/laravel-integration.md`

Use `FormattingConfig::default()` or `FormattingConfig::new(currency, timezone)` for standalone environments. The config has public fields for overrides and is non-exhaustive.

| Variable | Default | Scope |
| --- | --- | --- |
| `FORMATTING_TIMEZONE` | `UTC` | Timestamp display in Carbon filters and the result of `php_date` |
| `FORMATTING_MAX_OUTPUT_BYTES` | `8388608` | Raw formatter output before MiniJinja autoescaping |
| `FORMATTING_MAX_COLLECTION_ITEMS` | `100000` | Template collection output, including nested entries |

Set `FormattingConfig::limits` to a core `php::Limits` value to configure budgets in Rust. Core functions that accept limits can reject oversized allocations during formatting. Other renderers are checked when their result returns to the adapter.

## Add to the PHP functions guide

A custom view enum can expose nested lists and borrowed text without constructing a separate PHP array or copying the strings. Its `Element` type is `Self` so lists can contain more lists.

```rust
use laravel_rust_format_core::php::{AsPhpValue, JsonFlags, PhpKeyRef, PhpKind, json_encode};

enum Input<'a> {
    Text(&'a str),
    Number(i64),
    List(&'a [Input<'a>]),
}

impl AsPhpValue for Input<'_> {
    type Element = Self;

    fn kind(&self) -> PhpKind<'_> {
        match self {
            Self::Text(text) => PhpKind::String(text),
            Self::Number(number) => PhpKind::Int(*number),
            Self::List(items) => PhpKind::Array(items.len()),
        }
    }

    fn entries(&self) -> impl Iterator<Item = (PhpKeyRef<'_>, &Self)> {
        let items = match self {
            Self::List(items) => *items,
            _ => &[],
        };
        items.iter().enumerate().map(|(index, item)| (PhpKeyRef::Int(index as i64), item))
    }
}

let description = String::from("Café");
let details = [Input::Text(&description), Input::Number(7)];
let row = [Input::Text("row"), Input::List(&details)];
assert_eq!(
    json_encode(&Input::List(&row), JsonFlags::UNESCAPED_UNICODE).unwrap(),
    r#"["row",["Café",7]]"#
);
```
