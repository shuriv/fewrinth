//! Streaming hashing helpers and validated hash newtypes for the CAS.
//!
//! All content addressing in Fewrinth uses SHA-512. SHA-1 is supported only
//! where a remote source (notably CurseForge) provides it instead, and is used
//! purely for verification before a SHA-512 is computed.
use sha1_smol::Sha1;
use sha2::{Digest, Sha512};
use std::path::Path;
use tokio::io::{AsyncRead, AsyncReadExt};

/// Number of hex characters in a SHA-512 digest.
pub const SHA512_HEX_LEN: usize = 128;
/// Number of hex characters in a SHA-1 digest.
pub const SHA1_HEX_LEN: usize = 40;

/// Read buffer size used when streaming hashes. Large enough to amortise
/// syscalls, small enough to stay friendly to the page cache.
pub const HASH_CHUNK_SIZE: usize = 256 * 1024;

/// A validated, normalised (lowercase hex) SHA-512 digest used as a CAS key.
#[derive(
    Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, serde::Serialize,
)]
pub struct CasHash(String);

impl CasHash {
    /// Parses and validates a 128-character hex SHA-512 digest.
    ///
    /// Accepts mixed case and surrounding whitespace, but always stores the
    /// lowercase form so that lookups are consistent across platforms.
    pub fn from_hex(value: &str) -> crate::Result<Self> {
        let normalized = value.trim().to_ascii_lowercase();
        if normalized.len() != SHA512_HEX_LEN
            || !normalized.bytes().all(|byte| byte.is_ascii_hexdigit())
        {
            return Err(crate::ErrorKind::CasError(format!(
                "Invalid SHA-512 hash: {value}"
            ))
            .into());
        }
        Ok(Self(normalized))
    }

    /// The lowercase hex representation of the digest.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Returns up to `len` leading hex characters (used to shard the CAS).
    pub fn prefix(&self, len: usize) -> &str {
        &self.0[..len.min(self.0.len())]
    }

    /// Consumes the hash, returning the owned lowercase hex string.
    pub fn into_string(self) -> String {
        self.0
    }
}

impl std::fmt::Display for CasHash {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl AsRef<str> for CasHash {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

/// A validated, normalised (lowercase hex) SHA-1 digest.
///
/// Only used to verify files whose remote source exposes a SHA-1 instead of a
/// SHA-512 (e.g. CurseForge). Never used as a CAS key.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Sha1Hash(String);

impl Sha1Hash {
    /// Parses and validates a 40-character hex SHA-1 digest.
    pub fn from_hex(value: &str) -> crate::Result<Self> {
        let normalized = value.trim().to_ascii_lowercase();
        if normalized.len() != SHA1_HEX_LEN
            || !normalized.bytes().all(|byte| byte.is_ascii_hexdigit())
        {
            return Err(crate::ErrorKind::CasError(format!(
                "Invalid SHA-1 hash: {value}"
            ))
            .into());
        }
        Ok(Self(normalized))
    }

    /// The lowercase hex representation of the digest.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Consumes the hash, returning the owned lowercase hex string.
    pub fn into_string(self) -> String {
        self.0
    }
}

impl std::fmt::Display for Sha1Hash {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl AsRef<str> for Sha1Hash {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

/// Incremental SHA-512 hasher.
///
/// Lets callers hash data while streaming it to disk, so full archives never
/// need to be buffered in memory.
pub struct StreamingSha512(Sha512);

impl StreamingSha512 {
    /// Creates a new, empty hasher.
    pub fn new() -> Self {
        Self(Sha512::new())
    }

    /// Feeds another chunk of data into the digest.
    pub fn update(&mut self, data: &[u8]) {
        self.0.update(data);
    }

    /// Finalises the digest, returning the validated hash.
    pub fn finish(self) -> CasHash {
        CasHash(hex_lower(&self.0.finalize()))
    }
}

impl Default for StreamingSha512 {
    fn default() -> Self {
        Self::new()
    }
}

/// Incremental SHA-1 hasher, mirroring [`StreamingSha512`].
pub struct StreamingSha1(Sha1);

impl StreamingSha1 {
    /// Creates a new, empty hasher.
    pub fn new() -> Self {
        Self(Sha1::new())
    }

    /// Feeds another chunk of data into the digest.
    pub fn update(&mut self, data: &[u8]) {
        self.0.update(data);
    }

