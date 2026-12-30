# Feature prioritization

Method: MoSCoW, weighted by user value, risk, and protocol dependency order. "Release" columns map to [../project/milestones.md](../project/milestones.md). Anything not listed here that appears in functional-requirements.md is marked there.

## Must (MVP — releases v0.x → v1.0)

| # | Capability | Why first | Notes |
| --- | --- | --- | --- |
| 1 | TLS session + BTP handshake (FR-1 path) | Everything depends on it | M1 spike |
| 2 | Single + multi-file send/receive (FR-1,2) | Core loop | M2 |
| 3 | Approval flow for incoming (FR-18) | Security posture from day one | M2 |
| 4 | mDNS discovery (FR-14) | Convenience baseline | M2; fallbacks in same milestone |
| 5 | QR pairing (FR-15) + trust store (FR-19) | Differentiator | M2–M3 |
| 6 | Progress/speed; pause/cancel (FR-8,9) | Perceived reliability | M2–M3 |
| 7 | Folder transfer (FR-3) | High-demand parity with precedents | M3 |
| 8 | Resume + interrupted recovery (FR-10,12) | Differentiator | M3–M5 |
| 9 | History (FR-11) | Trust + re-send utility | M4 |
| 10 | Text/link sharing (FR-21) | Cheap, high-use | M5 |

## Should (v1.x)

APK sharing (FR-5 — Android policy caveat), selective accept (FR-13), multi-device send (FR-23), manual connect polish (FR-16 code form), queue management UI depth.

## Could (needs validation)

Clipboard shortcuts (FR-22 — permission/UX risk), "open on receiver" (FR-24 — receiver-side launcher integration), hotspot orchestration (OS-dependent; see ../platforms/android.md), QUIC.

## Won't (this product)

See [scope-and-non-goals.md](scope-and-non-goals.md) non-goals table.

Sequencing rationale: security primitives (approval, TLS, fingerprints) precede convenience; recovery precedes breadth; platform breadth precedes exotic transports. No convenience feature may weaken the approval-first model.
