# Protocol compatibility (conformance) testing

Related: [../protocol/protocol-specification.md](../protocol/protocol-specification.md) · ADR-011

## Golden vectors

Version-pinned sets (vectors/ctp-1.0/): byte-exact frame captures + expected outcomes for:handshake happy/negotiation-fail; offer/ack variants; chunk stream incl. retransmit; resumequery/info/continue; cancel mid-stream; every error code;sanitizer attack corpus (traversal filenames, unicode, oversize); version-mismatch payloads.

## Harness (planned)

- caring-conformance: drives a CTP implementation over real sockets; asserts byte streams andstate outcomes; runs against: our Rust core, our Android shell, our Windows shell, and anythird-party implementation.
- Interop rule: any two independent implementations passing vectors MUST interoperate —this is the spec's proof of independence (PRD success metric).

## Cadence

Vectors run in CI per commit (loopback lab); full matrix per milestone; third-party submissionsaccepted via PR with reproducible runner config.
