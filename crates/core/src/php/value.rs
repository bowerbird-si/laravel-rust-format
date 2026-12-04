use std::collections::HashMap;

use crate::{Error, PhpNumber, Result};

/// An owned PHP value in the supported scalar and array types.
///
/// ```
/// use laravel_rust_format_core::php::{PhpValue, strval};
/// assert_eq!(strval(&PhpValue::Bool(true)), "1");
/// ```
#[derive(Debug, Clone, PartialEq)]
pub enum PhpValue {
    /// PHP `null`.
    Null,
    /// PHP `bool`.
    Bool(bool),
    /// A signed 64-bit PHP `int`.
    Int(i64),
    /// A PHP `float` (IEEE 754 double).
    Float(f64),
    /// A PHP string represented as UTF-8.
    String(String),
    /// An ordered PHP array.
    Array(PhpArray),
}

/// A stored PHP array key, either an integer or a UTF-8 string.
///
/// ```
/// use laravel_rust_format_core::php::{PhpArray, PhpKey, PhpValue};
/// let mut array = PhpArray::default();
/// array.insert(PhpKey::String("-5".into()), PhpValue::Null);
/// assert_eq!(array.append(PhpValue::Bool(true)).unwrap(), -4);
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum PhpKey {
    /// An integer key.
    Int(i64),
    /// A string key. Insertion normalizes canonical decimal integers.
    String(String),
}

/// The borrowed form of a PHP array key.
///
/// ```
/// use laravel_rust_format_core::php::PhpKeyRef;
/// assert_eq!(PhpKeyRef::from_string("1"), PhpKeyRef::Int(1));
/// assert_eq!(PhpKeyRef::from_string("01"), PhpKeyRef::String("01"));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PhpKeyRef<'a> {
    /// An integer key.
    Int(i64),
    /// A borrowed string key.
    String(&'a str),
}

impl<'a> PhpKeyRef<'a> {
    /// Applies PHP's array key conversion to a string.
    ///
    /// ```
    /// use laravel_rust_format_core::php::PhpKeyRef;
    /// assert_eq!(PhpKeyRef::from_string("-0"), PhpKeyRef::String("-0"));
    /// ```
    pub fn from_string(key: &'a str) -> Self {
        if let Ok(int) = key.parse::<i64>()
            && (key == "0" || !key.strip_prefix('-').unwrap_or(key).starts_with(['0', '+']))
        {
            Self::Int(int)
        } else {
            Self::String(key)
        }
    }

    fn into_owned(self) -> PhpKey {
        match self {
            Self::Int(key) => PhpKey::Int(key),
            Self::String(key) => PhpKey::String(key.into()),
        }
    }
}

impl PhpKey {
    fn borrowed(&self) -> PhpKeyRef<'_> {
        match self {
            Self::Int(key) => PhpKeyRef::Int(*key),
            Self::String(key) => PhpKeyRef::String(key),
        }
    }

    fn normalized(self) -> Self {
        match self.borrowed() {
            PhpKeyRef::String(key) => match PhpKeyRef::from_string(key) {
                PhpKeyRef::Int(key) => Self::Int(key),
                PhpKeyRef::String(_) => self,
            },
            _ => self,
        }
    }
}

/// A PHP array with unique keys in insertion order.
///
/// Updating a key keeps its position. The first integer key may start the append sequence
/// below zero, as in PHP 8.3 and later.
///
/// ```
/// use laravel_rust_format_core::php::{AsPhpValue, PhpArray, PhpKey, PhpKeyRef, PhpValue};
/// let mut array = PhpArray::default();
/// array.insert(PhpKey::String("01".into()), PhpValue::Bool(true));
/// array.insert(PhpKey::String("1".into()), PhpValue::Bool(false));
/// assert_eq!(array.entries().map(|(key, _)| key).collect::<Vec<_>>(),
///            [PhpKeyRef::String("01"), PhpKeyRef::Int(1)]);
/// ```
#[derive(Debug, Clone, Default)]
pub struct PhpArray {
    entries: Vec<(PhpKey, PhpValue)>,
    greatest_int: Option<i64>,
    positions: HashMap<PhpKey, usize>,
}

impl PartialEq for PhpArray {
    fn eq(&self, other: &Self) -> bool {
        self.entries == other.entries
    }
}

impl PhpArray {
    /// Assigns `$array[$key] = $value` and returns the previous value, if any.
    ///
    /// ```
    /// use laravel_rust_format_core::php::{PhpArray, PhpKey, PhpValue};
    /// let mut array = PhpArray::default();
    /// array.insert(PhpKey::Int(1), PhpValue::Null);
    /// assert_eq!(array.insert(PhpKey::String("1".into()), PhpValue::Int(5)), Some(PhpValue::Null));
    /// ```
    pub fn insert(&mut self, key: PhpKey, value: PhpValue) -> Option<PhpValue> {
        let key = key.normalized();
        if let Some(&position) = self.positions.get(&key) {
            return Some(std::mem::replace(&mut self.entries[position].1, value));
        }
        self.push_entry(key, value);
        None
    }

