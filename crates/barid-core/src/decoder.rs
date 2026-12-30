//! A streaming frame decoder that takes bytes and hands back frames.
//!
//! The transport hands this decoder whatever the socket produced, which may be
//! half a header, two frames, or a frame type this version has never heard of.
//! The decoder does no IO: [`FrameDecoder::push`] adds bytes and
//! [`FrameDecoder::next_frame`] returns the next frame, a skipped unknown frame, or
//! nothing yet.
//!
//! A decoder handed random bytes reports an error and stops; it never panics and
//! never allocates on a length it has not first checked against the protocol
//! maximum.

use crate::error::{Error, Result};
use crate::frame::{
    Frame, FrameHeader, FrameType, FRAME_HEADER_LEN, MAX_CONTROL_PAYLOAD, MAX_DATA_PAYLOAD,
};

/// What one call to [`FrameDecoder::next_frame`] produced.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decoded {
    /// A frame this version understands.
    Frame(Frame),
    /// A frame type this version does not know. Its payload has been skipped,
    /// as `protocol-specification.md` §3.5 requires.
    Skipped {
        /// The unknown type byte.
        frame_type: u8,
        /// How many payload bytes were skipped.
        payload_len: u32,
    },
}

/// Incremental decoder over a growing byte buffer.
#[derive(Debug, Clone)]
pub struct FrameDecoder {
    buffer: Vec<u8>,
    cursor: usize,
    failed: bool,
}

/// The most bytes the decoder will hold while waiting for a frame to complete.
const MAX_BUFFERED: usize = FRAME_HEADER_LEN + MAX_DATA_PAYLOAD as usize;

impl Default for FrameDecoder {
    fn default() -> Self {
        Self::new()
    }
}

impl FrameDecoder {
    /// Creates an empty decoder.
    #[must_use]
    pub fn new() -> Self {
        FrameDecoder {
            buffer: Vec::new(),
            cursor: 0,
            failed: false,
        }
    }

    /// How many unconsumed bytes are waiting.
    #[must_use]
    pub fn buffered(&self) -> usize {
        self.buffer.len() - self.cursor
    }

    /// Whether the decoder has hit an error and stopped.
    #[must_use]
    pub const fn is_failed(&self) -> bool {
        self.failed
    }

    /// Adds bytes from the transport.
    ///
    /// Fails if the buffer would grow past the largest frame the protocol
    /// permits, which can only happen if the caller keeps pushing without
    /// draining.
    pub fn push(&mut self, bytes: &[u8]) -> Result<()> {
        if self.failed {
            return Err(Error::OutOfRange {
                what: "decoder state after an earlier error",
            });
        }
        self.buffer.extend_from_slice(bytes);
        if self.buffered() > MAX_BUFFERED {
            self.failed = true;
            return Err(Error::PayloadTooLarge {
                len: self.buffered() as u64,
                max: MAX_BUFFERED as u64,
            });
        }
        Ok(())
    }

    /// Returns the next complete frame, or `None` if more bytes are needed.
    ///
    /// After an error the decoder reports the error once and then returns `None`
    /// for good; the connection is expected to close.
    pub fn next_frame(&mut self) -> Option<Result<Decoded>> {
        if self.failed {
            return None;
        }
        if self.buffered() < FRAME_HEADER_LEN {
            self.compact();
            return None;
        }
        let window = &self.buffer[self.cursor..];
        let payload_len = match FrameHeader::decode_payload_len(window) {
            Ok(len) => len,
            Err(err) => {
                self.failed = true;
                return Some(Err(err));
            }
        };
        let type_byte = window[0];
        let frame_type = FrameType::from_byte(type_byte);
        let max = match frame_type {
            Some(known) => known.max_payload(),
            None => MAX_DATA_PAYLOAD.max(MAX_CONTROL_PAYLOAD),
        };
        if u64::from(payload_len) > max {
            self.failed = true;
            return Some(Err(Error::PayloadTooLarge {
                len: u64::from(payload_len),
                max,
            }));
        }
        let total = FRAME_HEADER_LEN + payload_len as usize;
        if window.len() < total {
            self.compact();
            return None;
        }
        let decoded = match frame_type {
            None => Decoded::Skipped {
                frame_type: type_byte,
                payload_len,
            },
            Some(known) => {
                let header = match FrameHeader::new(known, payload_len) {
                    Ok(header) => header,
                    Err(err) => {
                        self.failed = true;
                        return Some(Err(err));
                    }
                };
                Decoded::Frame(Frame {
                    header,
                    payload: window[FRAME_HEADER_LEN..total].to_vec(),
                })
            }
        };
        self.cursor += total;
        self.compact();
        Some(Ok(decoded))
    }

