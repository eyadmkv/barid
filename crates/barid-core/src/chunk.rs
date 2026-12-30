//! The chunk header that every data frame's payload starts with.
//!
//! `protocol-specification.md` §3.3 lays the payload out as:
//!
//! ```text
//! sessionId(16) fileIndex(4) chunkIndex(8) chunkLen(4) reserved(4) chunkSha256(32)
//! ```
//!
//! which is 68 bytes. That number is arithmetic, not a constant to be trusted:
//! [`CHUNK_HEADER_LEN`] is defined as the sum of the field widths and asserted
//! against the sum at compile time, and a test checks it against the bytes
//! [`ChunkHeader::encode`] actually writes.

use crate::error::{Error, Result};
use crate::integrity::{Digest, DIGEST_LEN};

/// Length of a session identifier in bytes.
pub const SESSION_ID_LEN: usize = 16;
/// Width of the `fileIndex` field.
pub const FILE_INDEX_LEN: usize = 4;
/// Width of the `chunkIndex` field.
pub const CHUNK_INDEX_LEN: usize = 8;
/// Width of the `chunkLen` field.
pub const CHUNK_LEN_LEN: usize = 4;
/// Width of the reserved field, written as zero and ignored on read.
pub const RESERVED_LEN: usize = 4;

/// Total size of the chunk header: 16 + 4 + 8 + 4 + 4 + 32 = 68 bytes.
pub const CHUNK_HEADER_LEN: usize =
    SESSION_ID_LEN + FILE_INDEX_LEN + CHUNK_INDEX_LEN + CHUNK_LEN_LEN + RESERVED_LEN + DIGEST_LEN;

// The document says 68. If a field width above ever changes, this stops the
// build rather than silently writing a header of a different size.
const _: () = assert!(CHUNK_HEADER_LEN == 68);

/// A 16-byte session identifier, chosen by the sender and echoed by the receiver.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct SessionId([u8; SESSION_ID_LEN]);

impl SessionId {
    /// Wraps 16 raw bytes.
    #[must_use]
    pub const fn from_bytes(bytes: [u8; SESSION_ID_LEN]) -> Self {
        SessionId(bytes)
    }

    /// Reads a session id from a slice, rejecting the wrong length.
    pub fn from_slice(bytes: &[u8]) -> Result<Self> {
        let array: [u8; SESSION_ID_LEN] = bytes.try_into().map_err(|_| Error::OutOfRange {
            what: "session id length",
        })?;
        Ok(SessionId(array))
    }

    /// The raw bytes.
    #[must_use]
    pub const fn as_bytes(&self) -> &[u8; SESSION_ID_LEN] {
        &self.0
    }

    /// The identifier as 32 lowercase hex characters.
    #[must_use]
    pub fn to_hex(&self) -> String {
        let mut out = String::with_capacity(SESSION_ID_LEN * 2);
        for byte in self.0 {
            out.push_str(&format!("{byte:02x}"));
        }
        out
    }
}

impl core::fmt::Debug for SessionId {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "SessionId({})", self.to_hex())
    }
}

/// The fixed header that starts every data frame's payload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChunkHeader {
    /// The session this chunk belongs to.
    pub session_id: SessionId,
    /// Index of the file within the offer's manifest, counted from zero.
    ///
    /// The documents say `fileIndex` without defining it; see the README.
    pub file_index: u32,
    /// Index of the chunk within that file, counted from zero.
    pub chunk_index: u64,
    /// Number of payload bytes that follow the header.
    pub chunk_len: u32,
    /// SHA-256 over exactly those payload bytes.
    pub chunk_digest: Digest,
}

impl ChunkHeader {
    /// Builds a header, checking the chunk length against the protocol maximum.
    pub fn new(
        session_id: SessionId,
        file_index: u32,
        chunk_index: u64,
        chunk_len: u32,
        chunk_digest: Digest,
    ) -> Result<Self> {
        let max = crate::chunking::MAX_CHUNK_SIZE;
        if u64::from(chunk_len) > max {
            return Err(Error::ChunkTooLarge {
                len: u64::from(chunk_len),
                max,
            });
        }
        Ok(ChunkHeader {
            session_id,
            file_index,
            chunk_index,
            chunk_len,
            chunk_digest,
        })
    }

    /// Builds a header for a chunk of known bytes, hashing them.
    pub fn for_payload(
        session_id: SessionId,
        file_index: u32,
        chunk_index: u64,
        payload: &[u8],
    ) -> Result<Self> {
        let len = u32::try_from(payload.len()).map_err(|_| Error::OutOfRange {
            what: "chunk length",
        })?;
        ChunkHeader::new(
            session_id,
            file_index,
            chunk_index,
            len,
            Digest::of(payload),
        )
    }