    /// Implements `$array[] = $value`, returning the assigned key or an error if it would overflow.
    ///
    /// ```
    /// use laravel_rust_format_core::php::{PhpArray, PhpValue};
    /// let mut array = PhpArray::default();
    /// assert_eq!(array.append(PhpValue::Null).unwrap(), 0);
    /// assert_eq!(array.append(PhpValue::Null).unwrap(), 1);
    /// ```
    pub fn append(&mut self, value: PhpValue) -> Result<i64> {
        let key = match self.greatest_int {
            Some(key) => key
                .checked_add(1)
                .ok_or_else(|| Error::new(crate::ErrorKind::ArrayIndexOverflow, "PHP array index overflow"))?,
            None => 0,
        };
        self.push_entry(PhpKey::Int(key), value);
        Ok(key)
    }

    pub(super) fn push_entry(&mut self, key: PhpKey, value: PhpValue) {
        if let PhpKey::Int(index) = key {
            self.greatest_int = Some(self.greatest_int.map_or(index, |highest| highest.max(index)));
        }
        self.positions.insert(key.clone(), self.entries.len());
        self.entries.push((key, value));
    }
}

/// The type and scalar data of a borrowed PHP value.
///
/// ```
/// use laravel_rust_format_core::php::{AsPhpValue, PhpKind};
/// assert_eq!("0".kind(), PhpKind::String("0"));
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PhpKind<'a> {
    /// PHP `null`.
    Null,
    /// PHP `bool`.
    Bool(bool),
    /// PHP `int`.
    Int(i64),
    /// PHP `float`.
    Float(f64),
    /// A borrowed UTF-8 PHP string.
    String(&'a str),
    /// PHP array and its element count.
    Array(usize),
}

/// A read-only view of PHP scalars and arrays for host value types.
///
/// Implement [`Self::kind`] for scalar data and [`Self::entries`] for arrays. Helpers use
/// static dispatch so iteration can borrow values and keys without allocating or boxing.
///
/// ```
/// use laravel_rust_format_core::php::{AsPhpValue, PhpKind, boolval};
/// struct TemplateString(String);
/// impl AsPhpValue for TemplateString {
///     type Element = Self;
///
///     fn kind(&self) -> PhpKind<'_> {
///         PhpKind::String(&self.0)
///     }
/// }
/// assert!(!boolval(&TemplateString("0".into())));
/// ```
pub trait AsPhpValue {
    /// The homogeneous value type yielded by array iteration. For a host value enum this is
    /// normally `Self`. Reference and standalone array views can use their underlying value type.
    type Element: AsPhpValue<Element = Self::Element> + ?Sized;

    /// Returns the PHP kind and its borrowed scalar data or array length.
    ///
    /// ```
    /// use laravel_rust_format_core::php::{AsPhpValue, PhpKind};
    /// assert_eq!(65.kind(), PhpKind::Int(65));
    /// ```
    fn kind(&self) -> PhpKind<'_>;

    /// Yields the array's unique, normalized keys and borrowed elements in insertion order.
    /// The iterator is empty for scalars. Its length for an array must agree with [`Self::kind`].
    ///
    /// ```
    /// use laravel_rust_format_core::php::{AsPhpValue, PhpArray};
    /// assert_eq!(PhpArray::default().entries().count(), 0);
    /// ```
    fn entries(&self) -> impl Iterator<Item = (PhpKeyRef<'_>, &Self::Element)> {
        std::iter::empty()
    }

    /// Treats the array view as a PHP object for `json_encode` and `Js::from`.
    ///
    /// ```
    /// use laravel_rust_format_core::php::AsPhpValue;
    /// assert!(!65.is_json_object());
    /// ```
    fn is_json_object(&self) -> bool {
        false
    }

    /// An optional identity for a nonempty array. PHP can recognize shared array storage
    /// before comparing its contents, which matters for arrays containing NaN. If supplied,
    /// the pointer must uniquely identify the array's live storage and requires no dereference.
    ///
    /// ```
    /// use laravel_rust_format_core::php::{AsPhpValue, PhpArray, PhpValue};
    /// let mut array = PhpArray::default();
    /// array.append(PhpValue::Float(f64::NAN)).unwrap();
    /// assert!(array.array_identity().is_some());
    /// ```
    fn array_identity(&self) -> Option<*const ()> {
        None
    }
}

