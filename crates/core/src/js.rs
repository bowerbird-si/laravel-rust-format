//! Laravel's `Illuminate\Support\Js` expression encoder.

use crate::Result;
use crate::php::{AsPhpValue, JsonFlags, PhpKind, json_encode_with};

/// Laravel's `Js::from($value, $flags, $depth)->toHtml()` and Blade's `@js`.
///
/// The expression is suitable for a script element with the default flags. Render it
/// with HTML autoescaping when putting it inside an HTML attribute. Supplying
/// `UNESCAPED_LINE_TERMINATORS` can leave literal line separators in string literals.
///
/// ```
/// use laravel_rust_format_core::{js, php::{JsonFlags, PhpArray, PhpValue}};
/// assert_eq!(js::from("</script>", JsonFlags::NONE, 512).unwrap(), r"'\u003C\/script\u003E'");
/// let mut list = PhpArray::default();
/// list.append(PhpValue::Int(1)).unwrap();
/// list.append(PhpValue::Int(2)).unwrap();
/// assert_eq!(js::from(&list, JsonFlags::NONE, 512).unwrap(), "JSON.parse('[1,2]')");
/// ```
pub fn from(value: &(impl AsPhpValue + ?Sized), flags: JsonFlags, depth: i64) -> Result<String> {
    let flags = flags | JsonFlags::BLADE | JsonFlags::UNESCAPED_UNICODE | JsonFlags::THROW_ON_ERROR;
    let json = json_encode_with(value, flags | JsonFlags::INVALID_UTF8_SUBSTITUTE, depth)?;
    if matches!(value.kind(), PhpKind::String(_)) {
        // Laravel strips one byte on either side even when NUMERIC_CHECK emitted a number.
        return Ok(format!("'{}'", json.get(1..json.len().saturating_sub(1)).unwrap_or("")));
    }
    if json != "[]" && json != "{}" && json.starts_with(['"', '[', '{']) {
        let literal = json_encode_with(json.as_str(), flags, 512)?;
        return Ok(format!("JSON.parse('{}')", &literal[1..literal.len() - 1]));
    }
    Ok(json)
}
