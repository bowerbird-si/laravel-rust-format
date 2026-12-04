mod common;

use common::{
    V,
    php_values::{error_kind, input},
    run_group, unknown,
};
use laravel_rust_format_core::php::{self, JsonFlags, PhpArray, PhpValue};

#[test]
fn php_json_matches_php() {
    run_group("php_json", |case, _| {
        let (value, flags) = match case.func.as_str() {
            "json_encode" => (input(case.arg(0)), flags(case.arg(1).int())),
            "json_depth" => {
                let mut value = PhpValue::Null;
                for _ in 0..case.arg(0).int() {
                    let mut array = PhpArray::default();
                    array.append(value).unwrap();
                    value = PhpValue::Array(array);
                }
                (value, JsonFlags::NONE)
            }
            _ => return unknown(case),
        };
        error_kind(php::json_encode(&value, flags).map(V::Str), case, &["JsonException"])
    });
}

fn flags(bits: i64) -> JsonFlags {
    let mut flags = JsonFlags::NONE;
    for (bit, flag) in [
        (1, JsonFlags::HEX_TAG),
        (2, JsonFlags::HEX_AMP),
        (4, JsonFlags::HEX_APOS),
        (8, JsonFlags::HEX_QUOT),
        (64, JsonFlags::UNESCAPED_SLASHES),
        (128, JsonFlags::PRETTY_PRINT),
        (256, JsonFlags::UNESCAPED_UNICODE),
        (1024, JsonFlags::PRESERVE_ZERO_FRACTION),
    ] {
        if bits & bit != 0 {
            flags |= flag;
        }
    }
    flags
}
