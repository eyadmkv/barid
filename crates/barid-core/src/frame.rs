//! The frame layout: an 8-byte header and two kinds of payload.
//!
//! `protocol-specification.md` §3.1 lays a frame out as:
//!
//! ```text
//! type(1) reserved(3, zero) length(4, uint32 BE) payload(length)
//! ```
//!
//! which is 8 bytes. Two payload kinds follow it: `0x01` a JSON control object
//! and `0x02` a chunk header plus chunk bytes. A frame type this version does not
//! know is skipped using the length field, which is what makes additive
//! evolution possible (§3.5).

use serde_json::Value;

use crate::chunk::{ChunkHeader, SessionId, CHUNK_HEADER_LEN};
use crate::chunking::MAX_CHUNK_SIZE;
use crate::error::{Error, Result};
use crate::integrity::Digest;

/// Width of the frame type field.
pub const FRAME_TYPE_LEN: usize = 1;
/// Width of the reserved field in the frame header.
pub const FRAME_RESERVED_LEN: usize = 3;
/// Width of the payload length field.
pub const FRAME_LENGTH_LEN: usize = 4;

/// Size of the fixed frame header: 1 + 3 + 4 = 8 bytes.
pub const FRAME_HEADER_LEN: usize = FRAME_TYPE_LEN + FRAME_RESERVED_LEN + FRAME_LENGTH_LEN;

const _: () = assert!(FRAME_HEADER_LEN == 8);

/// Frame type byte for a JSON control message.
pub const TYPE_CONTROL: u8 = 0x01;
/// Frame type byte for binary chunk data.
pub const TYPE_DATA: u8 = 0x02;

/// Largest control payload permitted: 1 MiB (§3.4).
pub const MAX_CONTROL_PAYLOAD: u64 = 1024 * 1024;
/// Largest data payload permitted: a chunk header plus the largest chunk (§3.4).
pub const MAX_DATA_PAYLOAD: u64 = CHUNK_HEADER_LEN as u64 + MAX_CHUNK_SIZE;

/// The two frame types this version understands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FrameType {
    /// A JSON control message.
    Control,
    /// A chunk header plus chunk bytes.
    Data,
}

impl FrameType {
    /// Reads a type byte, returning `None` for a type this version does not know.
    #[must_use]
    pub const fn from_byte(byte: u8) -> Option<Self> {
        match byte {
            TYPE_CONTROL => Some(FrameType::Control),
            TYPE_DATA => Some(FrameType::Data),
            _ => None,
        }
    }

    /// The type byte written to the wire.
    #[must_use]
    pub const fn to_byte(self) -> u8 {
        match self {
            FrameType::Control => TYPE_CONTROL,
            FrameType::Data => TYPE_DATA,
        }
    }

    /// The largest payload permitted for this frame type.
    #[must_use]
    pub const fn max_payload(self) -> u64 {
        match self {
            FrameType::Control => MAX_CONTROL_PAYLOAD,
            FrameType::Data => MAX_DATA_PAYLOAD,
        }
    }
}

/// The 8-byte header in front of every frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameHeader {
    /// Which kind of payload follows.
    pub frame_type: FrameType,
    /// How many payload bytes follow the header.
    pub payload_len: u32,
}

impl FrameHeader {
    /// Builds a header, checking the payload against the type's limit.
    pub fn new(frame_type: FrameType, payload_len: u32) -> Result<Self> {
        let len = u64::from(payload_len);
        let max = frame_type.max_payload();
        if len > max {
            return Err(Error::PayloadTooLarge { len, max });
        }
        Ok(FrameHeader {
            frame_type,
            payload_len,
        })
    }

    /// Writes the header. The reserved field is written as zero.
    #[must_use]
    pub fn encode(&self) -> [u8; FRAME_HEADER_LEN] {
        let mut out = [0u8; FRAME_HEADER_LEN];
        out[0] = self.frame_type.to_byte();
        // out[1..4] stays zero.
        out[4..8].copy_from_slice(&self.payload_len.to_be_bytes());
        out
    }

