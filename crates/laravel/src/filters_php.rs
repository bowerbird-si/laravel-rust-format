use std::collections::HashMap;

use laravel::view::minijinja::value::{Kwargs, Rest, ValueKind};
use laravel::view::minijinja::{Environment, Error, Value};

use crate::filters::{
    Arguments, absent, add_filter, add_text_filter, check_output, core_error, invalid, named_error, text,
};
use crate::php::{self, AsPhpValue, JsonFlags, Limits, PhpArray, PhpKey, PhpKeyRef, PhpKind, PhpValue};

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
    add_filter(env, limits, "arr_join", move |value, args| {
        let glue = args.required("glue")?;
        let final_glue = args.optional("final_glue")?.unwrap_or("");
        args.finish()?;
        let items = PhpInput::read(value.clone(), 0)?;
        let output = crate::arr::join_with_limits(&items, glue, final_glue, limits).map_err(core_error)?;
        Ok(template_value(&output))
    });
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

    // Explicit null is a JSON value, even in an HTML template.
    for (name, defaults) in [
        ("php_json_encode", JsonFlags::NONE),
        ("blade_json", JsonFlags::BLADE),
        ("js_from", JsonFlags::NONE),
    ] {
        env.add_filter(name, move |value: Value, positional: Rest<Value>, keywords: Kwargs| {
            let encode = || {
                let mut args = Arguments::new(&positional, &keywords);
                let flags = json_flags(&mut args, defaults)?;
                let depth = args.optional("depth")?.unwrap_or(512);
                args.finish()?;
                let js = name == "js_from";
                let value = PhpInput::read_with_objects(value, 0, js)?;
                let output = if js {
                    crate::js::from(&value, flags, depth)
                } else {
                    php::json_encode_with(&value, flags, depth)
                }
                .map_err(core_error)?;
                let output = if name == "php_json_encode" {
                    Value::from(output)
                } else {
                    Value::from_safe_string(output)
                };
                check_output(output, limits)
            };
            encode().map_err(|error| named_error(name, error))
        });
    }
    for name in ["str_append", "str_prepend"] {
        env.add_filter(name, move |value: Value, parts: Rest<Value>, kwargs: Kwargs| {
            let concatenate = || {
                Arguments::new(&[], &kwargs).finish()?;
                if absent(&value) {
                    return Ok(Value::from(""));
                }
                let value = text(&value)?;
                let parts = parts
                    .0
                    .into_iter()
                    .map(|value| PhpInput::read(value, 0))
                    .collect::<Result<Vec<_>, _>>()?;
                let output = if name == "str_append" {
                    crate::str::append(value, &parts)
                } else {
                    crate::str::prepend(value, &parts)
                };
                check_output(Value::from(output), limits)
            };
            concatenate().map_err(|error| named_error(name, error))
        });
    }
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
        let PhpInput::Array(entries, _) = PhpInput::read(values, 0)? else {
            return Err(invalid("expected a sequence or map"));
        };
        let values = entries.into_iter().map(|(_, item)| item).collect::<Vec<_>>();
        php::sprintf_with_limits(format, &values, limits).map_err(core_error)
    });
}

fn json_flags(args: &mut Arguments<'_>, defaults: JsonFlags) -> Result<JsonFlags, Error> {
    let bits = args.optional::<i64>("flags")?;
    let mut flags = bits.map_or(defaults, |bits| JsonFlags::from_bits(bits as u32));
    for (name, bit) in [
        ("hex_tag", 1),
        ("hex_amp", 2),
        ("hex_apos", 4),
        ("hex_quot", 8),
        ("force_object", 16),
        ("numeric_check", 32),
        ("unescaped_slashes", 64),
        ("pretty_print", 128),
        ("unescaped_unicode", 256),
        ("partial_output_on_error", 512),
        ("preserve_zero_fraction", 1024),
        ("unescaped_line_terminators", 2048),
        ("invalid_utf8_ignore", 1 << 20),
        ("invalid_utf8_substitute", 1 << 21),
        ("throw_on_error", 1 << 22),
    ] {
        if let Some(enabled) = args.keyword::<bool>(name)? {
            if enabled {
                flags |= JsonFlags::from_bits(bit);
            } else {
                flags = flags.without(JsonFlags::from_bits(bit));
            }
        }
    }
    // A numeric mask replaces the defaults. Named overrides apply to either form.
    Ok(flags)
}

