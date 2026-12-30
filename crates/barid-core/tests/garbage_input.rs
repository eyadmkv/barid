//! What the crate does when it is handed bytes it did not expect.
//!
//! A protocol decoder is fed by the network, so every parser here must either
//! return a value or an error. None of them may panic, allocate on an unverified
//! length, or loop forever. These tests drive the parsers with deterministic
//! pseudo-random bytes so a failure is reproducible from its seed.

use barid_core::chunk::{ChunkHeader, SessionId};
use barid_core::chunking::DEFAULT_CHUNK_SIZE;
use barid_core::decoder::{Decoded, FrameDecoder};
use barid_core::frame::{ControlMessage, Frame, FrameType};
use barid_core::integrity::Digest;

/// A small deterministic generator, so a failing seed can be replayed.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Rng(seed | 1)
    }

    fn next_u64(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn bytes(&mut self, len: usize) -> Vec<u8> {
        let mut out = Vec::with_capacity(len);
        while out.len() < len {
            out.extend_from_slice(&self.next_u64().to_le_bytes());
        }
        out.truncate(len);
        out
    }

    fn below(&mut self, bound: usize) -> usize {
        if bound == 0 {
            0
        } else {
            (self.next_u64() % bound as u64) as usize
        }
    }
}

#[test]
fn a_decoder_fed_random_bytes_never_panics() {
    for seed in 0..300u64 {
        let mut rng = Rng::new(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15));
        let len = rng.below(4096);
        let bytes = rng.bytes(len);
        let mut decoder = FrameDecoder::new();
        let mut offset = 0;
        while offset < bytes.len() {
            let step = 1 + rng.below(64);
            let end = (offset + step).min(bytes.len());
            if decoder.push(&bytes[offset..end]).is_err() {
                break;
            }
            offset = end;
            while let Some(item) = decoder.next_frame() {
                match item {
                    Ok(Decoded::Frame(frame)) => {
                        assert_eq!(frame.payload.len(), frame.header.payload_len as usize);
                    }
                    Ok(Decoded::Skipped { payload_len, .. }) => {
                        // A skipped frame was still length-checked against the
                        // protocol maximum before its bytes were dropped.
                        assert!(u64::from(payload_len) <= barid_core::frame::MAX_DATA_PAYLOAD);
                    }
                    Err(_) => break,
                }
            }
            if decoder.is_failed() {
                break;
            }
        }
    }
}

#[test]
fn a_decoder_given_a_valid_stream_of_mixed_frames_keeps_only_the_known_ones() {
    let mut rng = Rng::new(99);
    let mut stream = Vec::new();
    let mut expected_frames = 0;
    for step in 0..40 {
        match step % 4 {
            0 | 1 => {
                let chunk_len = 1 + rng.below(2000);
                let chunk = rng.bytes(chunk_len);
                let frame = Frame::data(
                    SessionId::from_bytes([step as u8; 16]),
                    0,
                    step as u64,
                    &chunk,
                )
                .expect("valid chunk");
                stream.extend_from_slice(&frame.encode());
                expected_frames += 1;
            }
            2 => {
                let frame = Frame::control(&serde_json::json!({"type": "PING", "ts": step}))
                    .expect("valid control");
                stream.extend_from_slice(&frame.encode());
                expected_frames += 1;
            }
            _ => {
                // An unknown frame type of a random length, which must be skipped.
                let len = rng.below(64) as u32;
                stream.push(0x40 + (step % 0x40) as u8);
                stream.extend_from_slice(&[0, 0, 0]);
                stream.extend_from_slice(&len.to_be_bytes());
                stream.extend_from_slice(&rng.bytes(len as usize));
            }
        }
    }
    let mut decoder = FrameDecoder::new();
    decoder.push(&stream).expect("push");
    let mut seen = 0;
    while let Some(item) = decoder.next_frame() {
        match item.expect("no error on a well-formed stream") {
            Decoded::Frame(_) => seen += 1,
            Decoded::Skipped { .. } => {}
        }
    }
    assert_eq!(seen, expected_frames);
    assert_eq!(decoder.buffered(), 0);
}

#[test]
fn a_chunk_header_built_from_random_bytes_never_panics() {
    for seed in 0..500u64 {
        let mut rng = Rng::new(seed.wrapping_add(7));
        let bytes = rng.bytes(68);
        if let Ok(header) = ChunkHeader::decode(&bytes) {
            // Whatever it decoded to must re-encode to the same 68 bytes, except
            // for the reserved field which is normalised to zero.
            let re_encoded = header.encode();
            assert_eq!(re_encoded.len(), 68);
            assert_eq!(&re_encoded[32..36], &[0, 0, 0, 0]);
            let again = ChunkHeader::decode(&re_encoded).expect("stable");
            assert_eq!(again, header);
        }
        // Random short slices must error, not panic.
        let short_len = rng.below(68);
        let short = rng.bytes(short_len);
        let _ = ChunkHeader::decode(&short);
    }
}

#[test]
fn a_control_payload_built_from_random_bytes_never_panics() {
    for seed in 0..500u64 {
        let mut rng = Rng::new(seed.wrapping_mul(31).wrapping_add(3));
        let len = rng.below(512);
        let bytes = rng.bytes(len);
        let _ = ControlMessage::parse(&bytes);
    }
    // Valid UTF-8 that is not JSON, and JSON that is not an object.
    for payload in [
        &b"\xff\xfe\x00"[..],
        &b"{\"type\":\"PING\""[..],
        &b"\"a string\""[..],
        &b"null"[..],
        &b"{\"type\":null}"[..],
    ] {
        assert!(ControlMessage::parse(payload).is_err());
    }
}

#[test]
fn a_digest_built_from_random_hex_never_panics() {
    let mut rng = Rng::new(4242);
    for _ in 0..200 {
        let text_len = rng.below(80);
        let text: String = rng
            .bytes(text_len)
            .iter()
            .map(|byte| char::from(b'0' + (byte % 75)))
            .collect();
        let _ = Digest::from_hex(&text);
    }
    for len in 0..200usize {
        let text = "a".repeat(len);
        let _ = Digest::from_hex(&text);
    }
}

#[test]
fn a_frame_split_at_every_possible_boundary_still_decodes() {
    let chunk = vec![0x5a_u8; DEFAULT_CHUNK_SIZE as usize / 64];
    let frame = Frame::data(SessionId::from_bytes([1; 16]), 3, 4, &chunk).expect("valid");
    let bytes = frame.encode();
    for split in [0usize, 1, 4, 7, 8, 9, 67, 68, 69, bytes.len() - 1] {
        if split > bytes.len() {
            continue;
        }
        let mut decoder = FrameDecoder::new();
        decoder.push(&bytes[..split]).expect("first part");
        let first = decoder.next_frame();
        if split < bytes.len() {
            assert!(first.is_none(), "split at {split} must wait for more bytes");
            decoder.push(&bytes[split..]).expect("second part");
        }
        let decoded = decoder.next_frame().expect("frame").expect("ok");
        match decoded {
            Decoded::Frame(decoded) => {
                assert_eq!(decoded.header.frame_type, FrameType::Data);
                assert_eq!(decoded, frame);
            }
            other => panic!("expected a frame at split {split}, got {other:?}"),
        }
    }
}
