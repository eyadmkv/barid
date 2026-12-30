//! Cutting a byte stream into fixed-size chunks and putting it back together.
//!
//! Chunk size is negotiated in `OFFER_ACK`; `chunking-and-resumption.md` gives
//! the bounds 64 KiB to 4 MiB with 512 KiB as the default, and DECISIONS.md
//! settles on 512 KiB for version one. This module takes the chunk size as a
//! parameter so both readings work: [`DEFAULT_CHUNK_SIZE`] is 512 KiB and
//! [`ChunkPlan::new`] enforces the protocol bounds.
//!
//! A chunk's offset is always `index * chunk_size`, so a receiver can write a
//! chunk straight to its place in the file and a resume only has to say which
//! chunks it already holds.

use core::ops::Range;

use crate::error::{Error, Result};

/// Chunk size used when nothing has been negotiated: 512 KiB.
pub const DEFAULT_CHUNK_SIZE: u64 = 512 * 1024;
/// Smallest chunk size the protocol permits: 64 KiB.
pub const MIN_CHUNK_SIZE: u64 = 64 * 1024;
/// Largest chunk size the protocol permits: 4 MiB.
pub const MAX_CHUNK_SIZE: u64 = 4 * 1024 * 1024;

/// The chunk layout of one file: its size and the chunk size in force.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChunkPlan {
    size: u64,
    chunk_size: u64,
}

impl ChunkPlan {
    /// Builds a plan, rejecting a chunk size outside the protocol's bounds.
    pub fn new(size: u64, chunk_size: u64) -> Result<Self> {
        if !(MIN_CHUNK_SIZE..=MAX_CHUNK_SIZE).contains(&chunk_size) {
            return Err(Error::ChunkSizeOutOfRange { size: chunk_size });
        }
        Ok(ChunkPlan { size, chunk_size })
    }

    /// Builds a plan with the default 512 KiB chunk size.
    pub fn with_default_chunk_size(size: u64) -> Result<Self> {
        ChunkPlan::new(size, DEFAULT_CHUNK_SIZE)
    }

    /// The file's size in bytes.
    #[must_use]
    pub const fn size(&self) -> u64 {
        self.size
    }

    /// The chunk size in force.
    #[must_use]
    pub const fn chunk_size(&self) -> u64 {
        self.chunk_size
    }

    /// How many chunks the file is cut into: `ceil(size / chunk_size)`.
    ///
    /// A zero-byte file has zero chunks; it is complete as soon as it is
    /// accepted, and its digest is the digest of no bytes.
    #[must_use]
    pub const fn chunk_count(&self) -> u64 {
        if self.size == 0 {
            return 0;
        }
        (self.size - 1) / self.chunk_size + 1
    }

    /// Whether the file needs no chunks at all.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.size == 0
    }

    /// The length of one chunk, which is the chunk size except for the last one.
    pub fn chunk_len(&self, index: u64) -> Result<u32> {
        let count = self.chunk_count();
        if index >= count {
            return Err(Error::ChunkIndexOutOfRange { index, count });
        }
        let offset = index * self.chunk_size;
        let remaining = self.size - offset;
        let len = remaining.min(self.chunk_size);
        u32::try_from(len).map_err(|_| Error::OutOfRange {
            what: "chunk length",
        })
    }

    /// The byte offset at which a chunk starts.
    pub fn chunk_offset(&self, index: u64) -> Result<u64> {
        let count = self.chunk_count();
        if index >= count {
            return Err(Error::ChunkIndexOutOfRange { index, count });
        }
        Ok(index * self.chunk_size)
    }

    /// The half-open byte range a chunk covers.
    pub fn chunk_range(&self, index: u64) -> Result<Range<u64>> {
        let start = self.chunk_offset(index)?;
        let len = self.chunk_len(index)?;
        Ok(start..start + u64::from(len))
    }

    /// The index of the chunk that contains a byte offset.
    pub fn chunk_at_offset(&self, offset: u64) -> Result<u64> {
        if offset >= self.size {
            return Err(Error::OutOfRange {
                what: "byte offset",
            });
        }
        Ok(offset / self.chunk_size)
    }
}

