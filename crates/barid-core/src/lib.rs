//! The pure logic of the Barid transfer protocol.
//!
//! This crate is the part of the protocol that can be decided without a socket,
//! a phone or a window: how a frame is laid out on the wire, how a file is cut
//! into chunks, how chunks and files are hashed and checked, which states a
//! transfer may move through, how an interrupted transfer resumes, and how two
//! peers agree on a protocol version.
//!
//! It deliberately contains no networking, no mDNS, no TLS, no pairing, no file
//! system access and nothing platform specific. Everything here is a function of
//! its inputs, which is why the tests are fast and run anywhere Rust does. See
//! `README.md` in this crate for what is out of scope and why.
//!
//! The normative source for the wire format is `docs/protocol/` in the repository.
//! Where this crate had to choose something the documents leave open, the choice
//! is documented at the item and listed in the README's "Where the spec is thin"
//! section.
//!
//! ```
//! use barid_core::chunk::SessionId;
//! use barid_core::chunking::{ChunkPlan, DEFAULT_CHUNK_SIZE};
//! use barid_core::frame::{Frame, FrameType};
//!
//! let plan = ChunkPlan::new(1024 * 1024, DEFAULT_CHUNK_SIZE)?;
//! assert_eq!(plan.chunk_count(), 2);
//!
//! let frame = Frame::data(SessionId::from_bytes([0u8; 16]), 0, 0, &[1, 2, 3])?;
//! assert_eq!(frame.header.frame_type, FrameType::Data);
//! let (header, body) = frame.chunk()?;
//! assert_eq!(header.chunk_index, 0);
//! assert_eq!(body, &[1, 2, 3]);
//! # Ok::<(), barid_core::Error>(())
//! ```

#![forbid(unsafe_code)]
#![deny(missing_docs)]
#![deny(missing_debug_implementations)]

pub mod chunk;
pub mod chunking;
pub mod decoder;
pub mod error;
pub mod frame;
pub mod integrity;
pub mod manifest;
pub mod resume;
pub mod session;
pub mod version;

pub use error::{Error, Result};

/// The protocol name a peer puts in `HELLO.protocol`.
///
/// The documents still write `CTP` (Caring Transfer Protocol) in places; the
/// product and the protocol are being renamed to Barid and BTP. This crate uses
/// the new name so it does not add occurrences of the old one.
pub const PROTOCOL_NAME: &str = "BTP";

/// The version of the protocol this crate implements.
pub const PROTOCOL_VERSION: version::Version = version::Version::new(1);
