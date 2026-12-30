# Chunking & resumption

Status: normative · Related: ADR-008, ADR-009

## Chunk math

- chunkSize negotiated in OFFER_ACK (bounds 64 KiB–4 MiB, default 512 KiB). Sender MUST honor receiver's value.
- chunkCount = ceil(size / chunkSize); last chunk length = size − (count−1)×chunkSize.
- fileOffset(chunkIndex) = chunkIndex × chunkSize. chunkSha256 covers exactly the payload bytes.

## Receiver state per file (persisted before first byte)

| Field | Purpose |
| --- | --- |
| manifestHash, file id, expected sha256 | identity + verify |
| chunkSize, size, chunkCount | addressing |
| contiguousChunks (uint) | resume point = first missing chunk |
| bitmap (roaring/RLE) | holes from retransmit-canceled sessions |
| bytesOk | accounting + PROGRESS_ACK |
| partPath | .cpart location |

Invariant: bytes may be sparse only if bitmap tracks them; nextChunk = first index not in bitmap.

## Resume algorithm (normative)

- Sender reconnects (same or new TCP) → HELLO (pinned peer) → RESUME_QUERY{manifestHash}.
- Receiver: state exists → RESUME_INFO{files:[{id, bytesOk, nextChunk, chunkSize}]}.
- Sender validates chunkSize matches its manifest-derived size (receiver's value is authoritative; sender re-chunks if it changed → new manifest hash → fresh session instead).
- Sender streams from each file's nextChunk (and bitmap holes after nextChunk).
- Verify §file-transfer completion rules unchanged.
- No state on receiver → RESUME_MISSING{} → sender offers fresh (re-approval required — different manifest identity).

## Edge cases

| Case | Rule |
| --- | --- |
| Same manifest offered while old session active | Second session rejected with ERR 3009 |
| Receiver restarts mid-chunk | Chunk atomicity: write full chunk to temp buffer, then flush — partial chunk never enters bitmap |
| Sender file mutated mid-transfer | chunk/file hash mismatch → FAILED_HASH; no resume across mutation (ADR-009 consequence) |
| chunkSize differs between original and resume | New manifest hash → fresh session (explicit, not silent) |
| >2⁶³ bytes file | Out of scope v1 (int64 offsets); ERR 1005 |
