//! Resume: which chunks a receiver already holds, and where a sender continues.
//!
//! `chunking-and-resumption.md` requires the receiver to record, per file, the
//! chunks it holds and the first one it is missing, and to persist that before
//! the first byte. This module is that record plus the arithmetic that turns it
//! back into a list of chunks to send.
//!
//! A chunk is only counted once it has been verified and is the length the plan
//! says, so a duplicate chunk on the wire cannot make the byte count drift, and
//! resuming twice from the same state produces the same plan.

use core::ops::Range;

use crate::chunk::{ChunkHeader, SessionId};
use crate::chunking::ChunkPlan;
use crate::error::{Error, Result};
use crate::integrity::Digest;
use crate::manifest::Manifest;

/// The most chunks one file's record may track.
///
/// A bitmap for this many chunks is 64 MiB, which at the 512 KiB default chunk
/// size is a file of about 256 GiB. Past that, a session is out of this version's
/// range (error 1005) rather than a slow allocation.
pub const MAX_TRACKED_CHUNKS: u64 = 512 * 1024 * 1024;

/// A bitset of chunks held, indexed by chunk index.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChunkBitmap {
    bits: Vec<u8>,
    len: u64,
    present: u64,
}

impl ChunkBitmap {
    /// Creates an empty bitmap for `len` chunks.
    pub fn new(len: u64) -> Result<Self> {
        if len > MAX_TRACKED_CHUNKS {
            return Err(Error::OutOfRange {
                what: "chunk count",
            });
        }
        let bytes = usize::try_from(len.div_ceil(8)).map_err(|_| Error::OutOfRange {
            what: "bitmap size",
        })?;
        Ok(ChunkBitmap {
            bits: vec![0u8; bytes],
            len,
            present: 0,
        })
    }

    /// How many chunks the bitmap covers.
    #[must_use]
    pub const fn len(&self) -> u64 {
        self.len
    }

    /// Whether the bitmap covers no chunks at all.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Records a chunk as held, returning `true` if it was not held before.
    pub fn mark(&mut self, index: u64) -> Result<bool> {
        if index >= self.len {
            return Err(Error::ChunkIndexOutOfRange {
                index,
                count: self.len,
            });
        }
        let byte = usize::try_from(index / 8).map_err(|_| Error::OutOfRange {
            what: "bitmap index",
        })?;
        let bit = 1u8 << (index % 8);
        let slot = self.bits.get_mut(byte).ok_or(Error::OutOfRange {
            what: "bitmap index",
        })?;
        if *slot & bit != 0 {
            return Ok(false);
        }
        *slot |= bit;
        self.present += 1;
        Ok(true)
    }

    /// Whether a chunk is held.
    #[must_use]
    pub fn is_present(&self, index: u64) -> bool {
        if index >= self.len {
            return false;
        }
        let byte = (index / 8) as usize;
        let bit = 1u8 << (index % 8);
        self.bits.get(byte).is_some_and(|slot| slot & bit != 0)
    }

    /// How many chunks are held.
    #[must_use]
    pub const fn count_present(&self) -> u64 {
        self.present
    }

    /// Whether every chunk is held.
    #[must_use]
    pub const fn is_complete(&self) -> bool {
        self.present == self.len
    }

    /// The lowest chunk index not held, which is the documented `nextChunk`.
    #[must_use]
    pub fn first_missing(&self) -> Option<u64> {
        (0..self.len).find(|index| !self.is_present(*index))
    }

    /// Every run of missing chunks, in order.
    #[must_use]
    pub fn missing_ranges(&self) -> Vec<Range<u64>> {
        let mut ranges: Vec<Range<u64>> = Vec::new();
        let mut start: Option<u64> = None;
        for index in 0..self.len {
            match (self.is_present(index), start) {
                (false, None) => start = Some(index),
                (true, Some(from)) => {
                    ranges.push(from..index);
                    start = None;
                }
                _ => {}
            }
        }
        if let Some(from) = start {
            ranges.push(from..self.len);
        }
        ranges
    }
}

/// What happened when a chunk was offered to a file's record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChunkOutcome {
    /// The chunk was new, verified and counted.
    Accepted,
    /// The chunk was already held; the byte count did not change.
    Duplicate,
}

/// One file's progress.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileProgress {
    /// Index of the file in the manifest, which is the wire's `fileIndex`.
    pub file_index: u32,
    /// The file's id in the manifest.
    pub file_id: String,
    /// Its chunk layout.
    pub plan: ChunkPlan,
    /// Which chunks are held.
    pub chunks: ChunkBitmap,
    /// The whole-file digest the finished file must match.
    pub expected: Digest,
    bytes_ok: u64,
}