    fn compact(&mut self) {
        if self.cursor > 0 {
            self.buffer.drain(..self.cursor);
            self.cursor = 0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chunk::SessionId;
    use serde_json::json;

    fn control(type_name: &str) -> Frame {
        Frame::control(&json!({"type": type_name})).expect("encode")
    }

    #[test]
    fn two_frames_pushed_at_once_come_back_in_order() {
        let mut decoder = FrameDecoder::new();
        let mut bytes = control("PING").encode();
        bytes.extend_from_slice(&control("PONG").encode());
        decoder.push(&bytes).expect("push");
        let first = decoder.next_frame().expect("first").expect("ok");
        let second = decoder.next_frame().expect("second").expect("ok");
        assert!(decoder.next_frame().is_none());
        match (first, second) {
            (Decoded::Frame(a), Decoded::Frame(b)) => {
                assert_eq!(a.control_message().expect("parse").kind.as_str(), "PING");
                assert_eq!(b.control_message().expect("parse").kind.as_str(), "PONG");
            }
            other => panic!("expected two frames, got {other:?}"),
        }
    }

    #[test]
    fn a_frame_split_across_pushes_reassembles() {
        let frame = Frame::data(SessionId::from_bytes([1; 16]), 0, 0, &[7u8; 100]).expect("encode");
        let bytes = frame.encode();
        let mut decoder = FrameDecoder::new();
        for byte in &bytes {
            decoder.push(&[*byte]).expect("push");
            // Nothing can come out until the last byte arrives.
            if decoder.buffered() < bytes.len() {
                assert!(decoder.next_frame().is_none());
            }
        }
        let decoded = decoder.next_frame().expect("frame").expect("ok");
        match decoded {
            Decoded::Frame(f) => assert_eq!(f, frame),
            other => panic!("expected a frame, got {other:?}"),
        }
        assert_eq!(decoder.buffered(), 0);
    }

    #[test]
    fn an_unknown_frame_type_is_skipped_and_the_next_frame_still_decodes() {
        let mut bytes = vec![0x7fu8, 0, 0, 0, 0, 0, 0, 5];
        bytes.extend_from_slice(b"hello");
        bytes.extend_from_slice(&control("PING").encode());
        let mut decoder = FrameDecoder::new();
        decoder.push(&bytes).expect("push");
        match decoder.next_frame().expect("skip").expect("ok") {
            Decoded::Skipped {
                frame_type,
                payload_len,
            } => {
                assert_eq!(frame_type, 0x7f);
                assert_eq!(payload_len, 5);
            }
            other => panic!("expected a skip, got {other:?}"),
        }
        let next = decoder.next_frame().expect("frame").expect("ok");
        assert!(matches!(next, Decoded::Frame(_)));
    }

    #[test]
    fn an_oversized_announced_length_fails_without_allocating() {
        // A data frame announcing 1 GiB.
        let mut bytes = vec![0x02u8, 0, 0, 0];
        bytes.extend_from_slice(&(1024u32 * 1024 * 1024).to_be_bytes());
        let mut decoder = FrameDecoder::new();
        decoder.push(&bytes).expect("push");
        let err = decoder.next_frame().expect("error").expect_err("too large");
        assert_eq!(err.protocol_code(), 1002);
        assert!(decoder.is_failed());
        assert!(decoder.next_frame().is_none());
    }

    #[test]
    fn pushing_after_a_failure_is_refused() {
        let mut decoder = FrameDecoder::new();
        let mut bytes = vec![0x01u8, 0, 0, 0];
        bytes.extend_from_slice(&u32::MAX.to_be_bytes());
        decoder.push(&bytes).expect("push");
        assert!(decoder.next_frame().expect("error").is_err());
        assert!(decoder.push(b"more").is_err());
    }
}
