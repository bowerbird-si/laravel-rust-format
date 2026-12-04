use crate::php::{AsPhpValue, PhpKind, strval};

/// PHP's `strip_tags($string, $allowed_tags)`. Accepts a PHP tag list such as
/// `"<p><b>"`, an array of names, or null. Retained tags can contain arbitrary attributes.
///
/// ```
/// use laravel_rust_format_core::php::{PhpValue, strip_tags};
/// assert_eq!(strip_tags("<B class='x'>hello</B><!-- note -->", "<b>"), "<B class='x'>hello</B>");
/// assert_eq!(strip_tags("<p>hi</p>", &PhpValue::Null), "hi");
/// ```
pub fn strip_tags(value: &str, allowed_tags: &(impl AsPhpValue + ?Sized)) -> String {
    let allowed = match allowed_tags.kind() {
        PhpKind::Null => String::new(),
        PhpKind::Array(_) => {
            let mut tags = String::new();
            for (_, entry) in allowed_tags.entries() {
                let name = strval(entry);
                if name.starts_with('<') && name.ends_with('>') {
                    tags.push_str(&name);
                } else {
                    tags.push('<');
                    tags.push_str(&name);
                    tags.push('>');
                }
            }
            tags
        }
        _ => strval(allowed_tags),
    }
    .to_ascii_lowercase();

    let allowed = allowed.split_once('\0').map_or(allowed.as_str(), |(before, _)| before);
    let mut output = String::with_capacity(value.len());
    let mut cursor = 0;
    let mut depth = 0;
    let bytes = value.as_bytes();
    while cursor < bytes.len() {
        match bytes[cursor] {
            b'<' if !next_is_space(bytes, cursor) => {
                let (end, candidate) = scan_markup(bytes, cursor, !allowed.is_empty(), &mut depth);
                if let Some(tag) = candidate
                    && allowed.contains(&normalized_tag(&tag))
                {
                    output.push_str(&tag);
                }
                cursor = end;
            }
            b'>' if depth != 0 => {
                depth -= 1;
                cursor += 1;
            }
            0 => cursor += 1,
            _ => {
                let character = value[cursor..].chars().next().expect("text at cursor");
                output.push(character);
                cursor += character.len_utf8();
            }
        }
    }
    output
}

fn next_is_space(bytes: &[u8], index: usize) -> bool {
    matches!(bytes.get(index + 1), Some(b'\t'..=b'\r' | b' '))
}

fn normalized_tag(tag: &str) -> String {
    let inner = tag[1..tag.len() - 1].trim_start_matches(|c| matches!(c, '\t'..='\r' | ' '));
    let inner = inner.strip_prefix('/').unwrap_or(inner);
    let inner = inner.strip_suffix('/').unwrap_or(inner);
    let name = inner.split(|c| matches!(c, '\t'..='\r' | ' ')).next().unwrap_or("");
    format!("<{}>", name.to_ascii_lowercase())
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Markup {
    Tag,
    Declaration,
    Instruction,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Quote {
    None,
    Single,
    Double,
    DoubleWithApostrophe,
    ClosedDoubleWithApostrophe,
}

impl Quote {
    fn transition(self, delimiter: u8, markup: Markup) -> Self {
        match (self, delimiter) {
            (Self::None, b'\'') => Self::Single,
            (Self::None, b'"') => Self::Double,
            (Self::Single, b'\'') | (Self::Double, b'"') => Self::None,
            (Self::Double, b'\'') if markup == Markup::Instruction => Self::DoubleWithApostrophe,
            (Self::DoubleWithApostrophe, b'"') => Self::ClosedDoubleWithApostrophe,
            (Self::ClosedDoubleWithApostrophe, b'"') => Self::DoubleWithApostrophe,
            (Self::ClosedDoubleWithApostrophe, b'\'') => Self::Single,
            _ => self,
        }
    }
}

// Shares the lexical conventions of the strip-tags scanner in str/limit.rs.
// An allowlisted tag needs the byte sequence collected while the scanner is in tag state.
fn scan_markup(bytes: &[u8], start: usize, capture: bool, depth: &mut usize) -> (usize, Option<String>) {
    let mut mode = Markup::Tag;
    let mut parentheses = 0_i64;
    let mut quote = Quote::None;
    let mut xml = false;
    let mut candidate = Vec::new();
    if capture {
        candidate.push(b'<');
    }
    let mut index = start + 1;

    while index < bytes.len() {
        let byte = bytes[index];
        let previous = bytes[index - 1];
        match byte {
            b'\'' | b'"' if mode == Markup::Tag || previous != b'\\' => {
                quote = quote.transition(byte, mode);
                if capture && mode == Markup::Tag {
                    candidate.push(byte);
                }
            }
            b'<' if mode == Markup::Tag => {
                if quote == Quote::None {
                    if next_is_space(bytes, index) {
                        if capture {
                            candidate.push(byte);
                        }
                    } else {
                        *depth += 1;
                    }
                }
            }
            b'?' if mode != Markup::Declaration && previous == b'<' => {
                xml = index > 1
                    && bytes
                        .get(index + 1..index + 4)
                        .is_some_and(|part| part.eq_ignore_ascii_case(b"xml"));
                if !xml {
                    mode = Markup::Instruction;
                }
            }
            b'!' if mode == Markup::Tag && previous == b'<' => mode = Markup::Declaration,
            b'-' if mode == Markup::Declaration && previous == b'!' && bytes.get(index + 1) == Some(&b'-') => {
                let end = if quote == Quote::None {
                    bytes[index..]
                        .windows(3)
                        .position(|part| part == b"-->")
                        .map_or(bytes.len(), |offset| index + offset + 3)
                } else {
                    bytes.len()
                };
                return (end, None);
            }
            b'd' | b'D'
                if mode == Markup::Declaration
                    && bytes
                        .get(index..index + 7)
                        .is_some_and(|part| part.eq_ignore_ascii_case(b"doctype")) =>
            {
                mode = Markup::Tag;
                index += 7;
                continue;
            }
            b'(' if mode == Markup::Instruction && quote == Quote::None => parentheses += 1,
            b')' if mode == Markup::Instruction && quote == Quote::None => parentheses -= 1,
            b'>' if *depth != 0 => *depth -= 1,
            b'>' if xml && mode == Markup::Tag && previous == b'-' => {}
            b'>' if quote == Quote::None && mode != Markup::Instruction => {
                let tag = if mode == Markup::Tag && capture {
                    candidate.push(b'>');
                    Some(String::from_utf8(candidate).expect("tag scanner only skips ASCII bytes"))
                } else {
                    None
                };
                return (index + 1, tag);
            }
            b'>' if mode == Markup::Instruction && previous == b'?' && quote == Quote::None && parentheses == 0 => {
                return (index + 1, None);
            }
            b'>' | 0 => {}
            _ if capture && mode == Markup::Tag => candidate.push(byte),
            _ => {}
        }
        index += 1;
    }
    (bytes.len(), None)
}
