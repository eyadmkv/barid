# Error handling & recovery

Status: Accepted · Related: [../protocol/error-codes.md](../protocol/error-codes.md) · [transfer-engine.md](transfer-engine.md)

## Taxonomy

| Class | Examples | Immediate engine behavior | User-facing recovery |
| --- | --- | --- | --- |
| Connectivity | timeout, reset, unreachable | Auto-resume attempts ×3 (backoff 2/8/30 s) while receiver state exists | "Reconnecting…" → "Resume now" / "Cancel" |
| Identity/TLS | fingerprint mismatch, TLS failure | Abort, no retry | "Device identity changed — verify or re-pair" ([security-architecture.md](security-architecture.md) T3) |
| Compatibility | version gap | Abort 5001 with ranges | "Update Caring on the other device" |
| Receiver-side | storage full, permission denied, path invalid | Sender keeps session paused | Instruction + "choose another folder" (receiver) → resume |
| Integrity | chunk hash fail, file hash fail | Chunk: re-request that chunk (≤2) → fail file; file: mark FAILED_HASH | Re-send option; partial kept only if user opts |
| Policy | rejected, cancelled | Clean stop; partial cleanup per setting | History records outcome |
| Discovery | no devices, stale peer | Keep scanning; mark stale | QR/manual-IP affordance shown proactively |

## Principles

- Never lose bytes silently: any abort preserves receiver state for resume (ADR-009).
- Fail closed on security, open on convenience: identity errors never auto-retry; connectivity errors always try.
- One action per error: every error maps to exactly one primary user action (AC-U1).
- Distinguish "can't see" from "can't reach": discovery failure and connection failure are different UI states with different fixes.

## Recovery matrix (high-value rows)

| Interruption | Outcome |
| --- | --- |
| Wi-Fi blip < 5 s | Seamless (TCP retransmit); no state change |
| Wi-Fi drop 5 s–5 min | Auto-reconnect + RESUME_QUERY → continue |
| Receiver app killed | Receiver state persisted → sender resumes after receiver returns |
| Sender app killed (Android FGS stop) | Receiver waits (window 5 min) → pauses; either side can resume from history |
| Device sleep (laptop suspend) | Same as app kill |
| IP change (network switch) | New discovery record + same fingerprint → session resume binds on fingerprint, not IP |
| Receiver storage fills mid-file | ERR 3003 → pause → user frees space → resume exact offset |
