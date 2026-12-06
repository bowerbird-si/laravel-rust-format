use std::borrow::Cow;

// PCRE2 10.43 changed UCP word membership to these four categories. In
// particular, spacing marks (Mc) and join controls (Cf) are not word characters.
const WORD_ITEMS: &str = r"\p{L}\p{N}\p{Mn}\p{Pc}";
const WORD: &str = r"[\p{L}\p{N}\p{Mn}\p{Pc}]";
const NON_WORD: &str = r"[^\p{L}\p{N}\p{Mn}\p{Pc}]";

/// Lower word escapes to the equivalent syntax accepted by pre-10.43 PCRE2.
/// Scan the original body only, so comments or quotes cannot consume generated syntax.
pub(super) fn rewrite<'p>(body: &'p str, directives: &str, extended: bool, utf: bool) -> Cow<'p, str> {
    let newline = directives
        .rsplit("(*")
        .filter_map(|s| s.strip_suffix(')'))
        .find(|s| matches!(*s, "CR" | "LF" | "CRLF" | "ANY" | "ANYCRLF" | "NUL"))
        .unwrap_or("LF");
    let mut edits = Edits::new(body);
    let mut groups = Vec::new();
    let mut x = u8::from(extended);
    let mut i = 0;
    while i < body.len() {
        let rest = &body.as_bytes()[i..];
        match rest {
            [b'\\', token, ..] => {
                match token {
                    b'w' => edits.replace(i, i + 2, WORD),
                    b'W' => edits.replace(i, i + 2, NON_WORD),
                    // A missing adjacent character is non-word. Positive and negative
                    // assertions therefore also give the correct behavior at either end.
                    b'b' => edits.replace(i, i + 2, &format!("(?:(?<={WORD})(?!{WORD})|(?<!{WORD})(?={WORD}))")),
                    b'B' => edits.replace(i, i + 2, &format!("(?:(?<={WORD})(?={WORD})|(?<!{WORD})(?!{WORD}))")),
                    _ => {}
                }
                i += escape_len(rest);
            }
            [b'[', ..] => {
                let (len, class) = rewrite_class(&body[i..], x == 2);
                if let Cow::Owned(class) = class {
                    edits.replace(i, i + len, &class);
                }
                i += len;
            }
            [b'#', ..] if x != 0 => i += comment_len(rest, newline, utf),
            [b'(', b'?', b'#', ..] => i += through(rest, b")"),
            // Backtracking verb labels are literal. Lowercase (*name:...) constructs
            // are assertions or groups, not verb labels, and must be scanned.
            [b'(', b'*', b'A'..=b'Z' | b':', ..] => i += through(rest, b")"),
            [b'(', b'?', b'C', ..] => i += callout_len(rest),
            [b'(', ..] => {
                if let Some((len, scoped, next)) = inline_extended(rest, x) {
                    if scoped {
                        groups.push(x);
                    }
                    x = next;
                    i += len;
                } else {
                    groups.push(x);
                    i += 1;
                }
            }
            [b')', ..] => {
                if let Some(previous) = groups.pop() {
                    x = previous;
                }
                i += 1;
            }
            _ => i += 1,
        }
    }
    edits.finish(body.len())
}

fn rewrite_class(class: &str, extended_more: bool) -> (usize, Cow<'_, str>) {
    let mut edits = Edits::new(class);
    let mut negated = false;
    let mut first = true;
    let mut non_word = false;
    let mut i = 1;
    let bytes = class.as_bytes();
    while i < bytes.len() {
        let rest = &bytes[i..];
        match rest {
            [b' ' | b'\t', ..] if extended_more => {
                i += 1;
                continue;
            }
            [b'\\', b'E', ..] => {
                i += 2;
                continue;
            }
            [b'\\', b'Q', b'\\', b'E', ..] => {
                i += 4;
                continue;
            }
            [b'^', ..] if first && !negated => {
                negated = true;
                i += 1;
                continue;
            }
            [b']', ..] if !first => {
                let end = i + 1;
                let residual = edits.finish(end);
                if non_word {
                    // \P{Any} is an empty set. Keep a class item in each \W slot
                    // so leading ] and trailing - need no special handling.
                    let combined = if negated {
                        format!("(?:(?={WORD}){residual})")
                    } else {
                        format!("(?:{residual}|{NON_WORD})")
                    };
                    return (end, Cow::Owned(combined));
                }
                return (end, residual);
            }
            [b'\\', token, ..] => {
                match token {
                    b'w' => edits.replace(i, i + 2, WORD_ITEMS),
                    b'W' => {
                        non_word = true;
                        edits.replace(i, i + 2, r"\P{Any}");
                    }
                    _ => {}
                }
                i += escape_len(rest);
            }
            [b'[', b':', ..] => {
                // In a valid POSIX class name (e.g. [:digit:]), this ] closes
                // the name, not the containing class.
                let name_len = rest[2..]
                    .iter()
                    .take_while(|c| c.is_ascii_lowercase() || **c == b'^')
                    .count();
                i += if rest[2 + name_len..].starts_with(b":]") {
                    name_len + 4
                } else {
                    1
                };
            }
            _ => i += 1,
        }
        first = false;
    }
    // Leave malformed or unterminated classes to the engine.
    (class.len(), Cow::Borrowed(class))
}