    /// Writes the header. The reserved field is written as zero.
    #[must_use]
    pub fn encode(&self) -> [u8; CHUNK_HEADER_LEN] {
        let mut out = [0u8; CHUNK_HEADER_LEN];
        let mut at = 0;
        out[at..at + SESSION_ID_LEN].copy_from_slice(self.session_id.as_bytes());
        at += SESSION_ID_LEN;
        out[at..at + FILE_INDEX_LEN].copy_from_slice(&self.file_index.to_be_bytes());
        at += FILE_INDEX_LEN;
        out[at..at + CHUNK_INDEX_LEN].copy_from_slice(&self.chunk_index.to_be_bytes());
        at += CHUNK_INDEX_LEN;
        out[at..at + CHUNK_LEN_LEN].copy_from_slice(&self.chunk_len.to_be_bytes());
        at += CHUNK_LEN_LEN;
        // at + RESERVED_LEN: left as zeros.
        at += RESERVED_LEN;
        out[at..at + DIGEST_LEN].copy_from_slice(self.chunk_digest.as_bytes());
        out
    }

    /// Reads a header. The reserved field is ignored, so a future version may
    /// put something in it without this one refusing the frame.
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        if bytes.len() < CHUNK_HEADER_LEN {
            return Err(Error::TruncatedChunkHeader {
                available: bytes.len(),
                needed: CHUNK_HEADER_LEN,
            });
        }
        let mut at = 0;
        let session_id = SessionId::from_slice(&bytes[at..at + SESSION_ID_LEN])?;
        at += SESSION_ID_LEN;
        let file_index = u32::from_be_bytes(read_array::<FILE_INDEX_LEN>(
            &bytes[at..at + FILE_INDEX_LEN],
        )?);
        at += FILE_INDEX_LEN;
        let chunk_index = u64::from_be_bytes(read_array::<CHUNK_INDEX_LEN>(
            &bytes[at..at + CHUNK_INDEX_LEN],
        )?);
        at += CHUNK_INDEX_LEN;
        let chunk_len =
            u32::from_be_bytes(read_array::<CHUNK_LEN_LEN>(&bytes[at..at + CHUNK_LEN_LEN])?);
        at += CHUNK_LEN_LEN;
        at += RESERVED_LEN;
        let chunk_digest = Digest::from_slice(&bytes[at..at + DIGEST_LEN])?;
        ChunkHeader::new(session_id, file_index, chunk_index, chunk_len, chunk_digest)
    }
}

fn read_array<const N: usize>(slice: &[u8]) -> Result<[u8; N]> {
    slice.try_into().map_err(|_| Error::OutOfRange {
        what: "chunk header field",
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn header() -> ChunkHeader {
        ChunkHeader::new(
            SessionId::from_bytes([0xab; 16]),
            7,
            1_234_567,
            4096,
            Digest::of(b"chunk"),
        )
        .expect("valid header")
    }

    #[test]
    fn the_header_is_68_bytes_and_matches_the_documented_field_sum() {
        // 16 + 4 + 8 + 4 + 4 + 32.
        assert_eq!(CHUNK_HEADER_LEN, 68);
        assert_eq!(CHUNK_HEADER_LEN, header().encode().len());
        assert_eq!(CHUNK_HEADER_LEN, 16 + 4 + 8 + 4 + 4 + 32);
    }

    #[test]
    fn encode_then_decode_round_trips() {
        let original = header();
        let bytes = original.encode();
        let decoded = ChunkHeader::decode(&bytes).expect("round trip");
        assert_eq!(decoded, original);
    }

    #[test]
    fn fields_land_at_the_documented_offsets() {
        let bytes = header().encode();
        assert_eq!(&bytes[0..16], &[0xab; 16]);
        assert_eq!(&bytes[16..20], &7u32.to_be_bytes());
        assert_eq!(&bytes[20..28], &1_234_567u64.to_be_bytes());
        assert_eq!(&bytes[28..32], &4096u32.to_be_bytes());
        assert_eq!(&bytes[32..36], &[0, 0, 0, 0], "reserved must be zero");
        assert_eq!(&bytes[36..68], Digest::of(b"chunk").as_bytes());
    }

    #[test]
    fn the_reserved_field_is_ignored_on_read() {
        let mut bytes = header().encode();
        bytes[32..36].copy_from_slice(&[0xde, 0xad, 0xbe, 0xef]);
        let decoded = ChunkHeader::decode(&bytes).expect("reserved bytes are not our business");
        assert_eq!(decoded.chunk_len, 4096);
    }

    #[test]
    fn a_truncated_header_is_an_error_not_a_panic() {
        let bytes = header().encode();
        for len in 0..CHUNK_HEADER_LEN {
            let err = ChunkHeader::decode(&bytes[..len]).expect_err("must be truncated");
            assert!(matches!(err, Error::TruncatedChunkHeader { .. }));
        }
        assert!(ChunkHeader::decode(&bytes[..CHUNK_HEADER_LEN]).is_ok());
    }

    #[test]
    fn an_oversized_chunk_len_is_rejected() {
        let err = ChunkHeader::new(
            SessionId::from_bytes([0; 16]),
            0,
            0,
            u32::MAX,
            Digest::of(b""),
        )
        .expect_err("over the maximum");
        assert!(matches!(err, Error::ChunkTooLarge { .. }));
    }

    #[test]
    fn session_ids_round_trip_through_hex() {
        let id = SessionId::from_bytes([0x0f; 16]);
        assert_eq!(id.to_hex().len(), 32);
        assert_eq!(SessionId::from_slice(id.as_bytes()).expect("ok"), id);
        assert!(SessionId::from_slice(&[0u8; 15]).is_err());
    }
}
