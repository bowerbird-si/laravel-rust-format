use std::borrow::Cow;

use crate::{
    Error, Result,
    php::{AsPhpValue, PhpArray, PhpKey, PhpKeyRef, PhpKind, PhpValue, strval},
};

fn text(value: &(impl AsPhpValue + ?Sized)) -> Cow<'_, str> {
    match value.kind() {
        PhpKind::String(value) => Cow::Borrowed(value),
        _ => Cow::Owned(strval(value)),
    }
}

/// PHP's `strtr($string, $replace_pairs)`. Tries the longest key first at each position.
/// The inserted text is never searched again.
///
/// ```
/// use laravel_rust_format_core::php::{PhpArray, PhpKey, PhpValue, strtr};
/// let mut pairs = PhpArray::default();
/// pairs.insert(PhpKey::String("a".into()), PhpValue::String("!".into()));
/// pairs.insert(PhpKey::String("ab".into()), PhpValue::String("a".into()));
/// assert_eq!(strtr("aba", &pairs).unwrap(), "a!");
/// ```
pub fn strtr(value: &str, pairs: &(impl AsPhpValue + ?Sized)) -> Result<String> {
    let kind = pairs.kind();
    if !matches!(kind, PhpKind::Array(_)) {
        return Err(Error::new(
            crate::ErrorKind::TypeError,
            format!(
                "strtr(): Argument #2 ($from) must be of type array, {} given",
                super::type_name(kind)
            ),
        ));
    }
    let mut keys: Vec<_> = pairs
        .entries()
        .filter_map(|(key, value)| {
            let key = match key {
                PhpKeyRef::Int(key) => Cow::Owned(key.to_string()),
                PhpKeyRef::String("") => return None,
                PhpKeyRef::String(key) => Cow::Borrowed(key),
            };
            Some((key, text(value)))
        })
        .collect();
    Ok(replace_longest(value, &mut keys))
}

pub(crate) fn replace_longest(value: &str, keys: &mut [(impl AsRef<str>, impl AsRef<str>)]) -> String {
    keys.sort_unstable_by_key(|(key, _)| std::cmp::Reverse(key.as_ref().len()));
    let mut output = String::with_capacity(value.len());
    let mut remaining = value;
    while let Some(character) = remaining.chars().next() {
        if let Some((key, replacement)) = keys.iter().find(|(key, _)| remaining.starts_with(key.as_ref())) {
            output.push_str(replacement.as_ref());
            remaining = &remaining[key.as_ref().len()..];
        } else {
            output.push(character);
            remaining = &remaining[character.len_utf8()..];
        }
    }
    output
}

/// PHP's `str_replace($search, $replace, $subject, $count)`. Returns the transformed
/// string or array and the count. Array search terms are applied in order and can replace earlier output.
///
/// ```
/// use laravel_rust_format_core::php::{PhpValue, str_replace};
/// assert_eq!(str_replace("a", "ab", "aaa").unwrap(), (PhpValue::String("ababab".into()), 3));
/// ```
pub fn str_replace(
    search: &(impl AsPhpValue + ?Sized),
    replace: &(impl AsPhpValue + ?Sized),
    subject: &(impl AsPhpValue + ?Sized),
) -> Result<(PhpValue, usize)> {
    replace_values(search, replace, subject, false)
}

/// PHP's `str_ireplace($search, $replace, $subject, $count)`. Insensitivity applies to ASCII
/// bytes only and leaves nonmatching bytes in their original case.
///
/// ```
/// use laravel_rust_format_core::php::{PhpValue, str_ireplace};
/// assert_eq!(str_ireplace("aé", "!", "Aé aé AÉ").unwrap(), (PhpValue::String("! ! AÉ".into()), 2));
/// ```
pub fn str_ireplace(
    search: &(impl AsPhpValue + ?Sized),
    replace: &(impl AsPhpValue + ?Sized),
    subject: &(impl AsPhpValue + ?Sized),
) -> Result<(PhpValue, usize)> {
    replace_values(search, replace, subject, true)
}

fn replace_values(
    search: &(impl AsPhpValue + ?Sized),
    replace: &(impl AsPhpValue + ?Sized),
    subject: &(impl AsPhpValue + ?Sized),
    insensitive: bool,
) -> Result<(PhpValue, usize)> {
    let mut replacements = Vec::new();
    if matches!(search.kind(), PhpKind::Array(_)) {
        if matches!(replace.kind(), PhpKind::Array(_)) {
            let mut replace = replace.entries().map(|(_, value)| text(value));
            replacements.extend(
                search
                    .entries()
                    .map(|(_, key)| (text(key), replace.next().unwrap_or_default())),
            );
        } else {
            let replacement = text(replace);
            replacements.extend(
                search
                    .entries()
                    .map(|(_, key)| (text(key), Cow::Borrowed(replacement.as_ref()))),
            );
            return Ok(apply_replacements(&replacements, subject, insensitive));
        }
    } else {
        if matches!(replace.kind(), PhpKind::Array(_)) {
            let name = if insensitive { "str_ireplace" } else { "str_replace" };
            return Err(Error::new(
                crate::ErrorKind::TypeError,
                format!(
                    "{name}(): Argument #2 ($replace) must be of type string when argument #1 ($search) is a string"
                ),
            ));
        }
        replacements.push((text(search), text(replace)));
    }
    Ok(apply_replacements(&replacements, subject, insensitive))
}

fn apply_replacements(
    rules: &[(Cow<'_, str>, Cow<'_, str>)],
    subject: &(impl AsPhpValue + ?Sized),
    insensitive: bool,
) -> (PhpValue, usize) {
    let mut count = 0;
    let mut replace = |mut value: String| {
        for (search, replacement) in rules {
            if !search.is_empty() {
                value = replace_text(&value, search, replacement, insensitive, &mut count);
            }
        }
        PhpValue::String(value)
    };
    let output = if matches!(subject.kind(), PhpKind::Array(_)) {
        let mut array = PhpArray::default();
        for (key, value) in subject.entries() {
            let key = match key {
                PhpKeyRef::Int(key) => PhpKey::Int(key),
                PhpKeyRef::String(key) => PhpKey::String(key.into()),
            };
            array.push_entry(key, replace(text(value).into_owned()));
        }
        PhpValue::Array(array)
    } else {
        replace(text(subject).into_owned())
    };
    (output, count)
}

fn replace_text(value: &str, search: &str, replacement: &str, insensitive: bool, count: &mut usize) -> String {
    let mut remaining = value;
    let mut output = String::new();
    loop {
        let index = if insensitive {
            remaining
                .as_bytes()
                .windows(search.len())
                .position(|candidate| candidate.eq_ignore_ascii_case(search.as_bytes()))
        } else {
            remaining.find(search)
        };
        let Some(index) = index else {
            break;
        };
        output.push_str(&remaining[..index]);
        output.push_str(replacement);
        remaining = &remaining[index + search.len()..];
        *count += 1;
    }
    output.push_str(remaining);
    output
}
