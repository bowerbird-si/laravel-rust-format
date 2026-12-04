use crate::{Error, Result};
use jiff::Timestamp;
use std::fmt::Write as _;

const LETTERS: &[u8] = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ";
const NUMBERS: &[u8] = b"0123456789";
const SYMBOLS: &[u8] = b"~!#$%^&*()-_.,<>?/\\{}[]|:;";
const ALPHANUMERIC: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
const CROCKFORD: &[u8] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

/// An injectable entropy source for `Str::random`, `Str::password` and the UUID/ULID methods.
/// Production helpers use the operating system. Supply a closure to make tests repeatable,
/// similar in purpose to Laravel's factories, scoped to a single generator.
///
/// ```
/// use laravel_rust_format_core::str::{RandomSource, StrGenerator};
/// fn generator(source: impl RandomSource) -> StrGenerator<impl RandomSource> {
///     StrGenerator::new(source)
/// }
/// let mut fixture = generator(|bytes: &mut [u8]| { bytes.fill(0); Ok(()) });
/// assert_eq!(fixture.random(3).unwrap(), "AAA");
/// ```
pub trait RandomSource {
    /// Fills every byte or returns an error. For `Str::password` or secure identifiers,
    /// supply cryptographically secure entropy outside tests.
    ///
    /// ```
    /// use laravel_rust_format_core::str::RandomSource;
    /// let mut source = |bytes: &mut [u8]| { bytes.fill(1); Ok(()) };
    /// let mut bytes = [0; 2];
    /// RandomSource::fill(&mut source, &mut bytes).unwrap();
    /// assert_eq!(bytes, [1, 1]);
    /// ```
    fn fill(&mut self, bytes: &mut [u8]) -> Result<()>;
}

impl<F: FnMut(&mut [u8]) -> Result<()>> RandomSource for F {
    fn fill(&mut self, bytes: &mut [u8]) -> Result<()> {
        self(bytes)
    }
}

/// Options for PHP's `Str::password($length, $letters, $numbers, $symbols, $spaces)`.
/// When the length can fit all enabled pools, each contributes at least one character.
///
/// ```
/// use laravel_rust_format_core::str::{PasswordOptions, password_with};
/// let options = PasswordOptions { length: 3, letters: false, numbers: false, symbols: false, spaces: true };
/// assert_eq!(password_with(options).unwrap(), "   ");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PasswordOptions {
    /// Requested number of ASCII characters. Values below zero are treated as zero.
    pub length: i64,
    /// Allow uppercase and lowercase ASCII letters.
    pub letters: bool,
    /// Allow ASCII digits.
    pub numbers: bool,
    /// Allow Laravel's symbol pool.
    pub symbols: bool,
    /// Allow ASCII spaces.
    pub spaces: bool,
}

impl Default for PasswordOptions {
    fn default() -> Self {
        Self {
            length: 32,
            letters: true,
            numbers: true,
            symbols: true,
            spaces: false,
        }
    }
}

/// PHP's `Str::random($length)`. Generates unbiased ASCII alphanumeric characters from OS
/// entropy. Zero and negative lengths produce an empty string. Pass 16 for Laravel's default.
///
/// ```
/// use laravel_rust_format_core::str::random;
/// assert_eq!(random(0).unwrap(), "");
/// ```
pub fn random(length: i64) -> Result<String> {
    StrGenerator::new(os_entropy).random(length)
}

/// PHP's `Str::password()`. Generates a 32-character password containing letters, digits and
/// symbols. Use [`password_with`] to set the length and pools.
///
/// ```
/// use laravel_rust_format_core::str::password;
/// assert_eq!(password().unwrap().len(), 32);
/// ```
pub fn password() -> Result<String> {
    password_with(PasswordOptions::default())
}

/// PHP's `Str::password(...)` with explicit options. With a short positive length, a random
/// subset of the pools contributes one character each. Disabling every pool returns an error
/// even if the length is zero.
///
/// ```
/// use laravel_rust_format_core::str::{PasswordOptions, password_with};
/// assert_eq!(password_with(PasswordOptions { length: 0, ..Default::default() }).unwrap(), "");
/// ```
pub fn password_with(options: PasswordOptions) -> Result<String> {
    StrGenerator::new(os_entropy).password(options)
}

/// PHP's `Str::uuid()`. Generates a lower-case version 4 UUID with the RFC variant.
///
/// ```
/// use laravel_rust_format_core::str::uuid;
/// let id = uuid().unwrap();
/// assert_eq!((id.len(), id.as_bytes()[14]), (36, b'4'));
/// ```
pub fn uuid() -> Result<String> {
    StrGenerator::new(os_entropy).uuid()
}

