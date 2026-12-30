# ADR-007: Transfer protocol — custom binary-framed CTP instead of HTTP/REST

Status: Accepted · Date: January 2026

## Context

LocalSend proved HTTP/REST+multipart works well and is curl-debuggable. We must choose between reusing an HTTP shape and defining our own wire format. Constraint: an independent developer must be able to implement a compatible client from our spec alone — either style can satisfy that if specified rigorously; the difference is operational.

## Options

| Option | Pros | Cons |
| --- | --- | --- |
| HTTP/1.1 + TLS + multipart (LocalSend-style) | Familiar tooling; easy debugging | Server-stack footprint per platform; resumable chunk offsets and per-file selective resume awkward over multipart; bidirectional sessions need request choreography; larger attack surface (URL routing) |
| Binary framing: JSON control frames + binary data frames over one TLS stream | Precise pause/resume at byte offsets; single connection per session; trivial to parse (8-byte header); no HTTP stack; minimal attack surface | We own the spec + must publish conformance vectors; not curl-friendly |
| HTTP/2 | Real multiplexing | Heavy dependency for a LAN app; still HTTP semantics overhead |

## Decision

CTP v1: every frame = 1B type · 3B reserved · 4B length · payload; type JSON-control or BINARY-data. Control payloads are UTF-8 JSON with a type discriminator (message-formats.md). The protocol is specified normatively with byte-level examples and golden test vectors (example-sequences.md, protocol-compatibility-testing.md).

## Consequences

- ✅ Chunk-granular resume and progress are first-class (receiver-authoritative offsets).
- ✅ Smallest plausible attack surface: one state machine, one parser, fuzzer-friendly.
- ✅ No HTTP dependency in the core (smaller binary, less policy variance).
- ⚠️ Debuggability mitigation: caring-cli debug tool planned in M1 that can speak CTP from a terminal (documented in task-breakdown.md).
- ⚠️ Discovery uses the fixed port UDP 47823; the transfer listener port varies per session, which is why the firewall rule is scoped to the program rather than to a port (DECISIONS.md, 30 Dec 2026).
