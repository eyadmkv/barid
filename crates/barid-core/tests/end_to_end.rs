//! A whole transfer, simulated with no network and no file system.
//!
//! The point of these tests is that the pieces agree with each other: the same
//! bytes go through chunking, framing, the frame decoder, the chunk header, the
//! resume record and the two state machines, and what comes out is the file that
//! went in. A mistake in any one of them shows up here as a wrong byte, a wrong
//! state or a rejected move.

use barid_core::chunk::{ChunkHeader, SessionId};
use barid_core::chunking::{ChunkPlan, ChunkSplitter, DEFAULT_CHUNK_SIZE};
use barid_core::decoder::{Decoded, FrameDecoder};
use barid_core::frame::{Frame, MessageKind};
use barid_core::integrity::{Digest, FileHasher};
use barid_core::manifest::{FileEntry, Manifest};
use barid_core::resume::ResumeState;
use barid_core::session::{
    ReceiverEvent, ReceiverSession, ReceiverState, SenderEvent, SenderSession, SenderState,
};

const SESSION: SessionId = SessionId::from_bytes([0x5a; 16]);

fn payload(len: usize, seed: u64) -> Vec<u8> {
    let mut state = seed | 1;
    let mut out = Vec::with_capacity(len);
    while out.len() < len {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        out.extend_from_slice(&state.to_le_bytes());
    }
    out.truncate(len);
    out
}

fn manifest_for(files: &[(&str, &[u8])]) -> Manifest {
    let entries = files
        .iter()
        .map(|(id, bytes)| {
            FileEntry::new(
                *id,
                format!("{id}.bin"),
                format!("{id}.bin"),
                bytes.len() as u64,
                "application/octet-stream",
                &Digest::of(bytes).to_hex(),
            )
            .expect("entry")
        })
        .collect();
    Manifest::new(entries).expect("manifest")
}

/// The sender's frames for one file's chunks, as one byte stream.
fn frames_for(file_index: u32, data: &[u8], chunk_size: u64) -> Vec<u8> {
    let splitter = ChunkSplitter::new(data, chunk_size).expect("split");
    let mut stream = Vec::new();
    for (index, chunk) in splitter.chunks() {
        let frame = Frame::data(SESSION, file_index, index, chunk).expect("frame");
        stream.extend_from_slice(&frame.encode());
    }
    stream
}

#[test]
fn a_two_file_transfer_arrives_byte_for_byte() {
    let file_a = payload(1024 * 1024 + 5, 1);
    let file_b = payload(700_000, 2);
    let manifest = manifest_for(&[("f1", &file_a), ("f2", &file_b)]);
    let hash = manifest.hash();

    // Both sides agree on the session.
    let mut sender = SenderSession::new(hash);
    let mut receiver = ReceiverSession::new(hash);
    let mut progress = ResumeState::new(hash, &manifest, DEFAULT_CHUNK_SIZE).expect("state");

    sender.apply(SenderEvent::OfferSent).expect("offer");
    receiver.apply(ReceiverEvent::OfferReceived).expect("offer");
    receiver
        .apply(ReceiverEvent::OfferApproved)
        .expect("approved");
    sender.apply(SenderEvent::OfferAccepted).expect("ack");
    receiver.apply(ReceiverEvent::BeginReceived).expect("begin");
    assert_eq!(sender.state(), SenderState::Active);
    assert_eq!(receiver.state(), ReceiverState::Receiving);

    let mut received: Vec<Vec<u8>> = Vec::new();
    for (file_index, data) in [(0u32, &file_a), (1u32, &file_b)] {
        let mut decoder = FrameDecoder::new();
        decoder
            .push(&frames_for(file_index, data, DEFAULT_CHUNK_SIZE))
            .expect("push");
        let mut hasher = FileHasher::new();
        let mut collected: Vec<u8> = Vec::new();
        let file_progress = progress.file_mut(file_index as usize).expect("file");
        while let Some(item) = decoder.next_frame() {
            match item.expect("frame") {
                Decoded::Frame(frame) => {
                    let (header, body) = frame.chunk().expect("chunk");
                    let outcome = file_progress
                        .accept_chunk(SESSION, &header, body)
                        .expect("chunk accepted");
                    assert_eq!(outcome, barid_core::resume::ChunkOutcome::Accepted);
                    hasher.push_chunk(body);
                    collected.extend_from_slice(body);
                    sender.apply(SenderEvent::ChunksSent).expect("sent");
                }
                Decoded::Skipped { .. } => panic!("no unknown frames in this stream"),
            }
        }
        assert!(file_progress.is_complete());
        assert_eq!(
            collected, *data,
            "file {file_index} must match byte for byte"
        );
        file_progress
            .verify_file(hasher.finish())
            .expect("whole-file hash matches");
        assert_eq!(
            hasher.finish(),
            manifest.file(file_index as usize).expect("entry").sha256
        );
        received.push(collected);
    }
    assert_eq!(received[0], file_a);
    assert_eq!(received[1], file_b);

    sender.apply(SenderEvent::FilesStreamed).expect("streamed");
    receiver
        .apply(ReceiverEvent::AllChunksReceived)
        .expect("all in");
    receiver
        .apply(ReceiverEvent::AllVerified)
        .expect("verified");
    sender.apply(SenderEvent::AllVerified).expect("verified");
    assert_eq!(receiver.state(), ReceiverState::Done);
    assert_eq!(sender.state(), SenderState::Done);
    assert!(progress.is_complete());
}