    /// Finalises the digest, returning the validated hash.
    pub fn finish(self) -> Sha1Hash {
        Sha1Hash(self.0.digest().to_string())
    }
}

impl Default for StreamingSha1 {
    fn default() -> Self {
        Self::new()
    }
}

fn hex_lower(bytes: &[u8]) -> String {
    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        use std::fmt::Write;
        // Writing into a String cannot fail.
        let _ = write!(output, "{byte:02x}");
    }
    output
}

/// Computes the SHA-512 of an in-memory buffer. Intended for small payloads
/// and tests; large files should be hashed with [`hash_file`] or streamed.
pub fn hash_bytes(bytes: &[u8]) -> CasHash {
    let mut hasher = StreamingSha512::new();
    hasher.update(bytes);
    hasher.finish()
}

/// Computes the SHA-1 of an in-memory buffer. See [`hash_bytes`].
pub fn hash_bytes_sha1(bytes: &[u8]) -> Sha1Hash {
    let mut hasher = StreamingSha1::new();
    hasher.update(bytes);
    hasher.finish()
}

/// Streams a file from disk, computing its SHA-512 without loading it fully.
pub async fn hash_file(path: &Path) -> crate::Result<CasHash> {
    let mut reader = tokio::fs::File::open(path).await.map_err(|error| {
        crate::ErrorKind::FSError(format!(
            "Failed to open {} for hashing: {error}",
            path.display()
        ))
    })?;

    hash_reader(&mut reader).await.map_err(|error| {
        crate::ErrorKind::FSError(format!(
            "Failed to hash {}: {error}",
            path.display()
        ))
        .into()
    })
}

/// Streams a file from disk, computing its SHA-1 without loading it fully.
pub async fn hash_file_sha1(path: &Path) -> crate::Result<Sha1Hash> {
    let mut reader = tokio::fs::File::open(path).await.map_err(|error| {
        crate::ErrorKind::FSError(format!(
            "Failed to open {} for hashing: {error}",
            path.display()
        ))
    })?;

    hash_reader_sha1(&mut reader).await.map_err(|error| {
        crate::ErrorKind::FSError(format!(
            "Failed to hash {}: {error}",
            path.display()
        ))
        .into()
    })
}

/// Streams any async reader, computing its SHA-512.
pub async fn hash_reader<R: AsyncRead + Unpin>(
    reader: &mut R,
) -> crate::Result<CasHash> {
    let mut hasher = StreamingSha512::new();
    let mut buffer = vec![0u8; HASH_CHUNK_SIZE];

    loop {
        let read = reader.read(&mut buffer).await?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }

    Ok(hasher.finish())
}

/// Streams any async reader, computing its SHA-1.
pub async fn hash_reader_sha1<R: AsyncRead + Unpin>(
    reader: &mut R,
) -> crate::Result<Sha1Hash> {
    let mut hasher = StreamingSha1::new();
    let mut buffer = vec![0u8; HASH_CHUNK_SIZE];

    loop {
        let read = reader.read(&mut buffer).await?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }

    Ok(hasher.finish())
}

#[cfg(test)]
mod tests {
    use super::*;

    // Well-known digests of "abc".
    const SHA512_ABC: &str = "ddaf35a193617abacc417349ae20413112e6fa4e89a97ea20a9eeee64b55d39a2192992a274fc1a836ba3c23a3feebbd454d4423643ce80e2a9ac94fa54ca49f";
    const SHA1_ABC: &str = "a9993e364706816aba3e25717850c26c9cd0d89d";

    #[test]
    fn hashes_known_vectors() {
        assert_eq!(hash_bytes(b"abc").as_str(), SHA512_ABC);
        assert_eq!(hash_bytes_sha1(b"abc").as_str(), SHA1_ABC);
    }

    #[test]
    fn validates_hex() {
        assert!(CasHash::from_hex(SHA512_ABC).is_ok());
        // Uppercase and surrounding whitespace are normalised.
        let upper = SHA512_ABC.to_ascii_uppercase();
        assert_eq!(
            CasHash::from_hex(&format!("  {upper}  ")).unwrap().as_str(),
            SHA512_ABC
        );
        assert!(CasHash::from_hex("deadbeef").is_err());
        assert!(CasHash::from_hex(&SHA512_ABC.replace('a', "z")).is_err());
        assert!(Sha1Hash::from_hex(SHA1_ABC).is_ok());
        assert!(Sha1Hash::from_hex(SHA512_ABC).is_err());
    }

    #[test]
    fn prefix_is_bounded() {
        let hash = hash_bytes(b"abc");
        assert_eq!(hash.prefix(2).len(), 2);
        assert_eq!(hash.prefix(2), &SHA512_ABC[..2]);
        assert_eq!(hash.prefix(999).len(), SHA512_HEX_LEN);
    }
}
