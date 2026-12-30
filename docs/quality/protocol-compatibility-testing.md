# Protocol compatibility (conformance) testing

Related: [../protocol/protocol-specification.md](../protocol/protocol-specification.md) · ADR-011

## Golden vectors

Version-pinned sets (vectors/ctp-1.0/): byte-exact frame captures + expected outcomes for: handshake happy/negotiation-fail; offer/ack variants; chunk stream incl. retransmit; resume query/info/continue; cancel mid-stream; every error code; sanitizer attack corpus (traversal filenames, unicode, oversize); version-mismatch payloads.

## Harness (planned)

- caring-conformance: drives a CTP implementation over real sockets; asserts byte streams and state outcomes; runs against: our Rust core, our Android shell, our Windows shell, and any third-party implementation.
- Interop rule: any two independent implementations passing vectors MUST interoperate — this is the spec's proof of independence (PRD success metric).

## Cadence

Vectors run in CI per commit (loopback lab); full matrix per milestone; third-party submissions accepted via PR with reproducible runner config.
