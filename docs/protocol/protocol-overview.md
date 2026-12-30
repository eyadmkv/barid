# Protocol overview

Status: normative companion to [protocol-specification.md](protocol-specification.md)

## Identity

- Name: CTP (Caring Transfer Protocol) · Version 1.x · Name rationale: repo codename; product naming is a separate open decision ([../project/open-decisions.md](../project/open-decisions.md)).
- mDNS service: _caring._tcp.local. · TCP 52525 (control+data) · UDP 52526 (probe fallback).
- Ports are configurable; defaults must be IANA-verified before release (open decision O-3).

## Stack

| Layer | Choice | Notes |
| --- | --- | --- |
| Transport | TCP | Reachability-first (ADR-003) |
| Security | TLS 1.3, mutual fingerprint auth | rustls-class stack; Ed25519 identity certs (ADR-006) |
| Framing | 8-byte header: type:1 · reserved:3 · length:4 (big-endian) | Two frame classes: JSON-control, BINARY-data ([message-formats.md](message-formats.md)) |
| Semantics | JSON control objects with type field | Unknown keys ignored |
| Data | Ordered chunk streams | 512 KiB default, SHA-256 per chunk + per file (ADR-008) |

## Roles

- Listener (every available device): accepts TLS on 52525, verifies peer fingerprint policy, handles HELLO/OFFER/RESUME.
- Sender: dials, handshakes, offers, streams chunks, drives session.
- Devices are symmetric: any device may play either role concurrently in separate sessions.

## Session skeleton

```mermaid
sequenceDiagram
participant S as Sender
participant R as Receiver (listener)
S->>R: TCP connect :52525
S->>R: TLS 1.3 handshake (certs exchanged)
Note over S,R: fingerprint policy check (pinned/TOFU)
S->>R: HELLO{version,deviceId,name,caps}
R->>S: HELLO_ACK{version,deviceId,name,caps}
S->>R: OFFER{manifest}
R->>S: OFFER_ACK{selected files}  (user approval)
S->>R: BEGIN → DATA* → (PROGRESS_ACK)* → per file COMPLETE
R->>S: SESSION_RESULT{per-file verified/failed}
```

Discovery and pairing precede this and are specified indiscovery-specification.md andpairing-and-authentication.md.