/// Splits a byte slice into chunks of a given size.
///
/// This is the sender's side of chunking. It borrows, so splitting a 4 GiB file
/// does not copy it.
#[derive(Debug, Clone)]
pub struct ChunkSplitter<'a> {
    data: &'a [u8],
    plan: ChunkPlan,
}

impl<'a> ChunkSplitter<'a> {
    /// Splits `data` into chunks of `chunk_size` bytes.
    pub fn new(data: &'a [u8], chunk_size: u64) -> Result<Self> {
        let plan = ChunkPlan::new(data.len() as u64, chunk_size)?;
        Ok(ChunkSplitter { data, plan })
    }

    /// The plan this splitter follows.
    #[must_use]
    pub const fn plan(&self) -> &ChunkPlan {
        &self.plan
    }

    /// The chunks, in order. Each item is the chunk's index and its bytes.
    pub fn chunks(&self) -> impl Iterator<Item = (u64, &'a [u8])> + '_ {
        let chunk_size = usize::try_from(self.plan.chunk_size()).unwrap_or(usize::MAX);
        self.data
            .chunks(chunk_size.max(1))
            .enumerate()
            .map(|(index, slice)| (index as u64, slice))
    }
}

/// Joins chunks back into one buffer, checking each one is the length the plan says.
///
/// This is the receiver's side: the chunks must arrive in index order, and the
/// result is exactly `plan.size()` bytes.
pub fn assemble(plan: &ChunkPlan, chunks: &[&[u8]]) -> Result<Vec<u8>> {
    let count = plan.chunk_count();
    if chunks.len() as u64 != count {
        return Err(Error::ChunkIndexOutOfRange {
            index: chunks.len() as u64,
            count,
        });
    }
    let capacity =
        usize::try_from(plan.size()).map_err(|_| Error::OutOfRange { what: "file size" })?;
    let mut out = Vec::with_capacity(capacity);
    for (index, chunk) in chunks.iter().enumerate() {
        let expected = plan.chunk_len(index as u64)?;
        if chunk.len() != expected as usize {
            return Err(Error::ChunkLengthMismatch {
                declared: expected,
                actual: chunk.len(),
            });
        }
        out.extend_from_slice(chunk);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pseudo_random(len: usize, seed: u64) -> Vec<u8> {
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

    #[test]
    fn the_default_chunk_size_is_512_kib() {
        assert_eq!(DEFAULT_CHUNK_SIZE, 524_288);
        assert_eq!(DEFAULT_CHUNK_SIZE, 512 * 1024);
    }

    #[test]
    fn chunk_math_matches_the_document() {
        let plan = ChunkPlan::with_default_chunk_size(1024 * 1024).expect("valid");
        assert_eq!(plan.chunk_count(), 2);
        assert_eq!(plan.chunk_len(0).expect("ok"), 524_288);
        assert_eq!(plan.chunk_len(1).expect("ok"), 524_288);
        assert_eq!(plan.chunk_offset(1).expect("ok"), 524_288);

        // A file one byte over two chunks is three chunks, the last one byte.
        let plan = ChunkPlan::with_default_chunk_size(1024 * 1024 + 1).expect("valid");
        assert_eq!(plan.chunk_count(), 3);
        assert_eq!(plan.chunk_len(2).expect("ok"), 1);

        // A file one byte under is two, the last one byte short.
        let plan = ChunkPlan::with_default_chunk_size(1024 * 1024 - 1).expect("valid");
        assert_eq!(plan.chunk_count(), 2);
        assert_eq!(plan.chunk_len(1).expect("ok"), 524_287);
    }

    #[test]
    fn a_round_trip_is_byte_for_byte() {
        for size in [
            0usize,
            1,
            1000,
            524_288,
            524_289,
            1024 * 1024,
            1024 * 1024 + 7,
        ] {
            let data = pseudo_random(size, 0x9e37_79b9_7f4a_7c15);
            let splitter = ChunkSplitter::new(&data, DEFAULT_CHUNK_SIZE).expect("valid");
            let chunks: Vec<&[u8]> = splitter.chunks().map(|(_, chunk)| chunk).collect();
            assert_eq!(chunks.len() as u64, splitter.plan().chunk_count());
            let rebuilt = assemble(splitter.plan(), &chunks).expect("assembles");
            assert_eq!(rebuilt, data, "round trip failed at size {size}");
        }
    }

    #[test]
    fn a_three_chunk_round_trip_is_byte_for_byte() {
        let data = pseudo_random(524_288 * 2 + 300_000, 12345);
        let splitter = ChunkSplitter::new(&data, DEFAULT_CHUNK_SIZE).expect("valid");
        assert_eq!(splitter.plan().chunk_count(), 3);
        let chunks: Vec<&[u8]> = splitter.chunks().map(|(_, chunk)| chunk).collect();
        assert_eq!(chunks[0].len(), 524_288);
        assert_eq!(chunks[1].len(), 524_288);
        assert_eq!(chunks[2].len(), 300_000);
        assert_eq!(assemble(splitter.plan(), &chunks).expect("ok"), data);
    }

    #[test]
    fn an_empty_file_has_no_chunks_and_assembles_to_nothing() {
        let plan = ChunkPlan::with_default_chunk_size(0).expect("valid");
        assert_eq!(plan.chunk_count(), 0);
        assert!(plan.is_empty());
        assert!(assemble(&plan, &[]).expect("ok").is_empty());
    }

    #[test]
    fn a_chunk_size_outside_the_bounds_is_rejected() {
        assert!(ChunkPlan::new(10, MIN_CHUNK_SIZE - 1).is_err());
        assert!(ChunkPlan::new(10, MAX_CHUNK_SIZE + 1).is_err());
        assert!(ChunkPlan::new(10, 0).is_err());
        assert!(ChunkPlan::new(10, MIN_CHUNK_SIZE).is_ok());
        assert!(ChunkPlan::new(10, MAX_CHUNK_SIZE).is_ok());
    }

    #[test]
    fn indexes_outside_the_file_are_errors() {
        let plan = ChunkPlan::with_default_chunk_size(1000).expect("valid");
        assert!(plan.chunk_len(1).is_err());
        assert!(plan.chunk_offset(1).is_err());
        assert!(plan.chunk_range(1).is_err());
        assert_eq!(plan.chunk_range(0).expect("ok"), 0..1000);
        assert!(plan.chunk_at_offset(1000).is_err());
        assert_eq!(plan.chunk_at_offset(999).expect("ok"), 0);
    }

    #[test]
    fn a_short_chunk_is_caught_when_assembling() {
        let plan = ChunkPlan::with_default_chunk_size(1000).expect("valid");
        let short: &[u8] = &[0u8; 999];
        let err = assemble(&plan, &[short]).expect_err("short chunk");
        assert!(matches!(err, Error::ChunkLengthMismatch { .. }));
        // The wrong number of chunks is caught too.
        assert!(assemble(&plan, &[]).is_err());
    }

    #[test]
    fn the_plan_finds_the_chunk_holding_an_offset() {
        let plan = ChunkPlan::with_default_chunk_size(3 * 524_288).expect("valid");
        assert_eq!(plan.chunk_at_offset(0).expect("ok"), 0);
        assert_eq!(plan.chunk_at_offset(524_287).expect("ok"), 0);
        assert_eq!(plan.chunk_at_offset(524_288).expect("ok"), 1);
        assert_eq!(plan.chunk_at_offset(524_288 * 2).expect("ok"), 2);
    }
}
