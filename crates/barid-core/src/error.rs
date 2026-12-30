//! The crate's single error type.
//!
//! Every fallible operation returns [`Error`]. Nothing in this crate panics on
//! malformed input: a decoder handed random bytes reports an error instead.

use core::fmt;

/// Convenience alias for the crate's result type.
pub type Result<T> = core::result::Result<T, Error>;

/// Everything that can go wrong inside the protocol core.
///
/// The variants are grouped by the part of the protocol that raises them. A
/// caller that needs to put an error on the wire maps it to a protocol error
/// code with [`Error::protocol_code`].
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// A frame header arrived with fewer bytes than [`crate::frame::FRAME_HEADER_LEN`].
    TruncatedHeader {
        /// How many header bytes were actually available.
        available: usize,
    },
    /// A frame's payload is shorter than the header says.
    TruncatedPayload {
        /// How many payload bytes were available.
        available: usize,
        /// How many the header announced.
        needed: usize,
    },
    /// The payload announced by a frame header is larger than the protocol allows.
    PayloadTooLarge {
        /// The announced payload length.
        len: u64,
        /// The largest payload permitted for that frame type.
        max: u64,
    },
    /// The frame's one-byte type is not one this version knows.
    ///
    /// The caller is expected to skip the frame rather than fail the connection
    /// (protocol specification §3.5), which is why the byte is carried back.
    UnknownFrameType(u8),
    /// A control frame's payload was not a UTF-8 JSON object.
    MalformedControlPayload,
    /// A control frame's payload was a JSON object without a string `type` key.
    MissingMessageType,
    /// A control message carried a `type` value this crate does not recognise.
    ///
    /// This is not a hard failure: peers must ignore messages they do not know,
    /// so the name is returned for logging and the frame is dropped.
    UnknownMessageType(String),
    /// A data frame's payload was shorter than the chunk header it must start with.
    TruncatedChunkHeader {
        /// How many bytes were available.
        available: usize,
        /// How many the chunk header needs.
        needed: usize,
    },
    /// The chunk length written in the chunk header disagrees with the payload size.
    ChunkLengthMismatch {
        /// The length declared in the chunk header.
        declared: u32,
        /// The number of payload bytes actually present after the header.
        actual: usize,
    },
    /// A chunk is larger than the largest permitted chunk size.
    ChunkTooLarge {
        /// The offending chunk length.
        len: u64,
        /// The largest permitted chunk.
        max: u64,
    },
    /// A negotiated chunk size is outside the protocol's permitted bounds.
    ChunkSizeOutOfRange {
        /// The offending chunk size.
        size: u64,
    },
    /// A digest did not match the bytes it was supposed to cover.
    HashMismatch {
        /// What was expected, as lowercase hex.
        expected: String,
        /// What was computed, as lowercase hex.
        actual: String,
    },
    /// A hex string was not a valid lowercase or uppercase SHA-256 digest.
    InvalidHex,
    /// A file or offset is outside the range this version of the protocol supports.
    OutOfRange {
        /// What was out of range.
        what: &'static str,
    },
    /// A chunk index does not exist for the given file and chunk size.
    ChunkIndexOutOfRange {
        /// The index that was asked for.
        index: u64,
        /// How many chunks the file has.
        count: u64,
    },
    /// A state machine was handed an event it does not accept in its current state.
    IllegalTransition {
        /// The state the machine was in.
        from: &'static str,
        /// The event that was rejected.
        event: &'static str,
    },
    /// A resume was attempted against a different manifest than the one in progress.
    ManifestMismatch {
        /// The manifest hash the session was started with, as lowercase hex.
        expected: String,
        /// The manifest hash that was offered, as lowercase hex.
        actual: String,
    },
    /// The two peers' version ranges do not intersect.
    NoVersionOverlap {
        /// The version this side speaks.
        local: crate::version::Version,
        /// The lowest version this side accepts.
        local_min: crate::version::Version,
        /// The version the peer speaks.
        peer: crate::version::Version,
        /// The lowest version the peer accepts.
        peer_min: crate::version::Version,
    },
    /// A version range was constructed with its floor above its ceiling.
    InvalidVersionRange {
        /// The version.
        version: crate::version::Version,
        /// The minimum, which was above `version`.
        min_version: crate::version::Version,
    },
}

