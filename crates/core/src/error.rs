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
