# Conformance: PHP is the oracle

Every function in this repository is tested against output that **PHP itself** generated. Nobody
writes expected output by hand.

```text
conformance/
├── cases/<group>.json            inputs: one case per call
├── php/functions/<group>.php     the PHP call for each function name in that group
├── php/generate.php              runs every case through PHP, writes expected/
├── expected/<runtime>/<group>.json  PHP's output, committed, with versions in a header
└── generate.sh                   regenerates expected/ for the local and pinned runtimes
```

`<runtime>` is `php<major>.<minor>-icu<major>`, for example `php8.4-icu72`. The Rust tests
(`crates/core/tests/conformance_<group>.rs`) run every case for every runtime directory present and
fail on any byte difference.

## Runtimes

| Runtime | Where | Status |
| --- | --- | --- |
| `php8.4-icu72` | `dunglas/frankenphp:1.13.1-php8.4-bookworm` (digest-pinned in `generate.sh`) | **Normative**: the production runtime this package was built for |
| `php8.4-icu76`, `php8.5-icu76` | Debian 13 `php8.4` / `php8.5` packages | Also checked; differences from the normative runtime are listed in `docs/parity.md` |

Only `Number` output depends on ICU. Everything else depends on PHP, Laravel, Carbon,
doctrine/inflector and voku/portable-ascii, whose versions are pinned in `php/composer.lock` and
recorded in every expected file.

## Adding a case

1. Add it to `cases/<group>.json`:

   ```json
   { "id": "rounds-half-up", "fn": "number_format", "args": [1.005, 2] }
   ```

   `id` is unique in the group. Add `"now": "2026-12-03T14:30:00Z"` to freeze the clock
   (`Carbon::setTestNow`) for that case, or set `now` once at the top of the file.
2. If `fn` is new, register it in `php/functions/<group>.php` and map it in the group's Rust test.
3. Run `conformance/generate.sh <group>` and commit the changed `expected/` files.
4. Run `cargo test`.

## The value format

Plain JSON means what it says: integers are PHP ints, numbers with a fraction or exponent are
floats; strings, booleans, null and lists are themselves. Anything JSON cannot say exactly is an
object with a `"t"` tag:

| Tagged value | Meaning |
| --- | --- |
| `{"t": "float", "v": "1.005", "bits": "3ff0147ae147ae14"}` | a float, exactly (the bits win) |
| `{"t": "float", "v": "NAN"}` (also `"INF"`, `"-INF"`, `"-0"`) | special floats, in cases |
| `{"t": "int", "v": "9223372036854775807"}` | an int written as a string |
| `{"t": "map", "v": [["key", 1], [4, 2]]}` | a PHP array with string or integer keys, in order |
| `{"t": "date", "v": "2026-03-29T03:00:00+02:00[Europe/Amsterdam]"}` | a `CarbonImmutable` (RFC 9557) |
| `{"t": "error", "class": "ValueError", "message": "…"}` | PHP threw |

Expected files always tag floats, so a test can tell `0.0` from `-0.0` and compare exact bits.

PHP applies normal array key conversion to tagged map inputs, so `"4"` and `4` address the
same key. Expected map keys retain the type PHP stored. Arrays with sequential keys starting
at zero are encoded as JSON lists.

Run `python3 conformance/tools/php_values.py` to regenerate the seeded PHP value, `sprintf`
and JSON cases, then run `conformance/generate.sh php_values php_sprintf php_json`.
