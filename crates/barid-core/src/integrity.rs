//! SHA-256 integrity: per chunk and for a whole file.
//!
//! The protocol hashes every chunk it sends and every file it completes
//! (`protocol-specification.md` §3.3, §7.1, §7.3). Both use SHA-256; the file
//! digest is over the file's bytes in order, which is the same as hashing the
//! chunk payloads in sequence.

use core::fmt;

use sha2::{Digest as _, Sha256};

use crate::error::{Error, Result};

/// Length of a SHA-256 digest in bytes.
pub const DIGEST_LEN: usize = 32;

/// A SHA-256 digest.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Digest([u8; DIGEST_LEN]);

impl Digest {
    /// Hashes a byte slice.
    #[must_use]
    pub fn of(bytes: &[u8]) -> Self {
        let mut hasher = Sha256::new();
        hasher.update(bytes);
        Digest(hasher.finalize().into())
    }

    /// Wraps an existing 32-byte digest.
    #[must_use]
    pub const fn from_bytes(bytes: [u8; DIGEST_LEN]) -> Self {
        Digest(bytes)
    }

    /// Reads a digest from a slice, rejecting the wrong length.
    pub fn from_slice(bytes: &[u8]) -> Result<Self> {
        let array: [u8; DIGEST_LEN] = bytes.try_into().map_err(|_| Error::InvalidHex)?;
        Ok(Digest(array))
    }

    /// The raw digest bytes.
    #[must_use]
    pub const fn as_bytes(&self) -> &[u8; DIGEST_LEN] {
        &self.0
    }

    /// The digest as 64 lowercase hex characters, the form the protocol uses.
    #[must_use]
    pub fn to_hex(&self) -> String {
        let mut out = String::with_capacity(DIGEST_LEN * 2);
        for byte in self.0 {
            out.push(nibble_to_hex(byte >> 4));
            out.push(nibble_to_hex(byte & 0x0f));
        }
        out
    }

    /// Parses 64 hex characters, either case.
    pub fn from_hex(text: &str) -> Result<Self> {
        let bytes = text.as_bytes();
        if bytes.len() != DIGEST_LEN * 2 {
            return Err(Error::InvalidHex);
        }
        let mut out = [0u8; DIGEST_LEN];
        for (index, pair) in bytes.chunks_exact(2).enumerate() {
            let high = hex_to_nibble(pair[0]).ok_or(Error::InvalidHex)?;
            let low = hex_to_nibble(pair[1]).ok_or(Error::InvalidHex)?;
            out[index] = (high << 4) | low;
        }
        Ok(Digest(out))
    }

    /// Checks this digest against a byte slice.
    pub fn verify(&self, bytes: &[u8]) -> Result<()> {
        let computed = Digest::of(bytes);
        if computed == *self {
            Ok(())
        } else {
            Err(Error::HashMismatch {
                expected: self.to_hex(),
                actual: computed.to_hex(),
            })
        }
    }
}

impl fmt::Display for Digest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_hex())
    }
}

impl fmt::Debug for Digest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Digest({})", self.to_hex())
    }
}

const fn nibble_to_hex(nibble: u8) -> char {
    match nibble {
        0..=9 => (b'0' + nibble) as char,
        _ => (b'a' + (nibble - 10)) as char,
    }
}

const fn hex_to_nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

/// Hashes a file chunk by chunk, keeping the per-chunk digests as it goes.
///
/// A receiver uses this to check each chunk as it arrives and then the whole
/// file at completion without reading the bytes twice.
#[derive(Debug, Clone)]
pub struct FileHasher {
    whole: Sha256,
    chunks: Vec<Digest>,
    bytes: u64,
}

impl Default for FileHasher {
    fn default() -> Self {
        Self::new()
    }
}

impl FileHasher {
    /// Starts a new hasher.
    #[must_use]
    pub fn new() -> Self {
        FileHasher {
            whole: Sha256::new(),
            chunks: Vec::new(),
            bytes: 0,
        }
    }

    /// Adds one chunk, returning its digest.
    pub fn push_chunk(&mut self, chunk: &[u8]) -> Digest {
        let digest = Digest::of(chunk);
        self.whole.update(chunk);
        self.chunks.push(digest);
        self.bytes += chunk.len() as u64;
        digest
    }

    /// How many bytes have been hashed so far.
    #[must_use]
    pub const fn bytes(&self) -> u64 {
        self.bytes
    }

    /// The per-chunk digests pushed so far, in order.
    #[must_use]
    pub fn chunk_digests(&self) -> &[Digest] {
        &self.chunks
    }

    /// The whole-file digest of everything pushed so far.
    #[must_use]
    pub fn finish(&self) -> Digest {
        Digest(self.whole.clone().finalize().into())
    }
}

/// Hashes a whole file in one call.
#[must_use]
pub fn file_digest(bytes: &[u8]) -> Digest {
    Digest::of(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn digest_matches_the_known_empty_and_abc_vectors() {
        // FIPS 180-2 / NIST test vectors, so a wrong hash implementation or a
        // wrong hex encoder cannot pass unnoticed.
        assert_eq!(
            Digest::of(b"").to_hex(),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            Digest::of(b"abc").to_hex(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn hex_round_trips_and_rejects_rubbish() {
        let digest = Digest::of(b"chunk");
        let hex = digest.to_hex();
        assert_eq!(hex.len(), 64);
        assert_eq!(Digest::from_hex(&hex).expect("round trip"), digest);
        assert_eq!(
            Digest::from_hex(&hex.to_uppercase()).expect("upper case accepted"),
            digest
        );
        assert!(Digest::from_hex("").is_err());
        assert!(Digest::from_hex(&hex[1..]).is_err());
        assert!(Digest::from_hex(&format!("{}z", &hex[1..])).is_err());
    }

    #[test]
    fn one_flipped_bit_in_the_middle_is_caught() {
        let mut file = vec![0x5a_u8; 512 * 1024 * 2];
        // A single bit, in the middle of the second chunk.
        let middle = 512 * 1024 + 1024;
        let mut hasher = FileHasher::new();
        hasher.push_chunk(&file[..512 * 1024]);
        hasher.push_chunk(&file[512 * 1024..]);
        let expected = hasher.finish();
        let expected_chunks = hasher.chunk_digests().to_vec();

        file[middle] ^= 0b0000_1000;

        let mut tampered = FileHasher::new();
        tampered.push_chunk(&file[..512 * 1024]);
        tampered.push_chunk(&file[512 * 1024..]);
        let actual = tampered.finish();
        assert_ne!(actual, expected, "whole-file digest must catch the flip");
        assert_eq!(
            expected
                .verify(&file)
                .expect_err("verify must fail")
                .protocol_code(),
            3004
        );
        // The chunk that holds the flipped bit is the one that reports it.
        assert_eq!(tampered.chunk_digests()[0], expected_chunks[0]);
        assert_ne!(tampered.chunk_digests()[1], expected_chunks[1]);
    }

    #[test]
    fn a_matching_digest_verifies() {
        let digest = Digest::of(b"payload");
        assert!(digest.verify(b"payload").is_ok());
        assert!(digest.verify(b"payloaD").is_err());
    }

    #[test]
    fn reordered_chunks_change_the_file_digest() {
        let a = vec![1u8; 4096];
        let b = vec![2u8; 4096];
        let mut forward = FileHasher::new();
        forward.push_chunk(&a);
        forward.push_chunk(&b);
        let mut backward = FileHasher::new();
        backward.push_chunk(&b);
        backward.push_chunk(&a);
        assert_ne!(forward.finish(), backward.finish());
    }
}