impl FileProgress {
    /// Starts progress for one file with no chunks held.
    pub fn new(
        file_index: u32,
        file_id: impl Into<String>,
        size: u64,
        chunk_size: u64,
        expected: Digest,
    ) -> Result<Self> {
        let plan = ChunkPlan::new(size, chunk_size)?;
        let chunks = ChunkBitmap::new(plan.chunk_count())?;
        Ok(FileProgress {
            file_index,
            file_id: file_id.into(),
            plan,
            chunks,
            expected,
            bytes_ok: 0,
        })
    }

    /// Bytes of this file that are verified and held.
    #[must_use]
    pub const fn bytes_ok(&self) -> u64 {
        self.bytes_ok
    }

    /// The next chunk to send: the lowest index not held.
    ///
    /// `None` means every chunk is held, including for a zero-byte file.
    #[must_use]
    pub fn next_chunk(&self) -> Option<u64> {
        self.chunks.first_missing()
    }

    /// The runs of chunks still missing.
    #[must_use]
    pub fn missing_ranges(&self) -> Vec<Range<u64>> {
        self.chunks.missing_ranges()
    }

    /// Whether every chunk is held.
    #[must_use]
    pub fn is_complete(&self) -> bool {
        self.chunks.is_complete()
    }

    /// Offers a chunk to this file's record.
    ///
    /// The chunk is checked against the session, the file and the plan, and its
    /// digest is verified, before anything is counted. A chunk already held is
    /// accepted as a duplicate and changes nothing, which is what makes a second
    /// resume harmless.
    pub fn accept_chunk(
        &mut self,
        session_id: SessionId,
        header: &ChunkHeader,
        body: &[u8],
    ) -> Result<ChunkOutcome> {
        if header.session_id != session_id {
            return Err(Error::OutOfRange {
                what: "chunk session id",
            });
        }
        if header.file_index != self.file_index {
            return Err(Error::OutOfRange {
                what: "chunk file index",
            });
        }
        let expected_len = self.plan.chunk_len(header.chunk_index)?;
        if header.chunk_len != expected_len || body.len() != expected_len as usize {
            return Err(Error::ChunkLengthMismatch {
                declared: expected_len,
                actual: body.len(),
            });
        }
        header.chunk_digest.verify(body)?;
        if self.chunks.is_present(header.chunk_index) {
            return Ok(ChunkOutcome::Duplicate);
        }
        self.chunks.mark(header.chunk_index)?;
        self.bytes_ok += u64::from(header.chunk_len);
        Ok(ChunkOutcome::Accepted)
    }

    /// Checks the finished file's digest against the manifest.
    pub fn verify_file(&self, digest: Digest) -> Result<()> {
        if digest == self.expected {
            Ok(())
        } else {
            Err(Error::HashMismatch {
                expected: self.expected.to_hex(),
                actual: digest.to_hex(),
            })
        }
    }
}

/// What a sender needs to know to continue one file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResumeFilePlan {
    /// Index of the file in the manifest.
    pub file_index: u32,
    /// The lowest chunk not held, or `None` when the file is complete.
    pub next_chunk: Option<u64>,
    /// Every run of chunks that still needs sending, holes included.
    pub ranges: Vec<Range<u64>>,
    /// Bytes the receiver already holds for this file.
    pub bytes_ok: u64,
}

/// What a sender needs to know to continue a whole session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResumePlan {
    /// The manifest this plan belongs to.
    pub manifest_hash: Digest,
    /// The chunk size in force, which the sender must honour.
    pub chunk_size: u64,
    /// One entry per file, in manifest order.
    pub files: Vec<ResumeFilePlan>,
}

impl ResumePlan {
    /// Whether there is nothing left to send.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.files.iter().all(|file| file.ranges.is_empty())
    }

    /// Total chunks still to send.
    #[must_use]
    pub fn chunks_remaining(&self) -> u64 {
        self.files
            .iter()
            .map(|file| {
                file.ranges
                    .iter()
                    .map(|range| range.end - range.start)
                    .sum::<u64>()
            })
            .sum()
    }
}

/// The receiver's record of a session in progress, which is what survives a
/// dropped connection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResumeState {
    /// The manifest this state belongs to.
    pub manifest_hash: Digest,
    /// The chunk size in force.
    pub chunk_size: u64,
    files: Vec<FileProgress>,
}

