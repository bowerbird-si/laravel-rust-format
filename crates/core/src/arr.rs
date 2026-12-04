//! Laravel array and collection joining, using PHP string conversion.
//!
//! | Rust | Laravel |
//! | --- | --- |
//! | [`join`], [`join_with`] | `Arr::join($array, $glue, $finalGlue = '')` |
//! | [`collection_join`], [`collection_join_with`] | `$collection->join($glue, $finalGlue = '')` |

use std::borrow::Cow;

use crate::php::{AsPhpValue, Limits, PhpKeyRef, PhpKind, PhpValue, implode, strval, strval_cow, try_owned_value};
use crate::{Error, ErrorKind, Result};

/// Laravel's `Arr::join($array, $glue)`. Keys are ignored and values use PHP string conversion.
///
/// ```
/// use laravel_rust_format_core::{arr, php::{PhpArray, PhpValue}};
/// let mut parts = PhpArray::default();
/// parts.append(PhpValue::Int(12)).unwrap();
/// parts.append(PhpValue::Bool(false)).unwrap();
/// assert_eq!(arr::join(&parts, "/").unwrap(), "12/");
/// ```
pub fn join(array: &(impl AsPhpValue + ?Sized), glue: &str) -> Result<String> {
    implode(glue, array)
}

/// Laravel's `Arr::join($array, $glue, $finalGlue)`.
///
/// An empty final glue uses the normal glue throughout. A nonempty final glue with exactly one
/// item returns that item as-is, so the return type is a PHP value.
///
/// ```
/// use laravel_rust_format_core::{arr, php::{PhpArray, PhpValue}};
/// let mut parts = PhpArray::default();
/// parts.append(PhpValue::Int(12)).unwrap();
/// assert_eq!(arr::join_with(&parts, ", ", " and ").unwrap(), PhpValue::Int(12));
/// parts.append(PhpValue::Int(13)).unwrap();
/// assert_eq!(arr::join_with(&parts, ", ", " and ").unwrap(), PhpValue::String("12 and 13".into()));
/// ```
pub fn join_with(array: &(impl AsPhpValue + ?Sized), glue: &str, final_glue: &str) -> Result<PhpValue> {
    join_with_limits(array, glue, final_glue, Limits::UNLIMITED)
}

/// Laravel's `Arr::join($array, $glue, $finalGlue)` with a byte ceiling on assembled strings.
///
/// ```
/// use laravel_rust_format_core::{arr, php::{Limits, PhpArray, PhpValue}};
/// let mut parts = PhpArray::default();
/// parts.append(PhpValue::Int(12)).unwrap();
/// assert!(arr::join_with_limits(&parts, ", ", "", Limits::new(1, 0)).is_err());
/// ```
pub fn join_with_limits(
    array: &(impl AsPhpValue + ?Sized),
    glue: &str,
    final_glue: &str,
    limits: Limits,
) -> Result<PhpValue> {
    join_items(array, glue, final_glue, limits, false)
}

/// Laravel's `$collection->join($glue)`.
///
/// If the first item is an array, Laravel treats the glue as a field path and concatenates
/// that field from each item. A missing field contributes an empty string.
///
/// ```
/// use laravel_rust_format_core::{arr, php::PhpArray};
/// assert_eq!(arr::collection_join(&PhpArray::default(), ", ").unwrap(), "");
/// ```
pub fn collection_join(items: &(impl AsPhpValue + ?Sized), glue: &str) -> Result<String> {
    join_items(items, glue, "", Limits::UNLIMITED, true).map(|result| match result {
        PhpValue::String(text) => text,
        item => strval(&item),
    })
}

/// Laravel's `$collection->join($glue, $finalGlue)`.
///
/// With nonempty final glue and multiple items, the collection joins the prefix using its
/// collection rules, then appends the final glue and the string conversion of the last item.
/// A singleton with nonempty final glue is returned as-is.
///
/// ```
/// use laravel_rust_format_core::{arr, php::{PhpArray, PhpValue}};
/// let mut items = PhpArray::default();
/// items.append(PhpValue::Bool(true)).unwrap();
/// assert_eq!(arr::collection_join_with(&items, ", ", " and ").unwrap(), PhpValue::Bool(true));
/// ```
pub fn collection_join_with(items: &(impl AsPhpValue + ?Sized), glue: &str, final_glue: &str) -> Result<PhpValue> {
    join_items(items, glue, final_glue, Limits::UNLIMITED, true)
}

fn join_items(
    items: &(impl AsPhpValue + ?Sized),
    glue: &str,
    final_glue: &str,
    limits: Limits,
    collection: bool,
) -> Result<PhpValue> {
    let PhpKind::Array(len) = items.kind() else {
        return Err(Error::new(
            ErrorKind::TypeError,
            "Laravel join expects an array of values",
        ));
    };
    let mut entries = items.entries().map(|(_, item)| item).peekable();
    if len == 1
        && !final_glue.is_empty()
        && let Some(item) = entries.next()
    {
        return try_owned_value(item);
    }
    let pluck = collection
        && entries
            .peek()
            .is_some_and(|item| matches!(item.kind(), PhpKind::Array(_)));
    let mut output = String::new();
    for (index, item) in entries.enumerate() {
        let is_final = index != 0 && index + 1 == len && !final_glue.is_empty();
        let separator = if index == 0 {
            ""
        } else if is_final {
            final_glue
        } else if pluck {
            ""
        } else {
            glue
        };
        let text = if pluck && !is_final {
            field_text(item, glue.split('.'))?
        } else {
            strval_cow(item)
        };
        limits.check_growth(output.len(), separator.len())?;
        limits.check_growth(output.len() + separator.len(), text.len())?;
        output.push_str(separator);
        output.push_str(&text);
    }
    Ok(PhpValue::String(output))
}

// Derived from Laravel's data_get (illuminate/collections 13.45.0, MIT). A wildcard
// returns an array. A remaining {first} or {last} lookup can still fail before conversion.
fn field_text<'a, T: AsPhpValue<Element = T> + ?Sized>(
    mut item: &'a T,
    mut segments: std::str::Split<'_, char>,
) -> Result<Cow<'a, str>> {
    while let Some(segment) = segments.next() {
        if !matches!(item.kind(), PhpKind::Array(_)) {
            if matches!(segment, "{first}" | "{last}") {
                return Err(Error::invalid_argument(
                    "Items cannot be represented by a scalar value.",
                ));
            }
            return Ok(Cow::Borrowed(""));
        }
        let next = match segment {
            "*" => {
                if segments.clone().any(|part| matches!(part, "{first}" | "{last}")) {
                    for (_, child) in item.entries() {
                        field_text(child, segments.clone())?;
                    }
                }
                return Ok(Cow::Borrowed("Array"));
            }
            "{first}" => item.entries().next(),
            "{last}" => item.entries().last(),
            segment => {
                let key = PhpKeyRef::from_string(match segment {
                    r"\*" => "*",
                    r"\{first}" => "{first}",
                    r"\{last}" => "{last}",
                    _ => segment,
                });
                item.entries().find(|&(candidate, _)| candidate == key)
            }
        };
        let Some((_, child)) = next else {
            return Ok(Cow::Borrowed(""));
        };
        item = child;
    }
    Ok(strval_cow(item))
}
