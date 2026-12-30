# Transfer engine

Status: Accepted · Related: ADR-007..009 · [../protocol/file-transfer-specification.md](../protocol/file-transfer-specification.md)

## Responsibilities

Session lifecycle, offer/approval orchestration, chunk pipelines, hashing, resume state, queueing, event emission, history writes. Entirely inside the Rust core.

## State machine (per file; session aggregates)

```mermaid
stateDiagram-v2
[*] --> Offered
Offered --> Accepted: OFFER_ACK selected
Offered --> Rejected: OFFER_ACK empty / REJECT
Accepted --> Transferring: BEGIN + first DATA
Transferring --> Paused: PAUSE frame or local pause
Paused --> Transferring: RESUME (receiver offsets)
Transferring --> Verifying: last chunk ACKed
Verifying --> Verified: whole-file SHA-256 match
Verifying --> FailedHash: mismatch
Paused --> Failed: resume window expired / file changed
Verified --> [*]
FailedHash --> [*]
Rejected --> [*]
Failed --> [*]
```

Session-level states wrap these: drafting → offering → active → paused → completing → done/failed/cancelled (full connection lifecycle in [../protocol/connection-lifecycle.md](../protocol/connection-lifecycle.md)).

## Queue model

| Rule | Behavior |
| --- | --- |
| Max active sessions per device | 3 (configurable); others queued |
| Per-session files | Sequential per file; up to 4 chunk-pipelines in flight within the file |
| Priority | User reorderable; incoming offers never preempt an active session |
| Same peer contention | Serialize sessions per peer (one connection per direction) |

## Resume machinery

Sender-side: history entry keeps manifest hash → source paths; re-offer reconstructs manifest and queries receiver offsets (ADR-009). Receiver-side: .cpart + state row per file (bitmap of received chunks); completion = final chunk + whole-file hash pass → atomic rename → history write.

## Cancellation & cleanup

- CANCEL frame → engine stops pipelines → receiver deletes .cpart unless "keep partial" enabled → both write history outcome.
- App kill: receiver state persists; sender history marks interrupted → resume entry point.

## Event contract to UI

SessionEvent(s) and TransferEvent(fileId, bytesDone, bytesTotal, speedEma) emitted on progress ticks (≤ 4 Hz) — UI renders; engine never blocks on UI.
