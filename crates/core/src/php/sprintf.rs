use super::{AsPhpValue, Limits, PhpKind, decimal::general, floatval, intval, strval_cow};
use crate::{Error, Result};

/// PHP's `sprintf($format, ...$args)` in the C locale.
///
/// Supports mixed positional and sequential arguments, including `*` and `*m$` for width
/// and precision. A bare dot in a float conversion uses default precision (PHP 8.4).
/// Write `.0` for the zero precision PHP 8.5 uses for a bare dot. Malformed formats and invalid
/// widths or precisions return [`crate::ErrorKind::InvalidArgument`]. Missing arguments return
/// [`crate::ErrorKind::ArgumentCountError`]. Use [`sprintf_bytes`]
/// when the result can include invalid UTF-8.
///
/// ```
/// use laravel_rust_format_core::php::{PhpValue, sprintf};
/// let args = [PhpValue::Int(7), PhpValue::String("café".into())];
/// assert_eq!(sprintf("%2$s %1$04d", &args).unwrap(), "café 0007");
/// assert_eq!(sprintf("%.0e", &[2.5]).unwrap(), "2e+0");
/// ```
pub fn sprintf(format: &str, args: &[impl AsPhpValue]) -> Result<String> {
    sprintf_with_limits(format, args, Limits::UNLIMITED)
}

/// Writes PHP's `printf($format, ...$args)` output to a UTF-8 sink and returns its byte count.
///
/// Format and UTF-8 errors are reported before the sink is touched. Use [`fprintf`] for
/// byte strings. A sink error may leave partial output.
///
/// ```
/// use laravel_rust_format_core::php::printf;
/// let mut output = String::new();
/// assert_eq!(printf(&mut output, "%s!", &["café"]).unwrap(), 6);
/// assert_eq!(output, "café!");
/// ```
pub fn printf(out: &mut (impl std::fmt::Write + ?Sized), format: &str, args: &[impl AsPhpValue]) -> Result<usize> {
    let output = sprintf(format, args)?;
    out.write_str(&output)
        .map_err(|error| Error::new(crate::ErrorKind::WriteFailed, error.to_string()))?;
    Ok(output.len())
}

/// Writes PHP's `vprintf($format, $values)` output to a UTF-8 sink and returns its byte count.
/// The values are read in array insertion order. Their keys are ignored. Too few values
/// return [`crate::ErrorKind::InvalidArgument`], corresponding to PHP’s `ValueError`.
///
/// ```
/// use laravel_rust_format_core::php::{PhpArray, PhpKey, PhpValue, vprintf};
/// let mut values = PhpArray::default();
/// values.insert(PhpKey::String("count".into()), PhpValue::Int(7));
/// let mut output = String::new();
/// assert_eq!(vprintf(&mut output, "%02d", &values).unwrap(), 2);
/// assert_eq!(output, "07");
/// ```
pub fn vprintf(
    out: &mut (impl std::fmt::Write + ?Sized),
    format: &str,
    values: &(impl AsPhpValue + ?Sized),
) -> Result<usize> {
    let PhpKind::Array(_) = values.kind() else {
        return Err(Error::new(
            crate::ErrorKind::TypeError,
            "PHP vprintf expects an array of values",
        ));
    };
    let args: Vec<_> = values.entries().map(|(_, value)| value).collect();
    printf(out, format, &args).map_err(|error| {
        if error.kind() == crate::ErrorKind::ArgumentCountError {
            Error::invalid_argument(error.message())
        } else {
            error
        }
    })
}

/// Writes PHP's `fprintf($stream, $format, ...$args)` output to a byte sink and returns its byte count.
///
/// Format errors are reported before writing. A sink error may leave partial output.
///
/// ```
/// use laravel_rust_format_core::php::fprintf;
/// let mut output = Vec::new();
/// assert_eq!(fprintf(&mut output, "%c", &[255]).unwrap(), 1);
/// assert_eq!(output, [0xff]);
/// ```
pub fn fprintf(out: &mut (impl std::io::Write + ?Sized), format: &str, args: &[impl AsPhpValue]) -> Result<usize> {
    let output = sprintf_bytes(format, args)?;
    out.write_all(&output)
        .map_err(|error| Error::new(crate::ErrorKind::WriteFailed, error.to_string()))?;
    Ok(output.len())
}

/// PHP's sprintf with an output byte ceiling.
///
/// ~~~
/// use laravel_rust_format_core::php::{Limits, sprintf_with_limits};
/// assert!(sprintf_with_limits("%1000000000d", &[42], Limits::default()).is_err());
/// ~~~
pub fn sprintf_with_limits(format: &str, args: &[impl AsPhpValue], limits: Limits) -> Result<String> {
    String::from_utf8(sprintf_bytes_with_limits(format, args, limits)?)
        .map_err(|_| Error::unsupported("PHP sprintf produced a non-UTF-8 byte string"))
}