impl ResumeState {
    /// Starts a record for a manifest at a chunk size.
    pub fn new(manifest_hash: Digest, manifest: &Manifest, chunk_size: u64) -> Result<Self> {
        let mut files = Vec::with_capacity(manifest.len());
        for (index, file) in manifest.files().iter().enumerate() {
            let file_index =
                u32::try_from(index).map_err(|_| Error::OutOfRange { what: "file count" })?;
            files.push(FileProgress::new(
                file_index,
                file.id.clone(),
                file.size,
                chunk_size,
                file.sha256,
            )?);
        }
        Ok(ResumeState {
            manifest_hash,
            chunk_size,
            files,
        })
    }

    /// The per-file records, in manifest order.
    #[must_use]
    pub fn files(&self) -> &[FileProgress] {
        &self.files
    }

    /// One file's record.
    pub fn file_mut(&mut self, index: usize) -> Result<&mut FileProgress> {
        self.files
            .get_mut(index)
            .ok_or(Error::OutOfRange { what: "file index" })
    }

    /// The plan a sender continues from.
    #[must_use]
    pub fn plan(&self) -> ResumePlan {
        ResumePlan {
            manifest_hash: self.manifest_hash,
            chunk_size: self.chunk_size,
            files: self
                .files
                .iter()
                .map(|file| ResumeFilePlan {
                    file_index: file.file_index,
                    next_chunk: file.next_chunk(),
                    ranges: file.missing_ranges(),
                    bytes_ok: file.bytes_ok(),
                })
                .collect(),
        }
    }

