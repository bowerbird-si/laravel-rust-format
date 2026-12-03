# PHP functions

Import `laravel_rust_format_core::php` for PHP core behavior. Use [`str`](strings.md) for Laravel’s Unicode string helpers and [`number`](numbers.md) for Laravel’s English number helpers.

## Rounding and printing

```rust
use laravel_rust_format_core::php;

assert_eq!(php::number_format(1.005, 2), "1.01");
assert_eq!(php::number_format(1234.5, -2), "1,200");
assert_eq!(php::number_format_with(1234.5, 2, ",", "\u{202f}"), "1\u{202f}234,50");
assert_eq!(php::round(1.005, 2), 1.01);
assert_eq!(php::round(-0.4, 0).to_bits(), (-0.0_f64).to_bits());
assert_eq!(php::echo(0.1 + 0.2), "0.3");
assert_eq!(php::echo(1e14), "1.0E+14");
```

| PHP call | Rust API | Return and behavior |
| --- | --- | --- |
| `number_format($n, $decimals)` | `php::number_format(n, decimals)` | String. Ties round away from zero. Negative precision rounds to the left of the decimal point. |
| `number_format($n, $decimals, $point, $sep)` | `php::number_format_with(n, decimals, point, sep)` | String. Separators are inserted literally and may be empty. |
| `round($n, $precision)` | `php::round(n, precision)` | `f64`, with PHP’s default half-away-from-zero mode. |
| `echo $n`, `(string) $n` | `php::echo(n)` | String. Floats use PHP’s default `precision=14`, including its exponent spelling and signed zero. Integers keep their digits. |

For a Blade expression that printed a rounded number, compose `php::echo(php::round(n, precision))`. Keep the `f64` from `round` when you need to do more arithmetic.

## ASCII case

```rust
use laravel_rust_format_core::{php, str};

assert_eq!(php::ucfirst("élan"), "élan");
assert_eq!(str::ucfirst("élan"), "Élan");
assert_eq!(php::lcfirst("HELLO"), "hELLO");
assert_eq!(php::ucwords("one-two\tthree"), "One-two\tThree");
assert_eq!(php::ucwords_with("one-two three", "-"), "One-Two three");
assert_eq!(php::strtolower("CAFÉ"), "cafÉ");
assert_eq!(php::strtoupper("café"), "CAFé");
```

`ucfirst` and `lcfirst` act on the initial ASCII letter. `ucwords` also acts after whitespace delimiters. Pass custom delimiter bytes or ranges such as `0..9` to `ucwords_with`. `strtolower` and `strtoupper` act throughout the string. All five preserve non-ASCII UTF-8 bytes.
