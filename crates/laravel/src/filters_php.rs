use std::collections::HashMap;

use laravel::view::minijinja::value::{Kwargs, Rest, ValueKind};
use laravel::view::minijinja::{Environment, Error, Value};

use crate::filters::{
    Arguments, absent, add_filter, add_text_filter, check_output, core_error, invalid, named_error, text,
};
use crate::php::{self, AsPhpValue, JsonFlags, Limits, PhpArray, PhpKeyRef, PhpKind, PhpValue};

pub(super) fn register_php_filters(env: &mut Environment<'static>, limits: Limits) {
    for (name, trim, trim_mask) in [
        (
            "php_trim",
            php::trim as fn(&str) -> &str,
            php::trim_with as for<'a> fn(&'a str, &str) -> &'a [u8],
        ),
        ("php_ltrim", php::ltrim, php::ltrim_with),
        ("php_rtrim", php::rtrim, php::rtrim_with),
    ] {
        add_text_filter(env, limits, name, move |value, args| {
            let characters = args.optional("characters")?;
            args.finish()?;
            match characters {
                Some(mask) => std::str::from_utf8(trim_mask(value, mask))
                    .map(str::to_owned)
                    .map_err(|error| invalid("the PHP byte result is not valid UTF-8").with_source(error)),
                None => Ok(trim(value).to_owned()),
            }
        });
    }
    add_filter(env, limits, "php_implode", |value, args| {
        let separator = args.optional("separator")?.unwrap_or("");
        args.finish()?;
        php::implode(separator, &PhpInput::read(value.clone(), 0)?).map_err(core_error)
    });
    add_text_filter(env, limits, "php_explode", |value, args| {
        let separator = args.required("separator")?;
        let limit = args.optional("limit")?.unwrap_or(i64::MAX);
        args.finish()?;
        Ok(php::explode(separator, value, limit)
            .map_err(core_error)?
            .into_iter()
            .collect::<Value>())
    });
    for (name, transform) in [
        (
            "php_array_filter",
            php::array_filter as fn(&PhpInput) -> crate::Result<PhpArray>,
        ),
        ("php_array_values", php::array_values),
    ] {
        add_filter(env, limits, name, move |value, args| {
            args.finish()?;
            let array = transform(&PhpInput::read(value.clone(), 0)?).map_err(core_error)?;
            Ok(template_array(&array))
        });
    }

    // JSON encodes an explicit null as "null", including when rendering HTML.
    env.add_filter(
        "php_json_encode",
        move |value: Value, positional: Rest<Value>, keywords: Kwargs| {
            let encode = || {
                let mut args = Arguments::new(&positional, &keywords);
                let flags = json_flags(&mut args)?;
                args.finish()?;
                check_output(
                    Value::from(php::json_encode(&PhpInput::read(value, 0)?, flags).map_err(core_error)?),
                    limits,
                )
            };
            encode().map_err(|error| named_error("php_json_encode", error))
        },
    );
    env.add_filter(
        "blade_json",
        move |value: Value, positional: Rest<Value>, keywords: Kwargs| {
            let encode = || {
                Arguments::new(&positional, &keywords).finish()?;
                check_output(
                    Value::from_safe_string(
                        php::json_encode(&PhpInput::read(value, 0)?, JsonFlags::BLADE).map_err(core_error)?,
                    ),
                    limits,
                )
            };
            encode().map_err(|error| named_error("blade_json", error))
        },
    );
    add_filter(env, limits, "php_e", |value, args| {
        let double_encode = args.optional("double_encode")?.unwrap_or(true);
        args.finish()?;
        Ok(Value::from_safe_string(
            php::e_with(&PhpInput::read(value.clone(), 0)?, double_encode).map_err(core_error)?,
        ))
    });
    add_text_filter(env, limits, "php_str_starts_with", |value, args| {
        let needle: &str = args.required("needle")?;
        args.finish()?;
        Ok(value.starts_with(needle))
    });

    env.add_filter(
        "php_sprintf",
        move |format: Value, values: Rest<Value>, keywords: Kwargs| {
            let apply = || {
                Arguments::new(&[], &keywords).finish()?;
                if absent(&format) {
                    return Ok(Value::from(""));
                }
                let format = text(&format)?;
                let values = values
                    .0
                    .into_iter()
                    .map(|value| PhpInput::read(value, 0))
                    .collect::<Result<Vec<_>, _>>()?;
                let output = php::sprintf_with_limits(format, &values, limits).map_err(core_error)?;
                check_output(Value::from(output), limits)
            };
            apply().map_err(|error| named_error("php_sprintf", error))
        },
    );
    add_text_filter(env, limits, "php_vsprintf", move |format, args| {
        let values = args.required::<Value>("values")?;
        args.finish()?;
        let PhpInput::Array(entries) = PhpInput::read(values, 0)? else {
            return Err(invalid("expected a sequence or map"));
        };
        let values = entries.into_iter().map(|(_, item)| item).collect::<Vec<_>>();
        php::sprintf_with_limits(format, &values, limits).map_err(core_error)
    });
}