#[test]
fn an_interrupted_transfer_resumes_from_the_right_chunk_and_twice_is_safe() {
    let data = payload(4 * DEFAULT_CHUNK_SIZE as usize + 999, 7);
    let manifest = manifest_for(&[("f1", &data)]);
    let hash = manifest.hash();
    let plan = ChunkPlan::new(data.len() as u64, DEFAULT_CHUNK_SIZE).expect("plan");
    assert_eq!(plan.chunk_count(), 5);

    let mut sender = SenderSession::new(hash);
    let mut receiver = ReceiverSession::new(hash);
    let mut progress = ResumeState::new(hash, &manifest, DEFAULT_CHUNK_SIZE).expect("state");
    sender.apply(SenderEvent::OfferSent).expect("offer");
    sender.apply(SenderEvent::OfferAccepted).expect("ack");
    receiver.apply(ReceiverEvent::OfferReceived).expect("offer");
    receiver
        .apply(ReceiverEvent::OfferApproved)
        .expect("approved");
    receiver.apply(ReceiverEvent::BeginReceived).expect("begin");

    // Send the first two chunks, then the connection drops.
    let splitter = ChunkSplitter::new(&data, DEFAULT_CHUNK_SIZE).expect("split");
    let mut stream = Vec::new();
    for (index, chunk) in splitter.chunks().take(2) {
        let frame = Frame::data(SESSION, 0, index, chunk).expect("frame");
        stream.extend_from_slice(&frame.encode());
    }
    let mut decoder = FrameDecoder::new();
    decoder.push(&stream).expect("push");
    {
        let file = progress.file_mut(0).expect("file");
        while let Some(item) = decoder.next_frame() {
            let Decoded::Frame(frame) = item.expect("frame") else {
                panic!("unexpected skip");
            };
            let (header, body) = frame.chunk().expect("chunk");
            file.accept_chunk(SESSION, &header, body).expect("accepted");
        }
        assert_eq!(file.bytes_ok(), 2 * DEFAULT_CHUNK_SIZE);
        assert_eq!(file.next_chunk(), Some(2));
    }
    sender.apply(SenderEvent::PauseRequested).expect("paused");
    receiver
        .apply(ReceiverEvent::PauseRequested)
        .expect("paused");
    assert_eq!(sender.state(), SenderState::Paused);
    assert_eq!(receiver.state(), ReceiverState::Paused);

    // Both sides compute the same resume plan, twice, and get the same answer.
    let first = progress.plan();
    let second = progress.plan();
    assert_eq!(first, second);
    assert_eq!(first.files[0].next_chunk, Some(2));
    assert_eq!(first.files[0].ranges, vec![2..5]);
    assert_eq!(first.chunks_remaining(), 3);
    assert_eq!(first.manifest_hash, hash);

    // A resume with a different manifest is refused.
    sender
        .resume(manifest_for(&[("f1", &payload(1, 3))]).hash())
        .expect_err("different manifest");

    sender.resume(hash).expect("resume");
    receiver.resume(hash).expect("resume");
    assert_eq!(sender.state(), SenderState::Active);
    assert_eq!(receiver.state(), ReceiverState::Receiving);

    // Send the rest, following the plan's ranges.
    let mut rest = Vec::new();
    for range in &first.files[0].ranges {
        for index in range.clone() {
            let offset = (index * DEFAULT_CHUNK_SIZE) as usize;
            let end = (offset + DEFAULT_CHUNK_SIZE as usize).min(data.len());
            let frame = Frame::data(SESSION, 0, index, &data[offset..end]).expect("frame");
            rest.extend_from_slice(&frame.encode());
        }
    }
    let mut decoder = FrameDecoder::new();
    decoder.push(&rest).expect("push");
    let mut hasher = FileHasher::new();
    {
        let file = progress.file_mut(0).expect("file");
        // Re-offer the first two chunks first: a duplicate must change nothing.
        for (index, chunk) in splitter.chunks().take(2) {
            let header = ChunkHeader::for_payload(SESSION, 0, index, chunk).expect("header");
            assert_eq!(
                file.accept_chunk(SESSION, &header, chunk).expect("dup"),
                barid_core::resume::ChunkOutcome::Duplicate
            );
        }
        assert_eq!(file.bytes_ok(), 2 * DEFAULT_CHUNK_SIZE);
        while let Some(item) = decoder.next_frame() {
            let Decoded::Frame(frame) = item.expect("frame") else {
                panic!("unexpected skip");
            };
            let (header, body) = frame.chunk().expect("chunk");
            file.accept_chunk(SESSION, &header, body).expect("accepted");
        }
        assert!(file.is_complete());
        assert_eq!(file.bytes_ok(), data.len() as u64);
        hasher.push_chunk(&data);
        file.verify_file(hasher.finish()).expect("hash matches");
    }

    // Resuming a third time has nothing left to do.
    let third = progress.plan();
    assert!(third.is_empty());
    assert_eq!(third.chunks_remaining(), 0);
    assert_eq!(third.files[0].next_chunk, None);
}

