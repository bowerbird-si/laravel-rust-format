mod common;

use common::{
    V,
    php_values::{error_kind, input, output},
    run_group, unknown,
};
use laravel_rust_format_core::{
    Result,
    php::{self, PhpValue},
};

#[test]
fn php_values_match_php() {
    run_group("php_values", |case, _| {
        let value = input(case.arg(0));
        let result = match case.func.as_str() {
            "echo" => V::Str(php::echo(&value)),
            "boolval" => V::Bool(php::boolval(&value)),
            "intval" => V::Int(php::intval(&value)),
            "floatval" => V::Float(php::floatval(&value)),
            "strval" => V::Str(php::strval(&value)),
            "loose_eq" => V::Bool(php::loose_eq(&value, &input(case.arg(1)))),
            "loose_eq_self" => V::Bool(php::loose_eq(&value, &value)),
            "array_filter" | "array_values" | "array_append" | "filter_append" => {
                let array = (|| -> Result<V> {
                    let array = match case.func.as_str() {
                        "array_filter" | "filter_append" => php::array_filter(&value)?,
                        "array_values" => php::array_values(&value)?,
                        _ => {
                            let PhpValue::Array(array) = value else {
                                panic!("expected array")
                            };
                            array
                        }
                    };
                    let mut array = array;
                    for item in &case.args[1..] {
                        array.append(input(item))?;
                    }
                    Ok(output(&PhpValue::Array(array)))
                })();
                return error_kind(array, case, &["TypeError", "Error"]);
            }
            _ => return unknown(case),
        };
        Ok(result)
    });
}

#[cfg(feature = "serde_json")]
#[test]
fn json_value_adapts_without_owning() {
    use laravel_rust_format_core::php::{AsPhpValue, JsonFlags, PhpKeyRef, PhpKind};
    use serde_json::json;

    let value = json!({"01": 1.0, "4": u64::MAX, "list": [0, "0", true, null]});
    let key = PhpKeyRef::String("01");
    let (observed_key, decimal) = value.entries().find(|(k, _)| *k == key).unwrap();
    let PhpKeyRef::String(observed_key) = observed_key else {
        unreachable!()
    };
    let original_key = value.as_object().unwrap().get_key_value("01").unwrap().0;
    assert_eq!(observed_key.as_ptr(), original_key.as_ptr());
    assert!(matches!(decimal.kind(), PhpKind::Float(n) if n == 1.0));
    assert!(matches!(value["4"].kind(), PhpKind::Float(n) if n == u64::MAX as f64));
    assert!(value.entries().any(|(key, _)| key == PhpKeyRef::Int(4)));
    assert!(php::loose_eq(&value, &PhpValue::from(&value)));
    assert_eq!(
        php::json_encode(&value, JsonFlags::NONE),
        php::json_encode(&PhpValue::from(&value), JsonFlags::NONE)
    );
    assert_eq!(php::echo(&value["list"][2]), "1");
    assert_eq!(
        php::json_encode(&php::array_filter(&value["list"]).unwrap(), JsonFlags::NONE).unwrap(),
        r#"{"2":true}"#
    );
}
