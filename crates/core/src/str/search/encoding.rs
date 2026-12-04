use std::borrow::Cow;

use crate::{Error, Result};

use super::{
    single_byte::{KNOWN_ENCODINGS, single_byte},
    slices::{clamped_offset, length, signed_offset, slice_end, substr_with},
};

#[derive(Clone, Copy)]
pub(super) enum Encoding {
    Utf8,
    SingleByte(Option<&'static [u8; 256]>),
    Utf16(ByteOrder),
    Fixed { width: usize, order: ByteOrder },
}

#[derive(Clone, Copy)]
pub(super) enum ByteOrder {
    Detect,
    Big,
    Little,
}

impl Encoding {
    pub(super) fn parse(name: &str, function: &str, argument: u32) -> Result<Self> {
        // mbstring takes the encoding name as a NUL-terminated label.
        let name = name.split('\0').next().unwrap_or_default();
        let lower = name.to_ascii_lowercase();
        let encoding = match lower.as_str() {
            "utf-8" | "utf8" => Self::Utf8,
            "utf-16" | "utf16" => Self::Utf16(ByteOrder::Detect),
            "utf-16be" => Self::Utf16(ByteOrder::Big),
            "utf-16le" => Self::Utf16(ByteOrder::Little),
            "ucs-2" | "iso-10646-ucs-2" | "ucs2" | "unicode" => Self::Fixed {
                width: 2,
                order: ByteOrder::Detect,
            },
            "ucs-2be" | "byte2be" => Self::Fixed {
                width: 2,
                order: ByteOrder::Big,
            },
            "ucs-2le" | "byte2le" => Self::Fixed {
                width: 2,
                order: ByteOrder::Little,
            },
            "utf-32" | "utf32" | "ucs-4" | "iso-10646-ucs-4" | "ucs4" => Self::Fixed {
                width: 4,
                order: ByteOrder::Detect,
            },
            "utf-32be" | "ucs-4be" | "byte4be" => Self::Fixed {
                width: 4,
                order: ByteOrder::Big,
            },
            "utf-32le" | "ucs-4le" | "byte4le" => Self::Fixed {
                width: 4,
                order: ByteOrder::Little,
            },
            name if let Some(table) = single_byte(name) => Self::SingleByte(table),
            name if KNOWN_ENCODINGS.binary_search(&name).is_ok() => {
                return Err(Error::unsupported(format!(
                    "{function}(): encoding {name:?} is unsupported"
                )));
            }
            _ => {
                return Err(Error::invalid_argument(format!(
                    "{function}(): Argument #{argument} ($encoding) must be a valid encoding, \"{name}\" given"
                )));
            }
        };
        Ok(encoding)
    }

    pub(super) fn length(self, text: &str) -> usize {
        match self {
            Self::Utf8 => length(text),
            Self::SingleByte(_) => text.len(),
            Self::Utf16(order) => utf16_codepoints(text.as_bytes(), order).count(),
            Self::Fixed { width, .. } => text.len() / width,
        }
    }

    pub(super) fn slice(self, text: &str, start: i64, count: Option<i64>) -> Cow<'_, [u8]> {
        match self {
            Self::Utf8 => Cow::Borrowed(substr_with(text, start, count).as_bytes()),
            Self::SingleByte(_) => Cow::Borrowed(fixed_slice(text.as_bytes(), 1, start, count)),
            Self::Fixed { width, .. } => Cow::Borrowed(fixed_slice(text.as_bytes(), width, start, count)),
            Self::Utf16(order) => {
                let characters: Vec<_> = utf16_codepoints(text.as_bytes(), order).collect();
                let start = clamped_offset(start, characters.len());
                let end = slice_end(start, characters.len(), count);
                let mut bytes = Vec::new();
                for &codepoint in &characters[start..end] {
                    let mut buffer = [0; 2];
                    let encoded = char::from_u32(codepoint).unwrap_or('?').encode_utf16(&mut buffer);
                    for &unit in encoded.iter() {
                        bytes.extend(if matches!(order, ByteOrder::Little) {
                            unit.to_le_bytes()
                        } else {
                            unit.to_be_bytes()
                        });
                    }
                }
                Cow::Owned(bytes)
            }
        }
    }