    /// Whether every file is fully held.
    #[must_use]
    pub fn is_complete(&self) -> bool {
        self.files.iter().all(FileProgress::is_complete)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chunking::DEFAULT_CHUNK_SIZE;

    const SESSION: SessionId = SessionId::from_bytes([0x11; 16]);

    fn file(size: u64) -> FileProgress {
        FileProgress::new(0, "f1", size, DEFAULT_CHUNK_SIZE, Digest::of(b"whole")).expect("valid")
    }

    /// Builds the chunk header a sender would write for chunk `index` of `data`.
    fn header_for(index: u64, body: &[u8]) -> ChunkHeader {
        ChunkHeader::for_payload(SESSION, 0, index, body).expect("valid")
    }

    #[test]
    fn a_new_file_starts_at_chunk_zero_with_nothing_held() {
        let progress = file(1024);
        assert_eq!(progress.next_chunk(), Some(0));
        assert_eq!(progress.bytes_ok(), 0);
        assert_eq!(progress.missing_ranges(), vec![0..1]);
    }

    #[test]
    fn resume_continues_from_the_first_missing_chunk() {
        let mut progress = file(DEFAULT_CHUNK_SIZE * 4);
        for index in 0..3 {
            let body = vec![index as u8; DEFAULT_CHUNK_SIZE as usize];
            let header = header_for(index, &body);
            progress
                .accept_chunk(SESSION, &header, &body)
                .expect("accepted");
        }
        assert_eq!(progress.next_chunk(), Some(3));
        assert_eq!(progress.bytes_ok(), DEFAULT_CHUNK_SIZE * 3);
        assert_eq!(progress.missing_ranges(), vec![3..4]);
    }

    #[test]
    fn resuming_twice_is_safe() {
        let mut progress = file(DEFAULT_CHUNK_SIZE * 4);
        let bodies: Vec<Vec<u8>> = (0..2)
            .map(|index| vec![index as u8; DEFAULT_CHUNK_SIZE as usize])
            .collect();
        for (index, body) in bodies.iter().enumerate() {
            let header = header_for(index as u64, body);
            progress
                .accept_chunk(SESSION, &header, body)
                .expect("accepted");
        }
        let first_plan = progress.clone();
        // A second resume reads the same state and must produce the same plan.
        assert_eq!(first_plan.next_chunk(), Some(2));
        assert_eq!(first_plan.bytes_ok(), DEFAULT_CHUNK_SIZE * 2);

        // Re-offering chunks already held is a duplicate, not a second count.
        for (index, body) in bodies.iter().enumerate() {
            let header = header_for(index as u64, body);
            assert_eq!(
                progress.accept_chunk(SESSION, &header, body).expect("ok"),
                ChunkOutcome::Duplicate
            );
        }
        assert_eq!(progress.bytes_ok(), DEFAULT_CHUNK_SIZE * 2);
        assert_eq!(progress.next_chunk(), Some(2));
        assert_eq!(progress, first_plan);
    }

    #[test]
    fn holes_are_reported_as_ranges() {
        let mut progress = file(DEFAULT_CHUNK_SIZE * 5);
        for index in [0u64, 1, 3] {
            let body = vec![index as u8; DEFAULT_CHUNK_SIZE as usize];
            let header = header_for(index, &body);
            progress.accept_chunk(SESSION, &header, &body).expect("ok");
        }
        assert_eq!(progress.next_chunk(), Some(2));
        assert_eq!(progress.missing_ranges(), vec![2..3, 4..5]);
        assert_eq!(progress.bytes_ok(), DEFAULT_CHUNK_SIZE * 3);
    }

    #[test]
    fn a_flipped_byte_in_a_chunk_is_rejected_and_not_counted() {
        let mut progress = file(DEFAULT_CHUNK_SIZE);
        let mut body = vec![7u8; DEFAULT_CHUNK_SIZE as usize];
        let header = header_for(0, &body);
        body[DEFAULT_CHUNK_SIZE as usize / 2] ^= 0b1;
        let err = progress
            .accept_chunk(SESSION, &header, &body)
            .expect_err("hash mismatch");
        assert_eq!(err.protocol_code(), 3004);
        assert_eq!(progress.bytes_ok(), 0);
        assert_eq!(progress.next_chunk(), Some(0));
    }

    #[test]
    fn a_chunk_of_the_wrong_length_or_file_is_rejected() {
        let mut progress = file(DEFAULT_CHUNK_SIZE);
        let body = vec![1u8; DEFAULT_CHUNK_SIZE as usize];
        let short = &body[..10];
        let header = header_for(0, &body);
        assert!(progress.accept_chunk(SESSION, &header, short).is_err());
        // A chunk for another file index.
        let other = ChunkHeader::for_payload(SESSION, 1, 0, &body).expect("valid");
        assert!(progress.accept_chunk(SESSION, &other, &body).is_err());
        // A chunk from another session.
        let other_session =
            ChunkHeader::for_payload(SessionId::from_bytes([0x22; 16]), 0, 0, &body)
                .expect("valid");
        assert!(progress
            .accept_chunk(SESSION, &other_session, &body)
            .is_err());
        // A chunk index the file does not have.
        let beyond = ChunkHeader::for_payload(SESSION, 0, 5, &body).expect("valid");
        assert!(progress.accept_chunk(SESSION, &beyond, &body).is_err());
        assert_eq!(progress.bytes_ok(), 0);
    }

    #[test]
    fn a_zero_byte_file_is_complete_without_chunks() {
        let progress = file(0);
        assert!(progress.is_complete());
        assert_eq!(progress.next_chunk(), None);
        assert!(progress.missing_ranges().is_empty());
        assert_eq!(progress.bytes_ok(), 0);
        progress.verify_file(Digest::of(b"whole")).expect("matches");
    }

    #[test]
    fn a_session_plan_covers_every_file_and_survives_a_restart() {
        let manifest = Manifest::new(vec![
            crate::manifest::FileEntry::new(
                "f1",
                "a.bin",
                "a.bin",
                DEFAULT_CHUNK_SIZE,
                "application/octet-stream",
                &Digest::of(b"a").to_hex(),
            )
            .expect("entry"),
            crate::manifest::FileEntry::new(
                "f2",
                "b.bin",
                "b.bin",
                DEFAULT_CHUNK_SIZE * 2,
                "application/octet-stream",
                &Digest::of(b"b").to_hex(),
            )
            .expect("entry"),
        ])
        .expect("manifest");
        let hash = manifest.hash();
        let mut state = ResumeState::new(hash, &manifest, DEFAULT_CHUNK_SIZE).expect("state");
        assert_eq!(state.files().len(), 2);
        assert_eq!(state.plan().chunks_remaining(), 3);

        // Receive the first file's only chunk.
        let body = vec![9u8; DEFAULT_CHUNK_SIZE as usize];
        let header = header_for(0, &body);
        state
            .file_mut(0)
            .expect("file")
            .accept_chunk(SESSION, &header, &body)
            .expect("accepted");

        let plan = state.plan();
        assert_eq!(plan.manifest_hash, hash);
        assert_eq!(plan.files[0].next_chunk, None);
        assert_eq!(plan.files[1].next_chunk, Some(0));
        assert_eq!(plan.chunks_remaining(), 2);
        assert!(!plan.is_empty());

        // Recomputing the plan from unchanged state gives the same answer.
        assert_eq!(state.plan(), plan);
    }

    #[test]
    fn a_bitmap_reports_its_own_limits() {
        assert!(ChunkBitmap::new(MAX_TRACKED_CHUNKS + 1).is_err());
        let mut bitmap = ChunkBitmap::new(3).expect("ok");
        assert!(bitmap.mark(3).is_err());
        assert!(bitmap.mark(0).expect("new"));
        assert!(!bitmap.mark(0).expect("already set"));
        assert_eq!(bitmap.count_present(), 1);
        assert!(!bitmap.is_complete());
        assert_eq!(bitmap.missing_ranges(), vec![1..3]);
    }
}