fn through(bytes: &[u8], suffix: &[u8]) -> usize {
    bytes
        .windows(suffix.len())
        .position(|piece| piece == suffix)
        .map_or(bytes.len(), |i| i + suffix.len())
}

fn escape_len(bytes: &[u8]) -> usize {
    match bytes {
        [b'\\', b'Q', tail @ ..] => 2 + through(tail, br"\E"),
        [b'\\', b'c', _, ..] => 3,
        _ => 2,
    }
}

fn comment_len(bytes: &[u8], newline: &str, utf: bool) -> usize {
    for (i, &byte) in bytes.iter().enumerate().skip(1) {
        let tail = &bytes[i..];
        let len = match (newline, byte) {
            ("CR" | "ANYCRLF" | "ANY", b'\r')
            | ("LF" | "ANYCRLF" | "ANY", b'\n')
            | ("NUL", 0)
            | ("ANY", 0x0b | 0x0c) => 1,
            ("CRLF", b'\r') if tail.starts_with(b"\r\n") => 2,
            ("ANY", 0x85) if !utf => 1,
            ("ANY", 0xc2) if utf && tail.starts_with(b"\xc2\x85") => 2,
            ("ANY", 0xe2) if utf && (tail.starts_with(b"\xe2\x80\xa8") || tail.starts_with(b"\xe2\x80\xa9")) => 3,
            _ => continue,
        };
        return i + len;
    }
    bytes.len()
}

/// Parse the inline option syntax available on older PCRE2 engines. A bare
/// setting affects the rest of the enclosing group, including later branches.
fn inline_extended(bytes: &[u8], current: u8) -> Option<(usize, bool, u8)> {
    let mut tail = bytes.strip_prefix(b"(?")?;
    let mut x = current;
    if let Some(reset) = tail.strip_prefix(b"^") {
        x = 0;
        tail = reset;
    }
    let mut enable = true;
    let mut set = 0;
    let mut unset = false;
    let mut i = 0;
    while let Some(&byte) = tail.get(i) {
        match byte {
            b')' | b':' => {
                let x = if unset {
                    0
                } else if set != 0 {
                    set
                } else {
                    x
                };
                return Some((bytes.len() - tail.len() + i + 1, byte == b':', x));
            }
            b'-' => enable = false,
            b'x' => {
                let double = tail.get(i + 1) == Some(&b'x');
                if enable {
                    set = set.max(1 + u8::from(double));
                } else {
                    unset = true;
                }
                i += usize::from(double);
            }
            b'i' | b'm' | b'n' | b's' | b'J' | b'U' => {}
            _ => return None,
        }
        i += 1;
    }
    None
}

fn callout_len(bytes: &[u8]) -> usize {
    let end = match bytes.get(3) {
        Some(b'{') => b'}',
        Some(&delimiter @ (b'\x60' | b'\'' | b'"' | b'^' | b'%' | b'#' | b'$')) => delimiter,
        _ => return through(bytes, b")"),
    };
    let mut i = 4;
    while i < bytes.len() {
        if bytes[i] == end {
            if bytes.get(i + 1) != Some(&end) {
                return i + 1 + through(&bytes[i + 1..], b")");
            }
            i += 1;
        }
        i += 1;
    }
    bytes.len()
}

struct Edits<'p> {
    input: &'p str,
    output: String,
    copied: usize,
}

impl<'p> Edits<'p> {
    fn new(input: &'p str) -> Self {
        Self {
            input,
            output: String::new(),
            copied: 0,
        }
    }

    fn replace(&mut self, start: usize, end: usize, replacement: &str) {
        self.output.push_str(&self.input[self.copied..start]);
        self.output.push_str(replacement);
        self.copied = end;
    }

    fn finish(mut self, end: usize) -> Cow<'p, str> {
        if self.copied == 0 {
            Cow::Borrowed(&self.input[..end])
        } else {
            self.output.push_str(&self.input[self.copied..end]);
            Cow::Owned(self.output)
        }
    }
}