impl AsPhpValue for PhpValue {
    type Element = Self;

    fn kind(&self) -> PhpKind<'_> {
        match self {
            Self::Null => PhpKind::Null,
            Self::Bool(value) => PhpKind::Bool(*value),
            Self::Int(value) => PhpKind::Int(*value),
            Self::Float(value) => PhpKind::Float(*value),
            Self::String(value) => PhpKind::String(value),
            Self::Array(array) => PhpKind::Array(array.entries.len()),
        }
    }

    fn entries(&self) -> impl Iterator<Item = (PhpKeyRef<'_>, &Self::Element)> {
        let entries = match self {
            Self::Array(array) => array.entries.as_slice(),
            _ => &[],
        };
        entries.iter().map(|(key, value)| (key.borrowed(), value))
    }

    fn array_identity(&self) -> Option<*const ()> {
        match self {
            Self::Array(array) => array.array_identity(),
            _ => None,
        }
    }
}

impl AsPhpValue for PhpArray {
    type Element = PhpValue;

    fn kind(&self) -> PhpKind<'_> {
        PhpKind::Array(self.entries.len())
    }

    fn entries(&self) -> impl Iterator<Item = (PhpKeyRef<'_>, &PhpValue)> {
        self.entries.iter().map(|(key, value)| (key.borrowed(), value))
    }

    fn array_identity(&self) -> Option<*const ()> {
        (!self.entries.is_empty()).then(|| self.entries.as_ptr().cast())
    }
}

impl<T: AsPhpValue + ?Sized> AsPhpValue for &T {
    type Element = T::Element;

    fn kind(&self) -> PhpKind<'_> {
        (**self).kind()
    }

    fn entries(&self) -> impl Iterator<Item = (PhpKeyRef<'_>, &Self::Element)> {
        (**self).entries()
    }

    fn is_json_object(&self) -> bool {
        (**self).is_json_object()
    }

    fn array_identity(&self) -> Option<*const ()> {
        (**self).array_identity()
    }
}

impl AsPhpValue for str {
    type Element = Self;

    fn kind(&self) -> PhpKind<'_> {
        PhpKind::String(self)
    }
}

impl AsPhpValue for String {
    type Element = Self;

    fn kind(&self) -> PhpKind<'_> {
        PhpKind::String(self)
    }
}

impl AsPhpValue for bool {
    type Element = Self;

    fn kind(&self) -> PhpKind<'_> {
        PhpKind::Bool(*self)
    }
}

impl AsPhpValue for PhpNumber {
    type Element = Self;

    fn kind(&self) -> PhpKind<'_> {
        match *self {
            Self::Int(value) => PhpKind::Int(value),
            Self::Float(value) => PhpKind::Float(value),
        }
    }
}

macro_rules! number_view {
    ($($type:ty),* $(,)?) => {$(
        impl AsPhpValue for $type {
            type Element = Self;

            fn kind(&self) -> PhpKind<'_> {
                match PhpNumber::from(*self) {
                    PhpNumber::Int(value) => PhpKind::Int(value),
                    PhpNumber::Float(value) => PhpKind::Float(value),
                }
            }
        }
    )*};
}
number_view!(i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, u128, usize, f32, f64);

#[cfg(feature = "serde_json")]
impl AsPhpValue for serde_json::Value {
    type Element = Self;

    fn kind(&self) -> PhpKind<'_> {
        match self {
            Self::Null => PhpKind::Null,
            Self::Bool(value) => PhpKind::Bool(*value),
            Self::Number(value) => {
                if let Some(value) = value.as_i64() {
                    PhpKind::Int(value)
                } else {
                    PhpKind::Float(value.as_f64().unwrap_or_else(|| {
                        if value.to_string().starts_with('-') {
                            f64::NEG_INFINITY
                        } else {
                            f64::INFINITY
                        }
                    }))
                }
            }
            Self::String(value) => PhpKind::String(value),
            Self::Array(values) => PhpKind::Array(values.len()),
            Self::Object(values) => PhpKind::Array(values.len()),
        }
    }

    fn entries(&self) -> impl Iterator<Item = (PhpKeyRef<'_>, &Self)> {
        let list = self.as_array().into_iter().flatten().enumerate();
        let map = self.as_object().into_iter().flatten();
        list.map(|(index, value)| (PhpKeyRef::Int(index as i64), value))
            .chain(map.map(|(key, value)| (PhpKeyRef::from_string(key), value)))
    }
}

#[cfg(feature = "serde_json")]
impl From<&serde_json::Value> for PhpValue {
    // Depth checks are disabled here, and collect_entries has no other error path.
    #[expect(clippy::expect_used)]
    fn from(value: &serde_json::Value) -> Self {
        owned(value, false).expect("serde_json values are acyclic")
    }
}