    /// Reads the 8-byte header.
    ///
    /// An unknown frame type is reported as [`Error::UnknownFrameType`] with the
    /// byte, so a caller can skip the payload instead of failing the connection.
    /// The reserved bytes are ignored on read.
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        if bytes.len() < FRAME_HEADER_LEN {
            return Err(Error::TruncatedHeader {
                available: bytes.len(),
            });
        }
        let frame_type = FrameType::from_byte(bytes[0]).ok_or(Error::UnknownFrameType(bytes[0]))?;
        let payload_len = u32::from_be_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
        FrameHeader::new(frame_type, payload_len)
    }

    /// Reads only the payload length, whatever the frame type byte says.
    ///
    /// This is what lets a peer skip a frame it does not understand.
    pub fn decode_payload_len(bytes: &[u8]) -> Result<u32> {
        if bytes.len() < FRAME_HEADER_LEN {
            return Err(Error::TruncatedHeader {
                available: bytes.len(),
            });
        }
        Ok(u32::from_be_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]))
    }
}

/// The control message types this version knows, plus whatever a peer sends.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum MessageKind {
    /// `HELLO`
    Hello,
    /// `HELLO_ACK`
    HelloAck,
    /// `PAIR_REQUEST`
    PairRequest,
    /// `PAIR_CHALLENGE`
    PairChallenge,
    /// `PAIR_RESPONSE`
    PairResponse,
    /// `PAIR_CONFIRM`
    PairConfirm,
    /// `OFFER`
    Offer,
    /// `OFFER_ACK`
    OfferAck,
    /// `REJECT`
    Reject,
    /// `BEGIN`
    Begin,
    /// `PROGRESS_ACK`
    ProgressAck,
    /// `FILE_RESULT`
    FileResult,
    /// `PAUSE`
    Pause,
    /// `RESUME`
    Resume,
    /// `RESUME_QUERY`
    ResumeQuery,
    /// `RESUME_INFO`
    ResumeInfo,
    /// `RESUME_MISSING`
    ResumeMissing,
    /// `CANCEL`
    Cancel,
    /// `SESSION_DONE`
    SessionDone,
    /// `SESSION_ACK`
    SessionAck,
    /// `PING`
    Ping,
    /// `PONG`
    Pong,
    /// `ERR`
    Err,
    /// A type name this version does not know. The message is ignored.
    Unknown(String),
}

impl MessageKind {
    /// The wire name of the message type.
    #[must_use]
    pub fn as_str(&self) -> &str {
        match self {
            MessageKind::Hello => "HELLO",
            MessageKind::HelloAck => "HELLO_ACK",
            MessageKind::PairRequest => "PAIR_REQUEST",
            MessageKind::PairChallenge => "PAIR_CHALLENGE",
            MessageKind::PairResponse => "PAIR_RESPONSE",
            MessageKind::PairConfirm => "PAIR_CONFIRM",
            MessageKind::Offer => "OFFER",
            MessageKind::OfferAck => "OFFER_ACK",
            MessageKind::Reject => "REJECT",
            MessageKind::Begin => "BEGIN",
            MessageKind::ProgressAck => "PROGRESS_ACK",
            MessageKind::FileResult => "FILE_RESULT",
            MessageKind::Pause => "PAUSE",
            MessageKind::Resume => "RESUME",
            MessageKind::ResumeQuery => "RESUME_QUERY",
            MessageKind::ResumeInfo => "RESUME_INFO",
            MessageKind::ResumeMissing => "RESUME_MISSING",
            MessageKind::Cancel => "CANCEL",
            MessageKind::SessionDone => "SESSION_DONE",
            MessageKind::SessionAck => "SESSION_ACK",
            MessageKind::Ping => "PING",
            MessageKind::Pong => "PONG",
            MessageKind::Err => "ERR",
            MessageKind::Unknown(name) => name,
        }
    }