/// PHP's `Str::uuid7($time)`. Generates a lower-case version 7 UUID, taking the time
/// explicitly. Reuse a [`StrGenerator`] when IDs generated within a millisecond must increase.
///
/// ```
/// use laravel_rust_format_core::str::uuid7;
/// assert!(uuid7(jiff::Timestamp::UNIX_EPOCH).unwrap().starts_with("00000000-0000-7"));
/// ```
pub fn uuid7(time: Timestamp) -> Result<String> {
    StrGenerator::new(os_entropy).uuid7(time)
}

/// PHP's `Str::orderedUuid()`, using an explicit time. The first six bytes encode Unix time
/// in 10-microsecond ticks; the remaining bytes form a version 4 COMB UUID. IDs generated in
/// the same tick have no ordering guarantee.
///
/// ```
/// use laravel_rust_format_core::str::ordered_uuid;
/// assert!(ordered_uuid(jiff::Timestamp::UNIX_EPOCH).unwrap().starts_with("00000000-0000-4"));
/// ```
pub fn ordered_uuid(time: Timestamp) -> Result<String> {
    StrGenerator::new(os_entropy).ordered_uuid(time)
}

/// PHP's `Str::ulid($time)`. Generates a Crockford base32 ULID using an explicit time.
/// Reuse a [`StrGenerator`] when IDs generated within a millisecond must increase.
///
/// ```
/// use laravel_rust_format_core::str::ulid;
/// assert_eq!(&ulid(jiff::Timestamp::UNIX_EPOCH).unwrap()[..10], "0000000000");
/// ```
pub fn ulid(time: Timestamp) -> Result<String> {
    StrGenerator::new(os_entropy).ulid(time)
}

/// Per-instance generation for `Str::random`, `Str::password`, `Str::uuid`, `Str::uuid7`,
/// `Str::orderedUuid` and `Str::ulid`. Monotonic state is local to the generator, and UUIDv7
/// and ULID maintain independent sequences.
///
/// ```
/// use laravel_rust_format_core::str::StrGenerator;
/// let mut ids = StrGenerator::system();
/// let time = jiff::Timestamp::UNIX_EPOCH;
/// assert!(ids.ulid(time).unwrap() < ids.ulid(time).unwrap());
/// ```
pub struct StrGenerator<R> {
    entropy: R,
    uuid7_state: Option<MonotonicState>,
    ulid_state: Option<MonotonicState>,
}

impl StrGenerator<fn(&mut [u8]) -> Result<()>> {
    /// Creates an OS-backed generator for Laravel's generation helpers with scoped state.
    ///
    /// ```
    /// use laravel_rust_format_core::str::StrGenerator;
    /// assert_eq!(StrGenerator::system().random(0).unwrap(), "");
    /// ```
    pub fn system() -> Self {
        Self::new(os_entropy)
    }
}

impl<R: RandomSource> StrGenerator<R> {
    /// Creates an isolated generator for Laravel's generation helpers with a custom entropy source.
    ///
    /// ```
    /// use laravel_rust_format_core::str::StrGenerator;
    /// let mut g = StrGenerator::new(|bytes: &mut [u8]| { bytes.fill(0); Ok(()) });
    /// assert_eq!(g.uuid().unwrap(), "00000000-0000-4000-8000-000000000000");
    /// ```
    pub fn new(entropy: R) -> Self {
        Self {
            entropy,
            uuid7_state: None,
            ulid_state: None,
        }
    }

    /// Scoped version of `Str::random($length)` using the configured entropy source.
    ///
    /// ```
    /// use laravel_rust_format_core::str::StrGenerator;
    /// let mut g = StrGenerator::new(|bytes: &mut [u8]| { bytes.fill(0); Ok(()) });
    /// assert_eq!(g.random(4).unwrap(), "AAAA");
    /// ```
    pub fn random(&mut self, length: i64) -> Result<String> {
        let length = length_as_usize(length)?;
        let mut output = String::new();
        reserve(&mut output, length)?;

        let mut entropy = [0; 128];
        while output.len() < length {
            let count = (length - output.len()).min(entropy.len());
            self.entropy.fill(&mut entropy[..count])?;
            for &byte in &entropy[..count] {
                if byte < 248 {
                    output.push(ALPHANUMERIC[usize::from(byte % 62)] as char);
                }
            }
        }
        Ok(output)
    }

