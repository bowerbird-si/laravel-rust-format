use laravel_rust_format_core::{
    ErrorKind,
    php::{AsPhpValue, PhpArray, PhpKey, PhpKeyRef, PhpValue},
};

use super::{Case, Outcome, V};

pub fn input(value: &V) -> PhpValue {
    match value {
        V::Null => PhpValue::Null,
        V::Bool(value) => PhpValue::Bool(*value),
        V::Int(value) => PhpValue::Int(*value),
        V::Float(value) => PhpValue::Float(*value),
        V::Str(value) => PhpValue::String(value.clone()),
        V::List(values) => {
            let mut array = PhpArray::default();
            for value in values {
                array.append(input(value)).unwrap();
            }
            PhpValue::Array(array)
        }
        V::Map(values) => {
            let mut array = PhpArray::default();
            for (key, value) in values {
                array.insert(key.clone(), input(value));
            }
            PhpValue::Array(array)
        }
        _ => panic!("unsupported fixture argument {value:?}"),
    }
}

pub fn output(value: &PhpValue) -> V {
    match value {
        PhpValue::Null => V::Null,
        PhpValue::Bool(value) => V::Bool(*value),
        PhpValue::Int(value) => V::Int(*value),
        PhpValue::Float(value) => V::Float(*value),
        PhpValue::String(value) => V::Str(value.clone()),
        PhpValue::Array(array) => {
            let list = array
                .entries()
                .enumerate()
                .all(|(i, (key, _))| key == PhpKeyRef::Int(i as i64));
            if list {
                V::List(array.entries().map(|(_, item)| output(item)).collect())
            } else {
                V::Map(
                    array
                        .entries()
                        .map(|(key, item)| {
                            let key = match key {
                                PhpKeyRef::Int(key) => PhpKey::Int(key),
                                PhpKeyRef::String(key) => PhpKey::String(key.into()),
                            };
                            (key, output(item))
                        })
                        .collect(),
                )
            }
        }
    }
}

pub fn error_kind(result: laravel_rust_format_core::Result<V>, case: &Case, php_classes: &[&str]) -> Outcome {
    match result {
        Ok(value) => Ok(value),
        Err(error) => {
            // The public Rust API groups these PHP exceptions into one error kind.
            let V::Error { class, .. } = &case.out else {
                return Err(error.to_string());
            };
            assert!(
                php_classes.contains(&class.as_str()),
                "unexpected PHP error class {class}"
            );
            assert_eq!(error.kind(), ErrorKind::InvalidArgument);
            Ok(V::Error {
                class: class.clone(),
                message: error.to_string(),
            })
        }
    }
}
