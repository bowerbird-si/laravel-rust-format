/// Laravel's `Str::isJson`. Validates the JSON syntax without decoding numbers.
/// The maximum nesting is 511 containers, and surrogate escapes must be paired.
///
/// ```
/// use laravel_rust_format_core::str::is_json;
/// assert!(is_json(r#"{"large": 1e9999, "emoji": "\ud83d\ude42"}"#));
/// assert!(!is_json(r#""\ud83d""#));
/// ```
pub fn is_json(value: &str) -> bool {
    let mut parser = Json(value.as_bytes());
    parser.value(0).is_some() && {
        parser.skip_space();
        parser.0.is_empty()
    }
}

struct Json<'a>(&'a [u8]);

impl Json<'_> {
    fn next(&mut self) -> Option<u8> {
        let (&first, tail) = self.0.split_first()?;
        self.0 = tail;
        Some(first)
    }

    fn eat(&mut self, prefix: &[u8]) -> bool {
        if let Some(tail) = self.0.strip_prefix(prefix) {
            self.0 = tail;
            true
        } else {
            false
        }
    }

    fn skip_while(&mut self, mut predicate: impl FnMut(&u8) -> bool) -> usize {
        let count = self.0.iter().take_while(|byte| predicate(byte)).count();
        self.0 = &self.0[count..];
        count
    }

    fn skip_space(&mut self) {
        self.skip_while(|byte| matches!(byte, b' ' | b'\r' | b'\n' | b'\t'));
    }

    fn value(&mut self, depth: usize) -> Option<()> {
        self.skip_space();
        match self.0.first()? {
            b'{' | b'[' if depth < 511 => self.container(depth + 1),
            b'"' => self.string(),
            b't' => self.eat(b"true").then_some(()),
            b'f' => self.eat(b"false").then_some(()),
            b'n' => self.eat(b"null").then_some(()),
            b'-' | b'0'..=b'9' => self.number(),
            _ => None,
        }
    }

    fn container(&mut self, depth: usize) -> Option<()> {
        let object = self.next()? == b'{';
        let close = if object { b"}" } else { b"]" };
        self.skip_space();
        if self.eat(close) {
            return Some(());
        }
        loop {
            self.skip_space();
            if object {
                self.string()?;
                self.skip_space();
                if !self.eat(b":") {
                    return None;
                }
            }
            self.value(depth)?;
            self.skip_space();
            if self.eat(close) {
                return Some(());
            }
            if !self.eat(b",") {
                return None;
            }
        }
    }

    fn string(&mut self) -> Option<()> {
        if !self.eat(b"\"") {
            return None;
        }
        loop {
            match self.next()? {
                b'"' => return Some(()),
                0..=0x1f => return None,
                b'\\' => match self.next()? {
                    b'"' | b'\\' | b'/' | b'b' | b'f' | b'n' | b'r' | b't' => {}
                    b'u' => match self.hex()? {
                        0xd800..=0xdbff => {
                            if !self.eat(b"\\u") || !matches!(self.hex()?, 0xdc00..=0xdfff) {
                                return None;
                            }
                        }
                        0xdc00..=0xdfff => return None,
                        _ => {}
                    },
                    _ => return None,
                },
                _ => {}
            }
        }
    }

    fn hex(&mut self) -> Option<u16> {
        let hex = std::str::from_utf8(self.0.get(..4)?).ok()?;
        if !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return None;
        }
        self.0 = &self.0[4..];
        u16::from_str_radix(hex, 16).ok()
    }

    fn number(&mut self) -> Option<()> {
        self.eat(b"-");
        if !self.eat(b"0") && self.skip_while(u8::is_ascii_digit) == 0 {
            return None;
        }
        if self.eat(b".") && self.skip_while(u8::is_ascii_digit) == 0 {
            return None;
        }
        if self.eat(b"e") || self.eat(b"E") {
            if !self.eat(b"+") {
                self.eat(b"-");
            }
            if self.skip_while(u8::is_ascii_digit) == 0 {
                return None;
            }
        }
        Some(())
    }
}
