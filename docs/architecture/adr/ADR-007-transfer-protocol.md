# ADR-007: Transfer protocol — custom binary-framed CTP instead of HTTP/REST

Status: Accepted · Date: January 2026

## Context

LocalSend proved HTTP/REST+multipart works well and is curl-debuggable. We must choose betweenreusing an HTTP shape and defining our own wire format. Constraint: an independent developermust be able to implement a compatible client from our spec alone — either style can satisfythat if specified rigorously; the difference is operational.

## Options

| Option | Pros | Cons |
| --- | --- | --- |
| HTTP/1.1 + TLS + multipart (LocalSend-style) | Familiar tooling; easy debugging | Server-stack footprint per platform; resumable chunk offsets and per-file selective resume awkward over multipart; bidirectional sessions need request choreography; larger attack surface (URL routing) |
| Binary framing: JSON control frames + binary data frames over one TLS stream | Precise pause/resume at byte offsets; single connection per session; trivial to parse (8-byte header); no HTTP stack; minimal attack surface | We own the spec + must publish conformance vectors; not curl-friendly |
| HTTP/2 | Real multiplexing | Heavy dependency for a LAN app; still HTTP semantics overhead |

## Decision

CTP v1: every frame = 1B type · 3B reserved · 4B length · payload; type JSON-control orBINARY-data. Control payloads are UTF-8 JSON with a type discriminator(message-formats.md). The protocol is specifiednormatively with byte-level examples and golden test vectors(example-sequences.md,protocol-compatibility-testing.md).

## Consequences

- ✅ Chunk-granular resume and progress are first-class (receiver-authoritative offsets).
- ✅ Smallest plausible attack surface: one state machine, one parser, fuzzer-friendly.
- ✅ No HTTP dependency in the core (smaller binary, less policy variance).
- ⚠️ Debuggability mitigation: caring-cli debug tool planned in M1 that can speak CTP from a terminal (documented in task-breakdown.md).
- ⚠️ Port 52525/TCP + 52526/UDP are working defaults; IANA unassignment must be verified before release (open decision O-3).