/// Copies PHP host values, checking the 512-array traversal limit.
///
/// ~~~
/// use laravel_rust_format_core::php::{PhpValue, try_owned_value};
/// assert_eq!(try_owned_value("a").unwrap(), PhpValue::String("a".into()));
/// ~~~
pub fn try_owned_value(value: &(impl AsPhpValue + ?Sized)) -> Result<PhpValue> {
    owned(value, true)
}

fn scalar(kind: PhpKind<'_>) -> Option<PhpValue> {
    Some(match kind {
        PhpKind::Null => PhpValue::Null,
        PhpKind::Bool(value) => PhpValue::Bool(value),
        PhpKind::Int(value) => PhpValue::Int(value),
        PhpKind::Float(value) => PhpValue::Float(value),
        PhpKind::String(value) => PhpValue::String(value.into()),
        PhpKind::Array(_) => return None,
    })
}

fn owned(value: &(impl AsPhpValue + ?Sized), bounded: bool) -> Result<PhpValue> {
    if let Some(value) = scalar(value.kind()) {
        return Ok(value);
    }
    Ok(PhpValue::Array(collect_entries(
        value.entries().map(|(key, value)| (key.into_owned(), value)),
        bounded,
    )?))
}

fn collect_entries<'a, T: AsPhpValue<Element = T> + ?Sized + 'a>(
    entries: impl Iterator<Item = (PhpKey, &'a T)>,
    bounded: bool,
) -> Result<PhpArray> {
    let mut result = PhpArray::default();
    for (key, value) in entries {
        let value = if let Some(value) = scalar(value.kind()) {
            value
        } else {
            let mut stack = vec![(key, PhpArray::default(), value.entries())];
            while let Some(depth) = stack.len().checked_sub(1) {
                if bounded {
                    crate::error::check_array_depth(depth + 1)?;
                }
                let (_, array, entries) = &mut stack[depth];
                match entries.next() {
                    Some((key, value)) => {
                        if let Some(value) = scalar(value.kind()) {
                            array.push_entry(key.into_owned(), value);
                        } else {
                            stack.push((key.into_owned(), PhpArray::default(), value.entries()));
                        }
                    }
                    None => {
                        let Some((key, array, _)) = stack.pop() else { break };
                        let parent = stack.last_mut().map_or(&mut result, |(_, array, _)| array);
                        parent.push_entry(key, PhpValue::Array(array));
                    }
                }
            }
            continue;
        };
        result.push_entry(key, value);
    }
    Ok(result)
}

/// PHP's `array_filter($array)` without a callback. Retains the keys of truthy values.
///
/// A scalar argument returns [`crate::ErrorKind::InvalidArgument`].
///
/// ```
/// use laravel_rust_format_core::php::{AsPhpValue, PhpArray, PhpKeyRef, PhpValue, array_filter};
/// let mut array = PhpArray::default();
/// array.append(PhpValue::String("0".into())).unwrap();
/// array.append(PhpValue::String("00".into())).unwrap();
/// let result = array_filter(&array).unwrap();
/// assert_eq!(result.entries().next().unwrap().0, PhpKeyRef::Int(1));
/// ```
pub fn array_filter(array: &(impl AsPhpValue + ?Sized)) -> Result<PhpArray> {
    require_array(array.kind())?;
    collect_entries(
        array
            .entries()
            .filter(|(_, value)| super::boolval(*value))
            .map(|(key, value)| (key.into_owned(), value)),
        true,
    )
}

/// PHP's `array_values($array)`. Renumbers the entries from zero in their original order.
///
/// A scalar argument returns [`crate::ErrorKind::InvalidArgument`].
///
/// ```
/// use laravel_rust_format_core::php::{AsPhpValue, PhpArray, PhpKey, PhpKeyRef, PhpValue, array_values};
/// let mut array = PhpArray::default();
/// array.insert(PhpKey::String("first".into()), PhpValue::Null);
/// assert_eq!(array_values(&array).unwrap().entries().next().unwrap().0, PhpKeyRef::Int(0));
/// ```
pub fn array_values(array: &(impl AsPhpValue + ?Sized)) -> Result<PhpArray> {
    require_array(array.kind())?;
    collect_entries(
        array
            .entries()
            .enumerate()
            .map(|(index, (_, value))| (PhpKey::Int(index as i64), value)),
        true,
    )
}

fn require_array(kind: PhpKind<'_>) -> Result<()> {
    if matches!(kind, PhpKind::Array(_)) {
        Ok(())
    } else {
        Err(Error::new(crate::ErrorKind::TypeError, "expected a PHP array"))
    }
}