fn json_flags(args: &mut Arguments<'_>) -> Result<JsonFlags, Error> {
    let bits = args.optional::<u32>("flags")?.unwrap_or(0);
    let mut flags = JsonFlags::NONE;
    let mut supported = 0;
    for (name, bit, flag) in [
        ("hex_tag", 1, JsonFlags::HEX_TAG),
        ("hex_amp", 2, JsonFlags::HEX_AMP),
        ("hex_apos", 4, JsonFlags::HEX_APOS),
        ("hex_quot", 8, JsonFlags::HEX_QUOT),
        ("unescaped_slashes", 64, JsonFlags::UNESCAPED_SLASHES),
        ("pretty_print", 128, JsonFlags::PRETTY_PRINT),
        ("unescaped_unicode", 256, JsonFlags::UNESCAPED_UNICODE),
        ("preserve_zero_fraction", 1024, JsonFlags::PRESERVE_ZERO_FRACTION),
    ] {
        supported |= bit;
        if args.keyword::<bool>(name)?.unwrap_or(bits & bit != 0) {
            flags |= flag;
        }
    }
    if bits & !supported != 0 {
        return Err(invalid(format!("unsupported PHP JSON flags: {:#x}", bits & !supported)));
    }
    Ok(flags)
}

// MiniJinja yields owned value handles when iterating an object. Keep those handles so that
// AsPhpValue can borrow their strings and children instead of copying them into PHP strings.
enum PhpInput {
    Scalar(Value),
    Array(Vec<(Value, Self)>),
}

impl PhpInput {
    fn read(value: Value, depth: usize) -> Result<Self, Error> {
        match value.kind() {
            ValueKind::None | ValueKind::Undefined | ValueKind::Bool | ValueKind::Number | ValueKind::String => {
                Ok(Self::Scalar(value))
            }
            ValueKind::Seq | ValueKind::Map if depth == 512 => Err(invalid("PHP array nesting exceeded depth 512")),
            ValueKind::Seq => Ok(Self::Array(
                value
                    .try_iter()?
                    .enumerate()
                    .map(|(index, item)| Ok((Value::from(index), Self::read(item, depth + 1)?)))
                    .collect::<Result<_, Error>>()?,
            )),
            ValueKind::Map => {
                let keys = value.try_iter()?.collect::<Vec<_>>();
                let mut entries = Vec::new();
                let mut positions = HashMap::new();
                for key in &keys {
                    let normalized = php_key(key)?;
                    let item = Self::read(value.get_item(key)?, depth + 1)?;
                    let position = positions.entry(normalized).or_insert(entries.len());
                    if *position == entries.len() {
                        let key = match normalized {
                            PhpKeyRef::Int(key) => Value::from(key),
                            PhpKeyRef::String(_) => key.clone(),
                        };
                        entries.push((key, item));
                    } else {
                        entries[*position].1 = item;
                    }
                }
                Ok(Self::Array(entries))
            }
            kind => Err(invalid(format!("unsupported PHP template value of type {kind}"))),
        }
    }
}

impl AsPhpValue for PhpInput {
    type Element = Self;

    fn kind(&self) -> PhpKind<'_> {
        let value = match self {
            Self::Array(entries) => return PhpKind::Array(entries.len()),
            Self::Scalar(value) => value,
        };
        match value.kind() {
            ValueKind::Bool => PhpKind::Bool(value.is_true()),
            ValueKind::Number
                if value.is_integer()
                    && let Some(number) = value.as_i64() =>
            {
                PhpKind::Int(number)
            }
            ValueKind::Number => PhpKind::Float(f64::try_from(value.clone()).expect("validated MiniJinja number")),
            ValueKind::String => PhpKind::String(value.as_str().expect("validated MiniJinja string")),
            _ => PhpKind::Null,
        }
    }

    fn entries(&self) -> impl Iterator<Item = (PhpKeyRef<'_>, &Self)> {
        let entries = match self {
            Self::Scalar(_) => &[][..],
            Self::Array(entries) => entries.as_slice(),
        };
        entries
            .iter()
            .map(|(key, item)| (php_key(key).expect("normalized PHP key"), item))
    }
}

fn php_key(key: &Value) -> Result<PhpKeyRef<'_>, Error> {
    if let Some(key) = key.as_str() {
        return Ok(PhpKeyRef::from_string(key));
    }
    if key.is_integer()
        && let Some(key) = key.as_i64()
    {
        return Ok(PhpKeyRef::Int(key));
    }
    Err(invalid("expected a string or signed 64-bit integer map key"))
}

fn template_array(array: &PhpArray) -> Value {
    let entries = array.entries();
    if array
        .entries()
        .enumerate()
        .all(|(index, (key, _))| key == PhpKeyRef::Int(index as i64))
    {
        return entries.map(|(_, item)| template_value(item)).collect();
    }
    entries
        .map(|(key, item)| {
            let key = match key {
                PhpKeyRef::Int(key) => Value::from(key),
                PhpKeyRef::String(key) => Value::from(key),
            };
            (key, template_value(item))
        })
        .collect()
}

fn template_value(value: &PhpValue) -> Value {
    match value {
        PhpValue::Null => Value::from(()),
        PhpValue::Bool(value) => Value::from(*value),
        PhpValue::Int(value) => Value::from(*value),
        PhpValue::Float(value) => Value::from(*value),
        PhpValue::String(value) => Value::from(value.as_str()),
        PhpValue::Array(value) => template_array(value),
    }
}