    /// Reads a type name. An unrecognised name is not an error: peers must ignore
    /// messages they do not know (§3.5, `versioning-and-compatibility.md`).
    #[must_use]
    pub fn from_str_lenient(name: &str) -> Self {
        match name {
            "HELLO" => MessageKind::Hello,
            "HELLO_ACK" => MessageKind::HelloAck,
            "PAIR_REQUEST" => MessageKind::PairRequest,
            "PAIR_CHALLENGE" => MessageKind::PairChallenge,
            "PAIR_RESPONSE" => MessageKind::PairResponse,
            "PAIR_CONFIRM" => MessageKind::PairConfirm,
            "OFFER" => MessageKind::Offer,
            "OFFER_ACK" => MessageKind::OfferAck,
            "REJECT" => MessageKind::Reject,
            "BEGIN" => MessageKind::Begin,
            "PROGRESS_ACK" => MessageKind::ProgressAck,
            "FILE_RESULT" => MessageKind::FileResult,
            "PAUSE" => MessageKind::Pause,
            "RESUME" => MessageKind::Resume,
            "RESUME_QUERY" => MessageKind::ResumeQuery,
            "RESUME_INFO" => MessageKind::ResumeInfo,
            "RESUME_MISSING" => MessageKind::ResumeMissing,
            "CANCEL" => MessageKind::Cancel,
            "SESSION_DONE" => MessageKind::SessionDone,
            "SESSION_ACK" => MessageKind::SessionAck,
            "PING" => MessageKind::Ping,
            "PONG" => MessageKind::Pong,
            "ERR" => MessageKind::Err,
            other => MessageKind::Unknown(other.to_string()),
        }
    }

    /// Whether this version understands the message type.
    #[must_use]
    pub const fn is_known(&self) -> bool {
        !matches!(self, MessageKind::Unknown(_))
    }

    /// Every message type this version knows.
    #[must_use]
    pub fn all_known() -> &'static [MessageKind] {
        &KNOWN_KINDS
    }
}

const KNOWN_KINDS: [MessageKind; 23] = [
    MessageKind::Hello,
    MessageKind::HelloAck,
    MessageKind::PairRequest,
    MessageKind::PairChallenge,
    MessageKind::PairResponse,
    MessageKind::PairConfirm,
    MessageKind::Offer,
    MessageKind::OfferAck,
    MessageKind::Reject,
    MessageKind::Begin,
    MessageKind::ProgressAck,
    MessageKind::FileResult,
    MessageKind::Pause,
    MessageKind::Resume,
    MessageKind::ResumeQuery,
    MessageKind::ResumeInfo,
    MessageKind::ResumeMissing,
    MessageKind::Cancel,
    MessageKind::SessionDone,
    MessageKind::SessionAck,
    MessageKind::Ping,
    MessageKind::Pong,
    MessageKind::Err,
];

/// A parsed JSON control message: its type plus the object as sent.
#[derive(Debug, Clone, PartialEq)]
pub struct ControlMessage {
    /// The message type.
    pub kind: MessageKind,
    /// The whole JSON object, including the `type` key.
    pub value: Value,
}

impl ControlMessage {
    /// Builds a control message around a JSON object that already has `type`.
    pub fn new(kind: MessageKind, value: Value) -> Self {
        ControlMessage { kind, value }
    }

    /// Parses a control frame payload.
    ///
    /// The payload must be a UTF-8 JSON object with a string `type` key. Unknown
    /// keys are kept in `value` and do not cause an error, which is what the
    /// protocol requires of both sides.
    pub fn parse(payload: &[u8]) -> Result<Self> {
        let value: Value =
            serde_json::from_slice(payload).map_err(|_| Error::MalformedControlPayload)?;
        let object = value.as_object().ok_or(Error::MalformedControlPayload)?;
        let name = object
            .get("type")
            .and_then(Value::as_str)
            .ok_or(Error::MissingMessageType)?;
        let kind = MessageKind::from_str_lenient(name);
        Ok(ControlMessage { kind, value })
    }

    /// Serialises the message back to a control frame payload.
    pub fn encode(&self) -> Result<Vec<u8>> {
        serde_json::to_vec(&self.value).map_err(|_| Error::MalformedControlPayload)
    }
}

/// One complete frame: its header and its payload bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    /// The frame header.
    pub header: FrameHeader,
    /// The payload bytes, exactly `header.payload_len` of them.
    pub payload: Vec<u8>,
}

impl Frame {
    /// Builds a frame around raw payload bytes.
    pub fn new(frame_type: FrameType, payload: Vec<u8>) -> Result<Self> {
        let len = u32::try_from(payload.len()).map_err(|_| Error::PayloadTooLarge {
            len: payload.len() as u64,
            max: frame_type.max_payload(),
        })?;
        let header = FrameHeader::new(frame_type, len)?;
        Ok(Frame { header, payload })
    }

    /// Builds a control frame around a JSON value.
    pub fn control(value: &Value) -> Result<Self> {
        let payload = serde_json::to_vec(value).map_err(|_| Error::MalformedControlPayload)?;
        Frame::new(FrameType::Control, payload)
    }