enum PhpInput {
    Scalar(PhpValue),
    String(Value),
    Array(Vec<(PhpKey, Self)>, bool),
}

impl PhpInput {
    fn read(value: Value, depth: usize) -> Result<Self, Error> {
        Self::read_with_objects(value, depth, false)
    }

    fn read_with_objects(value: Value, depth: usize, objects: bool) -> Result<Self, Error> {
        match value.kind() {
            ValueKind::None | ValueKind::Undefined => Ok(Self::Scalar(PhpValue::Null)),
            ValueKind::Bool => Ok(Self::Scalar(PhpValue::Bool(value.is_true()))),
            ValueKind::Number
                if value.is_integer()
                    && let Some(number) = value.as_i64() =>
            {
                Ok(Self::Scalar(PhpValue::Int(number)))
            }
            ValueKind::Number => Ok(Self::Scalar(PhpValue::Float(f64::try_from(value)?))),
            // Keep MiniJinja's handle so string inputs can be borrowed.
            ValueKind::String => Ok(Self::String(value)),
            ValueKind::Seq | ValueKind::Map if depth == 512 => Err(invalid("PHP array nesting exceeded depth 512")),
            ValueKind::Seq => Ok(Self::Array(
                value
                    .try_iter()?
                    .enumerate()
                    .map(|(index, item)| {
                        Ok((
                            PhpKey::Int(index as i64),
                            Self::read_with_objects(item, depth + 1, objects)?,
                        ))
                    })
                    .collect::<Result<_, Error>>()?,
                false,
            )),
            ValueKind::Map => {
                let keys = value.try_iter()?.collect::<Vec<_>>();
                let mut entries = Vec::new();
                let mut positions = HashMap::new();
                for key in &keys {
                    let normalized = php_key(key)?;
                    let item = Self::read_with_objects(value.get_item(key)?, depth + 1, objects)?;
                    let position = positions.entry(normalized).or_insert(entries.len());
                    if *position == entries.len() {
                        let key = match normalized {
                            PhpKeyRef::Int(key) => PhpKey::Int(key),
                            PhpKeyRef::String(key) => PhpKey::String(key.into()),
                        };
                        entries.push((key, item));
                    } else {
                        entries[*position].1 = item;
                    }
                }
                Ok(Self::Array(entries, objects))
            }
            kind => Err(invalid(format!("unsupported PHP template value of type {kind}"))),
        }
    }
}

impl AsPhpValue for PhpInput {
    type Element = Self;

    fn kind(&self) -> PhpKind<'_> {
        match self {
            Self::Array(entries, _) => PhpKind::Array(entries.len()),
            Self::Scalar(value) => value.kind(),
            Self::String(value) => value.as_str().map_or(PhpKind::Null, PhpKind::String),
        }
    }

    fn is_json_object(&self) -> bool {
        matches!(self, Self::Array(_, true))
    }

    fn entries(&self) -> impl Iterator<Item = (PhpKeyRef<'_>, &Self)> {
        let entries = match self {
            Self::Scalar(_) | Self::String(_) => &[][..],
            Self::Array(entries, _) => entries.as_slice(),
        };
        entries.iter().map(|(key, item)| {
            let key = match key {
                PhpKey::Int(key) => PhpKeyRef::Int(*key),
                PhpKey::String(key) => PhpKeyRef::String(key),
            };
            (key, item)
        })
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

pub(super) fn template_value(value: &PhpValue) -> Value {
    match value {
        PhpValue::Null => Value::from(()),
        PhpValue::Bool(value) => Value::from(*value),
        PhpValue::Int(value) => Value::from(*value),
        PhpValue::Float(value) => Value::from(*value),
        PhpValue::String(value) => Value::from(value.as_str()),
        PhpValue::Array(value) => template_array(value),
    }
}
