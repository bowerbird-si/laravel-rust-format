use std::fmt;

/// The result type of fallible functions in this crate.
pub type Result<T, E = Error> = std::result::Result<T, E>;

/// An error from a formatting function.
///
/// The PHP value and string helpers preserve exception categories where their typed APIs
/// can encounter the same failure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    kind: ErrorKind,
    message: String,
}

/// The kind of [`Error`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ErrorKind {
    /// An invalid argument or a PHP `ValueError` in the PHP value and string helpers.
    InvalidArgument,
    /// PHP would throw a `TypeError`.
    TypeError,
    /// PHP would throw an `ArgumentCountError`.
    ArgumentCountError,
    /// PHP would throw a `JsonException`.
    JsonException,
    /// PHP would throw an `Error` when appending beyond its largest array index.
    ArrayIndexOverflow,
    /// The input is valid in PHP but this crate does not support it (yet).
    Unsupported,
    /// A caller-supplied output budget or the default traversal or regex budget was exceeded.
    LimitExceeded,
    /// A sink rejected the formatted output from PHP `printf`, `vprintf` or `fprintf`.
    WriteFailed,
}

impl Error {
    /// Creates an error of the given kind.
    pub fn new(kind: ErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }

    /// Creates an [`ErrorKind::InvalidArgument`] error.
    pub fn invalid_argument(message: impl Into<String>) -> Self {
        Self::new(ErrorKind::InvalidArgument, message)
    }

    /// Creates an [`ErrorKind::Unsupported`] error.
    pub fn unsupported(message: impl Into<String>) -> Self {
        Self::new(ErrorKind::Unsupported, message)
    }

    /// The kind of error.
    pub fn kind(&self) -> ErrorKind {
        self.kind
    }

    /// The error message.
    pub fn message(&self) -> &str {
        &self.message
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for Error {}

/// Resource budgets for fallible PHP and Laravel formatting helpers.
///
/// ~~~
/// use laravel_rust_format_core::php::{Limits, str_repeat_with_limits};
/// let limits = Limits::new(8, 4);
/// assert!(str_repeat_with_limits("🙂", 3, limits).is_err());
/// ~~~
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// Maximum output or intermediate result size in bytes.
    pub max_output_bytes: usize,
    /// Maximum number of entries in a returned collection.
    pub max_collection_items: usize,
}

impl Limits {
    /// Sets both the byte and item ceilings.
    pub const fn new(max_output_bytes: usize, max_collection_items: usize) -> Self {
        Self {
            max_output_bytes,
            max_collection_items,
        }
    }

    pub(crate) const UNLIMITED: Self = Self::new(usize::MAX, usize::MAX);

    pub(crate) fn check_output(self, bytes: usize) -> Result<()> {
        self.check_growth(0, bytes)
    }

    pub(crate) fn check_growth(self, len: usize, extra: usize) -> Result<()> {
        if len > self.max_output_bytes || extra > self.max_output_bytes - len {
            return Err(Error::new(
                ErrorKind::LimitExceeded,
                "formatting output byte limit exceeded",
            ));
        }
        Ok(())
    }

    pub(crate) fn collection_limit<T>(self) -> usize {
        self.max_collection_items
            .min(self.max_output_bytes / std::mem::size_of::<T>().max(1))
    }
}

impl Default for Limits {
    fn default() -> Self {
        Self::new(8 * 1024 * 1024, 100_000)
    }
}

pub(crate) const ARRAY_DEPTH_LIMIT: usize = 512;

pub(crate) fn check_array_depth(depth: usize) -> Result<()> {
    if depth >= ARRAY_DEPTH_LIMIT {
        return Err(Error::new(ErrorKind::LimitExceeded, "PHP array nesting limit exceeded"));
    }
    Ok(())
}
