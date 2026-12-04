//! PHP value coercion, comparison and array behavior against PHP.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use common::{
    V,
    php_values::{input, output, php_outcome},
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
                return php_outcome(array);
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

#[test]
fn inserts_one_hundred_thousand_distinct_keys_in_order() {
    use php::{AsPhpValue, PhpArray, PhpKey, PhpKeyRef, PhpValue};

    let mut array = PhpArray::default();
    for index in 0..50_000 {
        assert_eq!(array.insert(PhpKey::Int(index), PhpValue::Null), None);
        assert_eq!(
            array.insert(PhpKey::String(format!("key-{index}")), PhpValue::Null),
            None
        );
    }
    let mut clone = array.clone();
    assert_eq!(
        clone.insert(PhpKey::String("7".into()), PhpValue::Bool(true)),
        Some(PhpValue::Null)
    );
    assert_ne!(clone, array);
    {
        let mut entries = clone.entries();
        for index in 0..50_000 {
            let value = if index == 7 {
                PhpValue::Bool(true)
            } else {
                PhpValue::Null
            };
            assert_eq!(entries.next(), Some((PhpKeyRef::Int(index), &value)));
            assert_eq!(
                entries.next(),
                Some((PhpKeyRef::String(&format!("key-{index}")), &PhpValue::Null))
            );
        }
        assert!(entries.next().is_none());
    }
    assert_eq!(clone.append(PhpValue::Null).unwrap(), 50_000);
}