    /// Scoped version of `Str::password(...)` using the configured entropy source.
    ///
    /// ```
    /// use laravel_rust_format_core::str::{PasswordOptions, StrGenerator};
    /// let mut g = StrGenerator::new(|bytes: &mut [u8]| { bytes.fill(0); Ok(()) });
    /// assert_eq!(g.password(PasswordOptions { length: 0, ..Default::default() }).unwrap(), "");
    /// ```
    pub fn password(&mut self, options: PasswordOptions) -> Result<String> {
        let mut pools: Vec<_> = [
            (options.letters, LETTERS),
            (options.numbers, NUMBERS),
            (options.symbols, SYMBOLS),
            (options.spaces, &b" "[..]),
        ]
        .into_iter()
        .filter_map(|(enabled, pool)| enabled.then_some(pool))
        .collect();
        if pools.is_empty() {
            return Err(Error::invalid_argument("At least one character pool must be enabled."));
        }

        let length = length_as_usize(options.length)?;
        if length == 0 {
            return Ok(String::new());
        }
        let mut output = Vec::new();
        output
            .try_reserve_exact(length)
            .map_err(|_| Error::invalid_argument("length exceeds string capacity"))?;
        let all: Vec<_> = pools.iter().flat_map(|pool| pool.iter().copied()).collect();
        if length < pools.len() {
            shuffle(&mut self.entropy, &mut pools)?;
        }
        for pool in pools.into_iter().take(length) {
            output.push(pool[sample_index(&mut self.entropy, pool.len())?]);
        }
        while output.len() < length {
            output.push(all[sample_index(&mut self.entropy, all.len())?]);
        }
        shuffle(&mut self.entropy, &mut output)?;
        Ok(String::from_utf8(output).expect("ASCII password pools"))
    }

    /// Scoped version of `Str::uuid()` using the configured entropy source.
    ///
    /// ```
    /// use laravel_rust_format_core::str::StrGenerator;
    /// let mut g = StrGenerator::new(|bytes: &mut [u8]| { bytes.fill(0); Ok(()) });
    /// assert_eq!(g.uuid().unwrap(), "00000000-0000-4000-8000-000000000000");
    /// ```
    pub fn uuid(&mut self) -> Result<String> {
        let mut bytes = [0; 16];
        self.entropy.fill(&mut bytes)?;
        Ok(format_uuid(bytes, 4))
    }

    /// Scoped version of `Str::uuid7($time)`. Repeated calls at the same millisecond increase
    /// in lexical order. A different explicit millisecond starts a fresh sequence.
    ///
    /// ```
    /// use laravel_rust_format_core::str::StrGenerator;
    /// let mut g = StrGenerator::new(|bytes: &mut [u8]| { bytes.fill(0); Ok(()) });
    /// let time = jiff::Timestamp::UNIX_EPOCH;
    /// assert_eq!(g.uuid7(time).unwrap(), "00000000-0000-7000-8000-000000000000");
    /// assert_eq!(g.uuid7(time).unwrap(), "00000000-0000-7000-8000-000000000001");
    /// ```
    pub fn uuid7(&mut self, time: Timestamp) -> Result<String> {
        let (millis, random) = next_monotonic(&mut self.entropy, &mut self.uuid7_state, time, 74)?;
        let high = random >> 62;
        let low = random & ((1 << 62) - 1);
        let bytes = (u128::from(millis) << 80 | high << 64 | low).to_be_bytes();
        Ok(format_uuid(bytes, 7))
    }

    /// Scoped version of `Str::orderedUuid()` with an explicit time and entropy source.
    ///
    /// ```
    /// use laravel_rust_format_core::str::StrGenerator;
    /// let mut g = StrGenerator::new(|bytes: &mut [u8]| { bytes.fill(0); Ok(()) });
    /// assert_eq!(g.ordered_uuid(jiff::Timestamp::UNIX_EPOCH).unwrap(),
    ///            "00000000-0000-4000-8000-000000000000");
    /// ```
    pub fn ordered_uuid(&mut self, time: Timestamp) -> Result<String> {
        let ticks = time_prefix(time, time.as_microsecond() / 10)?;
        let mut bytes = [0; 16];
        self.entropy.fill(&mut bytes[6..])?;
        bytes[..6].copy_from_slice(&ticks.to_be_bytes()[2..]);
        Ok(format_uuid(bytes, 4))
    }