impl Error {
    /// The protocol error code (see `docs/protocol/error-codes.md`) this error maps to.
    ///
    /// Errors that are purely local bookkeeping map to the closest framing code.
    #[must_use]
    pub fn protocol_code(&self) -> u16 {
        match self {
            Error::TruncatedHeader { .. }
            | Error::TruncatedPayload { .. }
            | Error::MalformedControlPayload => 1003,
            Error::PayloadTooLarge { .. } | Error::ChunkTooLarge { .. } => 1002,
            Error::UnknownFrameType(_) => 1003,
            Error::MissingMessageType | Error::UnknownMessageType(_) => 1003,
            Error::TruncatedChunkHeader { .. } | Error::ChunkLengthMismatch { .. } => 1003,
            Error::ChunkSizeOutOfRange { .. } => 1002,
            Error::HashMismatch { .. } => 3004,
            Error::InvalidHex => 1003,
            Error::OutOfRange { .. } => 1005,
            Error::ChunkIndexOutOfRange { .. } => 1005,
            Error::IllegalTransition { .. } => 1004,
            Error::ManifestMismatch { .. } => 3005,
            Error::NoVersionOverlap { .. } => 5001,
            Error::InvalidVersionRange { .. } => 5001,
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::TruncatedHeader { available } => {
                write!(f, "frame header truncated: {available} bytes available")
            }
            Error::TruncatedPayload { available, needed } => write!(
                f,
                "frame payload truncated: {available} bytes available, {needed} needed"
            ),
            Error::PayloadTooLarge { len, max } => {
                write!(f, "payload of {len} bytes exceeds the {max} byte limit")
            }
            Error::UnknownFrameType(byte) => write!(f, "unknown frame type 0x{byte:02x}"),
            Error::MalformedControlPayload => {
                write!(f, "control frame payload is not a UTF-8 JSON object")
            }
            Error::MissingMessageType => write!(f, "control message has no string type field"),
            Error::UnknownMessageType(name) => write!(f, "unknown control message type {name:?}"),
            Error::TruncatedChunkHeader { available, needed } => write!(
                f,
                "data payload truncated: {available} bytes, chunk header needs {needed}"
            ),
            Error::ChunkLengthMismatch { declared, actual } => write!(
                f,
                "chunk header declares {declared} bytes but {actual} are present"
            ),
            Error::ChunkTooLarge { len, max } => {
                write!(f, "chunk of {len} bytes exceeds the {max} byte maximum")
            }
            Error::ChunkSizeOutOfRange { size } => write!(f, "chunk size {size} is out of range"),
            Error::HashMismatch { expected, actual } => {
                write!(f, "hash mismatch: expected {expected}, computed {actual}")
            }
            Error::InvalidHex => write!(f, "not a valid hex SHA-256 digest"),
            Error::OutOfRange { what } => write!(f, "{what} is out of range"),
            Error::ChunkIndexOutOfRange { index, count } => {
                write!(
                    f,
                    "chunk index {index} is outside the file's {count} chunks"
                )
            }
            Error::IllegalTransition { from, event } => {
                write!(f, "event {event} is not allowed in state {from}")
            }
            Error::ManifestMismatch { expected, actual } => {
                write!(
                    f,
                    "manifest mismatch: expected {expected}, offered {actual}"
                )
            }
            Error::NoVersionOverlap {
                local,
                local_min,
                peer,
                peer_min,
            } => write!(
                f,
                "no version overlap: local {local} (min {local_min}), peer {peer} (min {peer_min})"
            ),
            Error::InvalidVersionRange {
                version,
                min_version,
            } => write!(
                f,
                "version {version} is below its own minimum {min_version}"
            ),
        }
    }
}

impl std::error::Error for Error {}
