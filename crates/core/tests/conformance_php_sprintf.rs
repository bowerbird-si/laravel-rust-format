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
            "sprintf_bytes" => php::sprintf_bytes(format, &args).map(|bytes| V::Str(hex(&bytes))),
            "printf" | "vprintf" => {
                let mut out = String::new();
                let result = if case.func == "printf" {
                    php::printf(&mut out, format, &args)
                } else {
                    php::vprintf(&mut out, format, &args[0])
                };
                if result.is_err() {
                    assert!(out.is_empty());
                }
                result.map(|length| written(out.as_bytes(), length))
            }
            "fprintf" => {
                let mut out = Vec::new();
                php::fprintf(&mut out, format, &args).map(|length| written(&out, length))
            }
            _ => return unknown(case),
        };
        php_outcome(result)
    });
}

fn hex(bytes: &[u8]) -> String {
    let mut hex = String::new();
    for byte in bytes {
        write!(hex, "{byte:02x}").unwrap();
    }
    hex
}

fn written(bytes: &[u8], length: usize) -> V {
    V::List(vec![V::Str(hex(bytes)), V::Int(length.try_into().unwrap())])
}

#[test]
fn sink_errors_and_non_utf8_are_reported() {
    struct Rejects;

    impl std::fmt::Write for Rejects {
        fn write_str(&mut self, _: &str) -> std::fmt::Result {
            Err(std::fmt::Error)
        }
    }

    assert_eq!(
        php::printf(&mut Rejects, "%d", &[42]).unwrap_err().kind(),
        laravel_rust_format_core::ErrorKind::WriteFailed,
    );
    let mut output = String::from("before");
    assert!(php::printf(&mut output, "%c", &[255]).is_err());
    assert_eq!(output, "before");
}