    /// Scoped version of `Str::ulid($time)`. Repeated calls at the same millisecond increase
    /// in lexical order. A different explicit millisecond starts a fresh sequence.
    ///
    /// ```
    /// use laravel_rust_format_core::str::StrGenerator;
    /// let mut g = StrGenerator::new(|bytes: &mut [u8]| { bytes.fill(0); Ok(()) });
    /// let time = jiff::Timestamp::UNIX_EPOCH;
    /// assert_eq!(g.ulid(time).unwrap(), "00000000000000000000000000");
    /// assert_eq!(g.ulid(time).unwrap(), "00000000000000000000000001");
    /// ```
    pub fn ulid(&mut self, time: Timestamp) -> Result<String> {
        let (millis, random) = next_monotonic(&mut self.entropy, &mut self.ulid_state, time, 80)?;
        let mut value = u128::from(millis) << 80 | random;
        let mut encoded = [0; 26];
        for byte in encoded.iter_mut().rev() {
            *byte = CROCKFORD[(value & 31) as usize];
            value >>= 5;
        }
        Ok(String::from_utf8(encoded.to_vec()).expect("ASCII base32"))
    }
}

fn os_entropy(bytes: &mut [u8]) -> Result<()> {
    getrandom::fill(bytes).map_err(|error| Error::unsupported(format!("OS entropy unavailable: {error}")))
}

fn length_as_usize(length: i64) -> Result<usize> {
    usize::try_from(length.max(0)).map_err(|_| Error::invalid_argument("length exceeds string capacity"))
}

fn reserve(output: &mut String, length: usize) -> Result<()> {
    output
        .try_reserve_exact(length)
        .map_err(|_| Error::invalid_argument("length exceeds string capacity"))
}

fn sample_index(source: &mut impl RandomSource, bound: usize) -> Result<usize> {
    if bound == 1 {
        return Ok(0);
    }
    if bound <= 256 {
        let cutoff = 256 - 256 % bound;
        loop {
            let mut byte = [0];
            source.fill(&mut byte)?;
            let value = usize::from(byte[0]);
            if value < cutoff {
                return Ok(value % bound);
            }
        }
    }

    let cutoff = bound.wrapping_neg() % bound;
    loop {
        let mut bytes = [0; size_of::<usize>()];
        source.fill(&mut bytes)?;
        let value = usize::from_le_bytes(bytes);
        if value >= cutoff {
            return Ok(value % bound);
        }
    }
}

fn shuffle<T>(source: &mut impl RandomSource, items: &mut [T]) -> Result<()> {
    for index in (1..items.len()).rev() {
        let other = sample_index(source, index + 1)?;
        items.swap(index, other);
    }
    Ok(())
}

fn format_uuid(mut bytes: [u8; 16], version: u8) -> String {
    bytes[6] = (bytes[6] & 15) | (version << 4);
    bytes[8] = (bytes[8] & 63) | 128;
    let mut output = String::with_capacity(36);
    for (index, byte) in bytes.iter().enumerate() {
        if matches!(index, 4 | 6 | 8 | 10) {
            output.push('-');
        }
        write!(output, "{byte:02x}").expect("writing to a String");
    }
    output
}

const MAX_TIME: u64 = (1 << 48) - 1;

fn time_prefix(time: Timestamp, ticks: i64) -> Result<u64> {
    if time < Timestamp::UNIX_EPOCH || ticks as u64 > MAX_TIME {
        return Err(Error::invalid_argument(
            "time is outside the unsigned 48-bit timestamp range",
        ));
    }
    Ok(ticks as u64)
}

struct MonotonicState {
    requested: u64,
    encoded: u64,
    random: u128,
}

fn next_monotonic(
    entropy: &mut impl RandomSource,
    state: &mut Option<MonotonicState>,
    time: Timestamp,
    bits: u32,
) -> Result<(u64, u128)> {
    let requested = time_prefix(time, time.as_millisecond())?;
    let mask = (1_u128 << bits) - 1;
    let mut encoded = requested;
    if let Some(previous) = state.as_mut().filter(|previous| previous.requested == requested) {
        if previous.random < mask {
            previous.random += 1;
            return Ok((previous.encoded, previous.random));
        }
        if previous.encoded == MAX_TIME {
            return Err(Error::invalid_argument(
                "monotonic sequence exhausted the unsigned 48-bit timestamp range",
            ));
        }
        encoded = previous.encoded + 1;
    }
    let mut bytes = [0; 16];
    entropy.fill(&mut bytes[6..])?;
    let random = u128::from_be_bytes(bytes) & mask;
    *state = Some(MonotonicState {
        requested,
        encoded,
        random,
    });
    Ok((encoded, random))
}