/// PHP's `sprintf` with byte output. PHP counts bytes in string precision and padding, and
/// `%c` writes the low eight bits of the integer argument.
///
/// ```
/// use laravel_rust_format_core::php::sprintf_bytes;
/// assert_eq!(sprintf_bytes("%c", &[255]).unwrap(), [0xff]);
/// assert_eq!(sprintf_bytes("%.1s", &["é"]).unwrap(), [0xc3]);
/// ```
pub fn sprintf_bytes(format: &str, args: &[impl AsPhpValue]) -> Result<Vec<u8>> {
    sprintf_bytes_with_limits(format, args, Limits::UNLIMITED)
}

/// Byte-output PHP sprintf with an output byte ceiling.
///
/// ~~~
/// use laravel_rust_format_core::php::{Limits, sprintf_bytes_with_limits};
/// assert_eq!(sprintf_bytes_with_limits("%c", &[255], Limits::new(1, 0)).unwrap(), [0xff]);
/// ~~~
pub fn sprintf_bytes_with_limits(format: &str, args: &[impl AsPhpValue], limits: Limits) -> Result<Vec<u8>> {
    let mut output = Vec::new();
    let mut parser = Format {
        rest: format.as_bytes(),
        next: 0,
        args,
        limits,
    };
    while let Some(percent) = parser.rest.iter().position(|&byte| byte == b'%') {
        limits.check_growth(output.len(), percent)?;
        output.extend_from_slice(&parser.rest[..percent]);
        parser.rest = &parser.rest[percent + 1..];
        if parser.take(b'%') {
            limits.check_growth(output.len(), 1)?;
            output.push(b'%');
        } else {
            parser.directive(&mut output)?;
        }
    }
    limits.check_growth(output.len(), parser.rest.len())?;
    output.extend_from_slice(parser.rest);
    Ok(output)
}

struct Format<'a, T> {
    rest: &'a [u8],
    next: usize,
    args: &'a [T],
    limits: Limits,
}

impl<T: AsPhpValue> Format<'_, T> {
    fn take(&mut self, byte: u8) -> bool {
        if self.rest.first() == Some(&byte) {
            self.rest = &self.rest[1..];
            true
        } else {
            false
        }
    }

    fn digits(&self) -> usize {
        self.rest.iter().take_while(|byte| byte.is_ascii_digit()).count()
    }

    fn number(&mut self, digits: usize) -> Option<i32> {
        let (prefix, rest) = self.rest.split_at(digits);
        self.rest = rest;
        std::str::from_utf8(prefix).ok()?.parse().ok()
    }

    fn position(&mut self) -> Result<Option<usize>> {
        let digits = self.digits();
        if digits == 0 || self.rest.get(digits) != Some(&b'$') {
            return Ok(None);
        }
        let number = self
            .number(digits)
            .filter(|number| (1..i32::MAX).contains(number))
            .ok_or_else(|| Error::invalid_argument("invalid PHP sprintf argument number"))?;
        self.rest = &self.rest[1..];
        Ok(Some(number as usize - 1))
    }

    fn argument(&mut self, position: Option<usize>) -> Result<&T> {
        let index = position.unwrap_or_else(|| {
            let index = self.next;
            self.next += 1;
            index
        });
        self.args.get(index).ok_or_else(|| {
            Error::new(
                crate::ErrorKind::ArgumentCountError,
                format!("missing PHP sprintf argument {}", index + 1),
            )
        })
    }

    fn measure(&mut self, precision: bool) -> Result<Option<i32>> {
        if self.take(b'*') {
            let position = self.position()?;
            let PhpKind::Int(value) = self.argument(position)?.kind() else {
                return Err(Error::invalid_argument(
                    "PHP sprintf width and precision must be integers",
                ));
            };
            let min = if precision { -1 } else { 0 };
            return i32::try_from(value)
                .ok()
                .filter(|&value| value >= min)
                .map(Some)
                .ok_or_else(|| Error::invalid_argument("PHP sprintf width or precision out of range"));
        }
        let digits = self.digits();
        if digits == 0 {
            return Ok(None);
        }
        self.number(digits)
            .map(Some)
            .ok_or_else(|| Error::invalid_argument("PHP sprintf width or precision out of range"))
    }

    fn directive(&mut self, output: &mut Vec<u8>) -> Result<()> {
        let position = self.position()?;
        let mut style = Style {
            pad: b' ',
            left: false,
            plus: false,
            width: 0,
            limits: self.limits,
        };
        while let Some((&flag, rest)) = self.rest.split_first() {
            match flag {
                b'-' => style.left = true,
                b'+' => style.plus = true,
                b'0' | b' ' => style.pad = flag,
                b'\'' => {
                    let (&byte, rest) = rest
                        .split_first()
                        .ok_or_else(|| Error::invalid_argument("missing PHP sprintf padding byte"))?;
                    style.pad = byte;
                    self.rest = rest;
                    continue;
                }
                _ => break,
            }
            self.rest = rest;
        }

        style.width = self.measure(false)?.unwrap_or(0) as usize;
        let precision = if self.take(b'.') { self.measure(true)? } else { None };
        self.take(b'l');
        let spec = self.rest.first().copied();
        if spec.is_some() {
            self.rest = &self.rest[1..];
        }
        let general = matches!(spec, Some(b'g' | b'G' | b'h' | b'H'));
        if precision == Some(-1) && !general {
            return Err(Error::invalid_argument(
                "precision -1 requires PHP sprintf %g, %G, %h or %H",
            ));
        }
        let value = self.argument(position)?;
        match spec {
            Some(b'%' | b'c') => {
                style.limits.check_growth(output.len(), 1)?;
                output.push(if spec == Some(b'%') { b'%' } else { intval(value) as u8 });
            }
            Some(b's') => {
                let text = strval_cow(value);
                let length = precision.map_or(text.len(), |limit| text.len().min(limit as usize));
                style.write(output, &text.as_bytes()[..length], None, false)?;
            }
            Some(b'd') => {
                let value = intval(value);
                let sign = style.sign(value < 0);
                style.write(output, value.unsigned_abs().to_string().as_bytes(), sign, true)?;
            }
            Some(b'u') => style.write(output, (intval(value) as u64).to_string().as_bytes(), None, true)?,
            Some(spec @ (b'b' | b'o' | b'x' | b'X')) => {
                let text = if precision.is_some() {
                    String::new()
                } else {
                    let bits = intval(value) as u64;
                    match spec {
                        b'b' => format!("{bits:b}"),
                        b'o' => format!("{bits:o}"),
                        b'x' => format!("{bits:x}"),
                        _ => format!("{bits:X}"),
                    }
                };
                style.write(output, text.as_bytes(), None, false)?;
            }
            Some(spec @ (b'e' | b'E' | b'f' | b'F' | b'g' | b'G' | b'h' | b'H')) => {
                style.float(output, spec, precision, floatval(value))?;
            }
            _ => return Err(Error::invalid_argument("invalid or missing PHP sprintf specifier")),
        }
        Ok(())
    }
}

