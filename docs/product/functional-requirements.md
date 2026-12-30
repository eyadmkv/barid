# Functional requirements

Statuses: ✅ Must (v1.0) · 🔶 Should (v1.x) · 🧩 Candidate (needs prioritization — [feature-prioritization.md](feature-prioritization.md)) · All items are planned, not implemented. Trace: acceptance criteria in [acceptance-criteria.md](acceptance-criteria.md); protocol semantics in [../protocol/file-transfer-specification.md](../protocol/file-transfer-specification.md).

## File sharing

| ID | Requirement | Priority |
| --- | --- | --- |
| FR-1 | Send a single file to a paired or discovering device | ✅ |
| FR-2 | Send multiple files in one session, with per-file progress | ✅ |
| FR-3 | Send a folder preserving directory structure (receiver reassembles) | ✅ |
| FR-4 | Support photos, video, audio, documents, archives, and arbitrary binary types | ✅ |
| FR-5 | Share an installed Android app's APK | 🔶 |
| FR-6 | Large files (> 4 GB) without size limits other than receiver storage | ✅ |
| FR-7 | Multiple simultaneous transfer sessions, device-wide queue | ✅ |
| FR-8 | Progress (bytes, %) and live speed indicators per file and per session | ✅ |
| FR-9 | Pause, resume, retry, cancel — sender and receiver side | ✅ |
| FR-10 | Interrupted-transfer recovery: resume across app restart, network blip, sleep | ✅ |
| FR-11 | Transfer history with per-file outcome, timestamp, peer, and re-send action | ✅ |
| FR-12 | Integrity verification: per-chunk + whole-file SHA-256 before completion | ✅ |
| FR-13 | Selective accept: receiver picks a subset of offered files | 🔶 |

## Discovery & pairing

| ID | Requirement | Priority |
| --- | --- | --- |
| FR-14 | Automatic discovery of nearby devices on the same network | ✅ |
| FR-15 | QR-code pairing carrying identity fingerprint + one-time token | ✅ |
| FR-16 | Manual connect by IP[:port]; protocol permits a short connection code | ✅ |
| FR-17 | Device names + type icons; user-editable local name | ✅ |
| FR-18 | Incoming-transfer approval (mandatory for unpaired; configurable for paired) | ✅ |
| FR-19 | Device trust management: trust, verify, rename, forget/revoke | ✅ |
| FR-20 | Handle disappearing devices: stale after TTL, transfers recover or fail cleanly | ✅ |

## Additional sharing

| ID | Requirement | Priority |
| --- | --- | --- |
| FR-21 | Share plain text and links (no file) | ✅ |
| FR-22 | Clipboard send/receive shortcuts (platform-permitting) | 🧩 |
| FR-23 | Send to multiple devices simultaneously | 🔶 |
| FR-24 | "Open on receiver" handoff metadata (open with system default) | 🧩 |

Rules of interpretation: FR-13 selectivity applies only before BEGIN ([../protocol/file-transfer-specification.md](../protocol/file-transfer-specification.md)); FR-10 is bounded by receiver-side state retention ([../architecture/data-and-storage.md](../architecture/data-and-storage.md)).