    /// Builds a data frame for one chunk, hashing the bytes into the chunk header.
    pub fn data(
        session_id: SessionId,
        file_index: u32,
        chunk_index: u64,
        chunk: &[u8],
    ) -> Result<Self> {
        let header = ChunkHeader::for_payload(session_id, file_index, chunk_index, chunk)?;
        Frame::data_with_header(&header, chunk)
    }

    /// Builds a data frame from a chunk header the caller already has.
    pub fn data_with_header(header: &ChunkHeader, chunk: &[u8]) -> Result<Self> {
        if header.chunk_len as usize != chunk.len() {
            return Err(Error::ChunkLengthMismatch {
                declared: header.chunk_len,
                actual: chunk.len(),
            });
        }
        let mut payload = Vec::with_capacity(CHUNK_HEADER_LEN + chunk.len());
        payload.extend_from_slice(&header.encode());
        payload.extend_from_slice(chunk);
        Frame::new(FrameType::Data, payload)
    }

    /// Serialises the frame: header then payload.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(FRAME_HEADER_LEN + self.payload.len());
        out.extend_from_slice(&self.header.encode());
        out.extend_from_slice(&self.payload);
        out
    }

    /// Reads exactly one frame from the front of `bytes`.
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        let header = FrameHeader::decode(bytes)?;
        let len = header.payload_len as usize;
        let end = FRAME_HEADER_LEN + len;
        if bytes.len() < end {
            return Err(Error::TruncatedPayload {
                available: bytes.len() - FRAME_HEADER_LEN,
                needed: len,
            });
        }
        Ok(Frame {
            header,
            payload: bytes[FRAME_HEADER_LEN..end].to_vec(),
        })
    }

    /// The control message in this frame, if it is a control frame.
    pub fn control_message(&self) -> Result<ControlMessage> {
        if self.header.frame_type != FrameType::Control {
            return Err(Error::MalformedControlPayload);
        }
        ControlMessage::parse(&self.payload)
    }

    /// The chunk header and chunk bytes in this frame, if it is a data frame.
    pub fn chunk(&self) -> Result<(ChunkHeader, &[u8])> {
        if self.header.frame_type != FrameType::Data {
            return Err(Error::TruncatedChunkHeader {
                available: 0,
                needed: CHUNK_HEADER_LEN,
            });
        }
        let header = ChunkHeader::decode(&self.payload)?;
        let body = &self.payload[CHUNK_HEADER_LEN..];
        if body.len() != header.chunk_len as usize {
            return Err(Error::ChunkLengthMismatch {
                declared: header.chunk_len,
                actual: body.len(),
            });
        }
        Ok((header, body))
    }

    /// Checks that the payload hash in the chunk header matches the bytes sent.
    pub fn verify_chunk(&self) -> Result<Digest> {
        let (header, body) = self.chunk()?;
        header.chunk_digest.verify(body)?;
        Ok(header.chunk_digest)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_frame_header_is_8_bytes_and_matches_its_fields() {
        assert_eq!(FRAME_HEADER_LEN, 8);
        assert_eq!(FRAME_HEADER_LEN, 1 + 3 + 4);
        let header = FrameHeader::new(FrameType::Control, 42).expect("valid");
        let bytes = header.encode();
        assert_eq!(bytes.len(), FRAME_HEADER_LEN);
        assert_eq!(bytes[0], 0x01);
        assert_eq!(&bytes[1..4], &[0, 0, 0]);
        assert_eq!(&bytes[4..8], &42u32.to_be_bytes());
    }

    #[test]
    fn header_round_trips_for_both_frame_types() {
        for frame_type in [FrameType::Control, FrameType::Data] {
            let header = FrameHeader::new(frame_type, 7).expect("valid");
            assert_eq!(FrameHeader::decode(&header.encode()).expect("ok"), header);
        }
    }

    #[test]
    fn an_unknown_frame_type_is_reported_with_its_byte() {
        let mut bytes = FrameHeader::new(FrameType::Control, 0)
            .expect("valid")
            .encode();
        bytes[0] = 0x7f;
        match FrameHeader::decode(&bytes) {
            Err(Error::UnknownFrameType(byte)) => assert_eq!(byte, 0x7f),
            other => panic!("expected an unknown type, got {other:?}"),
        }
        // The length is still readable, which is how the frame gets skipped.
        assert_eq!(FrameHeader::decode_payload_len(&bytes).expect("len"), 0);
    }

    #[test]
    fn a_truncated_header_is_an_error_not_a_panic() {
        for len in 0..FRAME_HEADER_LEN {
            let err = FrameHeader::decode(&[0u8; 8][..len]).expect_err("truncated");
            assert!(matches!(err, Error::TruncatedHeader { .. }));
        }
    }

    #[test]
    fn a_payload_over_the_limit_is_rejected() {
        let err = FrameHeader::new(FrameType::Control, u32::MAX).expect_err("too big");
        assert_eq!(err.protocol_code(), 1002);
        let err = FrameHeader::new(FrameType::Data, u32::MAX).expect_err("too big");
        assert_eq!(err.protocol_code(), 1002);
    }

    #[test]
    fn a_control_frame_round_trips_and_keeps_unknown_keys() {
        let value = json!({"type": "OFFER", "sessionId": "aa", "xFuture": 1});
        let frame = Frame::control(&value).expect("encode");
        let decoded = Frame::decode(&frame.encode()).expect("decode");
        assert_eq!(decoded.header.frame_type, FrameType::Control);
        let message = decoded.control_message().expect("parse");
        assert_eq!(message.kind, MessageKind::Offer);
        assert_eq!(message.value["xFuture"], json!(1));
    }

    #[test]
    fn an_unknown_message_kind_is_ignorable_not_an_error() {
        let frame = Frame::control(&json!({"type": "THUMB", "data": "x"})).expect("encode");
        let message = frame.control_message().expect("parses");
        assert!(!message.kind.is_known());
        assert_eq!(message.kind.as_str(), "THUMB");
    }

    #[test]
    fn a_control_payload_that_is_not_an_object_with_a_type_is_an_error() {
        for bad in [
            &b"not json"[..],
            &b"[1,2,3]"[..],
            &b"{}"[..],
            &br#"{"type": 5}"#[..],
            &b""[..],
        ] {
            let frame = Frame::new(FrameType::Control, bad.to_vec()).expect("fits");
            assert!(frame.control_message().is_err(), "{bad:?} must be rejected");
        }
    }

    #[test]
    fn every_known_message_kind_round_trips_through_its_name() {
        for kind in MessageKind::all_known() {
            assert_eq!(&MessageKind::from_str_lenient(kind.as_str()), kind);
            assert!(kind.is_known());
        }
    }

    #[test]
    fn a_data_frame_carries_the_chunk_header_and_verifies() {
        let chunk = vec![9u8; 1000];
        let frame = Frame::data(SessionId::from_bytes([3; 16]), 2, 5, &chunk).expect("encode");
        assert_eq!(frame.header.payload_len as usize, CHUNK_HEADER_LEN + 1000);
        let decoded = Frame::decode(&frame.encode()).expect("decode");
        let (header, body) = decoded.chunk().expect("chunk");
        assert_eq!(header.file_index, 2);
        assert_eq!(header.chunk_index, 5);
        assert_eq!(body, &chunk[..]);
        decoded.verify_chunk().expect("hash matches");
    }

    #[test]
    fn a_data_frame_with_a_flipped_byte_fails_verification() {
        let frame = Frame::data(SessionId::from_bytes([3; 16]), 0, 0, &[1, 2, 3]).expect("encode");
        let mut bytes = frame.encode();
        let last = bytes.len() - 1;
        bytes[last] ^= 0b0000_0001;
        let decoded = Frame::decode(&bytes).expect("decode");
        assert!(decoded.verify_chunk().is_err());
    }

    #[test]
    fn a_data_frame_whose_length_disagrees_with_its_header_is_an_error() {
        let header = ChunkHeader::new(
            SessionId::from_bytes([0; 16]),
            0,
            0,
            10,
            Digest::of(b"0123456789"),
        )
        .expect("valid");
        let err = Frame::data_with_header(&header, b"short").expect_err("mismatch");
        assert!(matches!(err, Error::ChunkLengthMismatch { .. }));
    }

    #[test]
    fn decode_refuses_a_frame_that_is_not_all_there() {
        let frame = Frame::control(&json!({"type": "PING"})).expect("encode");
        let bytes = frame.encode();
        assert!(Frame::decode(&bytes[..bytes.len() - 1]).is_err());
        assert!(Frame::decode(&bytes).is_ok());
    }
}
