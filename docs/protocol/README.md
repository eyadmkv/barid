# Protocol documentation (CTP — Caring Transfer Protocol)

CTP is the platform-independent protocol spoken between Barid devices over TLS 1.3/TCP. It is specified to be implementable without any of our code.

## Reading order

[protocol-overview.md](protocol-overview.md) — layers, ports, roles
[protocol-specification.md](protocol-specification.md) — normative spec
[message-formats.md](message-formats.md) — framing + JSON schemas
[discovery-specification.md](discovery-specification.md) — mDNS/DNS-SD, UDP probe, QR payloads
[pairing-and-authentication.md](pairing-and-authentication.md) — trust handshake
[connection-lifecycle.md](connection-lifecycle.md) — connection/session state machines
[file-transfer-specification.md](file-transfer-specification.md) — offer→verify semantics
[chunking-and-resumption.md](chunking-and-resumption.md) — offsets, bitmaps, resume algorithm
[error-codes.md](error-codes.md) · [versioning-and-compatibility.md](versioning-and-compatibility.md) · [security-requirements.md](security-requirements.md)
[example-sequences.md](example-sequences.md) — worked byte-level sessions

## Conformance

A client is CTP/1.0-conformant iff it passes every vector in ../quality/protocol-compatibility-testing.md and obeys the MUSTs herein. Unknown JSON keys MUST be ignored; unknown frame types MUST be skipped (payload length-prefixed) — this is what makes additive evolution possible ([versioning-and-compatibility.md](versioning-and-compatibility.md)).