    // Outer None is a PHP offset error; inner None is a result of false.
    pub(super) fn position(self, haystack: &str, needle: &str, offset: i64) -> Option<Option<usize>> {
        let (haystack, needle) = (haystack.as_bytes(), needle.as_bytes());
        match self {
            Self::Utf8 => unreachable!("UTF-8 positions use the borrowed string path"),
            Self::SingleByte(table) => match table {
                Some(table) => {
                    let normalize = |text: &[u8]| text.iter().map(|&byte| table[byte as usize]).collect::<Vec<_>>();
                    find_units(&normalize(haystack), &normalize(needle), offset)
                }
                None => find_units(haystack, needle, offset),
            },
            Self::Utf16(order) => find_units(
                &utf16_codepoints(haystack, order).collect::<Vec<_>>(),
                &utf16_codepoints(needle, order).collect::<Vec<_>>(),
                offset,
            ),
            Self::Fixed { width, order } => find_units(
                &fixed_codepoints(haystack, width, order).collect::<Vec<_>>(),
                &fixed_codepoints(needle, width, order).collect::<Vec<_>>(),
                offset,
            ),
        }
    }
}

fn fixed_slice(bytes: &[u8], width: usize, start: i64, count: Option<i64>) -> &[u8] {
    let size = bytes.len() / width;
    let start = if start < 0 {
        clamped_offset(start, size) * width
    } else {
        (start as usize).saturating_mul(width).min(bytes.len())
    };
    let end = match count {
        Some(count) if count < 0 => (clamped_offset(count, size) * width).max(start),
        Some(count) => start
            .saturating_add((count as usize).saturating_mul(width))
            .min(bytes.len()),
        None => bytes.len(),
    };
    &bytes[start..end]
}

impl ByteOrder {
    fn detect(self, bytes: &[u8], width: usize) -> (&[u8], bool) {
        match (self, width) {
            (Self::Little, _) => (bytes, true),
            (Self::Detect, 2) => match bytes {
                [0xfe, 0xff, tail @ ..] => (tail, false),
                [0xff, 0xfe, tail @ ..] => (tail, true),
                _ => (bytes, false),
            },
            (Self::Detect, 4) => match bytes {
                [0, 0, 0xfe, 0xff, tail @ ..] => (tail, false),
                [0xff, 0xfe, 0, 0, tail @ ..] => (tail, true),
                _ => (bytes, false),
            },
            _ => (bytes, false),
        }
    }
}

const INVALID_CODEPOINT: u32 = u32::MAX;

fn fixed_codepoints(bytes: &[u8], width: usize, order: ByteOrder) -> impl Iterator<Item = u32> {
    let (bytes, little) = order.detect(bytes, width);
    bytes.chunks(width).map(move |unit| {
        let point = match *unit {
            [a, b] if width == 2 => u32::from(if little {
                u16::from_le_bytes([a, b])
            } else {
                u16::from_be_bytes([a, b])
            }),
            [a, b, c, d] => {
                if little {
                    u32::from_le_bytes([a, b, c, d])
                } else {
                    u32::from_be_bytes([a, b, c, d])
                }
            }
            _ => INVALID_CODEPOINT,
        };
        char::from_u32(point).map_or(INVALID_CODEPOINT, u32::from)
    })
}

fn utf16_codepoints(bytes: &[u8], order: ByteOrder) -> impl Iterator<Item = u32> {
    let (bytes, little) = order.detect(bytes, 2);
    let (pairs, remainder) = bytes.as_chunks::<2>();
    let units = pairs.iter().copied().map(move |bytes| {
        if little {
            u16::from_le_bytes(bytes)
        } else {
            u16::from_be_bytes(bytes)
        }
    });
    let incomplete = (!remainder.is_empty()).then_some(INVALID_CODEPOINT);
    char::decode_utf16(units)
        .map(|result| result.map_or(INVALID_CODEPOINT, u32::from))
        .chain(incomplete)
}

fn find_units<T: PartialEq>(haystack: &[T], needle: &[T], offset: i64) -> Option<Option<usize>> {
    let start = signed_offset(offset, haystack.len())?;
    if needle.is_empty() {
        return Some(Some(start));
    }
    if needle.len() > haystack.len() - start {
        return Some(None);
    }
    let mut prefix = vec![0; needle.len()];
    let mut matched = 0;
    for (index, item) in needle.iter().enumerate().skip(1) {
        while matched > 0 && *item != needle[matched] {
            matched = prefix[matched - 1];
        }
        matched += usize::from(*item == needle[matched]);
        prefix[index] = matched;
    }
    matched = 0;
    for (index, item) in haystack.iter().enumerate().skip(start) {
        while matched > 0 && *item != needle[matched] {
            matched = prefix[matched - 1];
        }
        matched += usize::from(*item == needle[matched]);
        if matched == needle.len() {
            return Some(Some(index + 1 - matched));
        }
    }
    Some(None)
}