struct Style {
    pad: u8,
    left: bool,
    plus: bool,
    width: usize,
    limits: Limits,
}

impl Style {
    fn sign(&self, negative: bool) -> Option<u8> {
        if negative {
            Some(b'-')
        } else if self.plus {
            Some(b'+')
        } else {
            None
        }
    }

    fn write(&self, out: &mut Vec<u8>, text: &[u8], sign: Option<u8>, integer: bool) -> Result<()> {
        let length = text.len() + usize::from(sign.is_some());
        let padding = self.width.saturating_sub(length);
        self.limits.check_growth(out.len(), length.max(self.width))?;
        out.try_reserve(length.max(self.width))
            .map_err(|_| Error::invalid_argument("PHP sprintf output is too large"))?;
        let pad = if integer && self.left && self.pad == b'0' {
            b' '
        } else {
            self.pad
        };
        if !self.left && pad == b'0' {
            out.extend(sign);
            out.resize(out.len() + padding, pad);
        } else {
            if !self.left {
                out.resize(out.len() + padding, pad);
            }
            out.extend(sign);
        }
        out.extend_from_slice(text);
        if self.left {
            out.resize(out.len() + padding, pad);
        }
        Ok(())
    }

    fn float(&self, out: &mut Vec<u8>, spec: u8, precision: Option<i32>, value: f64) -> Result<()> {
        if !value.is_finite() {
            let overwrite = self.plus && !self.left && self.pad == b'0';
            let text: &[u8] = match (value.is_nan(), value.is_sign_negative(), overwrite) {
                (true, _, true) => b"+aN",
                (true, _, false) => b"NaN",
                (false, true, _) => b"-INF",
                (false, false, true) => b"+NF",
                (false, false, false) => b"INF",
            };
            self.limits.check_growth(out.len(), text.len())?;
            out.extend_from_slice(text);
            return Ok(());
        }
        let places = precision.unwrap_or(6).clamp(0, 53) as usize;
        if matches!(spec, b'f' | b'F' | b'e' | b'E') {
            self.limits.check_growth(out.len(), places + 1)?;
        }
        let magnitude = value.abs();
        let marker = if spec.is_ascii_uppercase() { 'E' } else { 'e' };
        let (text, negative) = match spec {
            b'f' | b'F' => (format!("{magnitude:.places$}"), value < 0.0),
            b'e' | b'E' => {
                let scientific = format!("{magnitude:.places$e}");
                let (mantissa, exponent) = scientific
                    .split_once('e')
                    .ok_or_else(|| Error::unsupported("cannot format the number in scientific notation"))?;
                let sign = if exponent.starts_with('-') { "" } else { "+" };
                (format!("{mantissa}{marker}{sign}{exponent}"), value < 0.0)
            }
            _ => (
                general(magnitude, (precision != Some(-1)).then_some(places.max(1)), marker),
                value.is_sign_negative(),
            ),
        };
        self.write(out, text.as_bytes(), self.sign(negative), false)
    }
}
