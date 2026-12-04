//! PHP formatted string and byte output against PHP.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use std::fmt::Write as _;

use common::{
    V,
    php_values::{input, php_outcome},
    run_group, unknown,
};
use laravel_rust_format_core::php;

#[test]
fn php_sprintf_matches_php() {
    run_group("php_sprintf", |case, runtime| {
        let format = case.arg(0).str();
        // PHP 8.5 treats a bare dot as zero precision on float conversions.
        // Test that runtime's output through the equivalent explicit PHP 8.4 format.
        let explicit;
        let format = match format.as_bytes() {
            [
                b'%',
                b'.',
                spec @ (b'e' | b'E' | b'f' | b'F' | b'g' | b'G' | b'h' | b'H'),
            ] if runtime.php_minor == 5 => {
                explicit = format!("%.0{}", char::from(*spec));
                &explicit
            }
            _ => format,
        };
        let args: Vec<_> = case.args[1..].iter().map(input).collect();
        let result = match case.func.as_str() {
            "sprintf" => php::sprintf(format, &args).map(V::Str),
            "sprintf_bytes" => php::sprintf_bytes(format, &args).map(|bytes| {
                let mut hex = String::new();
                for byte in bytes {
                    write!(hex, "{byte:02x}").unwrap();
                }
                V::Str(hex)
            }),
            _ => return unknown(case),
        };
        php_outcome(result)
    });
}