#[test]
fn a_corrupted_chunk_in_the_stream_is_refused_and_leaves_the_file_resumable() {
    let data = payload(2 * DEFAULT_CHUNK_SIZE as usize, 11);
    let manifest = manifest_for(&[("f1", &data)]);
    let mut progress =
        ResumeState::new(manifest.hash(), &manifest, DEFAULT_CHUNK_SIZE).expect("state");

    let splitter = ChunkSplitter::new(&data, DEFAULT_CHUNK_SIZE).expect("split");
    let mut stream = Vec::new();
    for (index, chunk) in splitter.chunks() {
        stream.extend_from_slice(
            &Frame::data(SESSION, 0, index, chunk)
                .expect("frame")
                .encode(),
        );
    }
    // Flip one bit in the second chunk's payload, after its hash was computed.
    let flip = stream.len() - 10;
    stream[flip] ^= 0b0001_0000;

    let mut decoder = FrameDecoder::new();
    decoder.push(&stream).expect("push");
    let file = progress.file_mut(0).expect("file");
    let mut accepted = 0;
    let mut failures = 0;
    while let Some(item) = decoder.next_frame() {
        let Decoded::Frame(frame) = item.expect("frame") else {
            panic!("unexpected skip");
        };
        let (header, body) = frame.chunk().expect("chunk");
        match file.accept_chunk(SESSION, &header, body) {
            Ok(_) => accepted += 1,
            Err(err) => {
                assert_eq!(err.protocol_code(), 3004);
                failures += 1;
            }
        }
    }
    assert_eq!(accepted, 1, "the good chunk is kept");
    assert_eq!(failures, 1, "the corrupted chunk is refused");
    assert_eq!(file.next_chunk(), Some(1), "resume starts at the bad chunk");
    assert!(!file.is_complete());
    assert_eq!(file.bytes_ok(), DEFAULT_CHUNK_SIZE);
}

#[test]
fn the_hello_exchange_and_version_negotiation_fit_the_frame_format() {
    use barid_core::version::{negotiate, Version, VersionRange};
    use serde_json::json;

    let hello = Frame::control(&json!({
        "type": "HELLO",
        "protocol": barid_core::PROTOCOL_NAME,
        "version": 1,
        "minVersion": 1,
        "deviceId": "0f1e2d3c4b5a6978",
        "capabilities": ["resume", "folders"],
    }))
    .expect("frame");
    let mut decoder = FrameDecoder::new();
    decoder.push(&hello.encode()).expect("push");
    let decoded = decoder.next_frame().expect("frame").expect("ok");
    let Decoded::Frame(frame) = decoded else {
        panic!("unexpected skip");
    };
    let message = frame.control_message().expect("parses");
    assert_eq!(message.kind, MessageKind::Hello);
    assert_eq!(message.value["protocol"], json!("BTP"));

    let peer_version = message.value["version"].as_u64().expect("number");
    let peer_min = message.value["minVersion"].as_u64().expect("number");
    let peer = VersionRange::new(
        Version::from_wire(peer_version).expect("valid"),
        Version::from_wire(peer_min).expect("valid"),
    )
    .expect("range");
    let ours = VersionRange::exactly(barid_core::PROTOCOL_VERSION).expect("range");
    let agreed = negotiate(ours, peer).expect("overlap");
    assert_eq!(agreed.version, barid_core::PROTOCOL_VERSION);
}
