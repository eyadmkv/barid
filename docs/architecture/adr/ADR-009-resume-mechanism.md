# ADR-009: Resume mechanism — receiver-authoritative, chunk-granular

Status: Accepted · Date: January 2026

## Context

Interruptions are routine: Wi-Fi drops, phone sleep kills the process (Android FGS limits — ADR-010), laptops suspend. Design options for "where were we?" after reconnect.

## Options

| Option | Assessment |
| --- | --- |
| Sender remembers progress | Wrong after receiver restarts/loses temp files; trust issue |
| Receiver-authoritative offsets | Receiver owns the truth about bytes it holds; sender asks |
| Receiver writes sparse file, no state | Re-verify cost; fragile for >4 GB |
| HTTP Range semantics | Only fits HTTP; rejected with ADR-007 |

## Decision

Receiver-authoritative resumption.

- Receiver persists per-session state: manifest hash → per-file received-byte count, highest contiguous chunk index, received-chunk bitmap, partial-file path, chunk size, peer fingerprint (data-and-storage.md).
- Partial data is written to the final destination path as a .cpart file (same filesystem → atomic rename on completion).
- On reconnect, sender sends RESUME_QUERY(manifestHash); receiver replies RESUME_INFO(...offsets...); sender streams from the first missing chunk. Resume across sender restart works via history (sender re-reads original files, matching by manifest hash + per-file hash).
- Expiry: receiver state kept 72 h (configurable) then partials discarded (NFR-13).

## Consequences

- ✅ Both sides can crash; either side re-initiates; no re-approval needed for the same manifest (manifest hash binds identity) — with re-approval forced if contents changed (hash mismatch).
- ✅ Sleep/suspend recovery is just reconnect + query (tested in network-condition-testing.md).
- ⚠️ Sender file edits mid-transfer invalidate the file (hash mismatch at verify) → explicit FAILED_HASH with re-offer guidance; no silent partial acceptance.
