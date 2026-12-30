# CTP v1 — Protocol specification (normative)

Status: normative · Version: CTP/1.0 draft · Conformance: [../quality/protocol-compatibility-testing.md](../quality/protocol-compatibility-testing.md)

The key words MUST, MUST NOT, SHOULD, MAY are per RFC 2119.

## 1. Transport

- 1.1. CTP runs over TLS 1.3 (RFC 8446) over TCP. Plaintext MUST NOT be supported.
- 1.2. Each peer presents a self-signed X.509 certificate containing an Ed25519 public key. Fingerprint := lowercase hex of SHA-256 over the certificate DER.
- 1.3. The listener port is not fixed: it varies per run and is advertised through discovery (whose own port is fixed at UDP 47823) and through the QR or manual connection code. One TLS session per connection; connections are not reused across sessions.
- 1.4. The TLS handshake MUST complete before any CTP frame. Implementations MUST abort if the negotiated TLS version < 1.3.

## 2. Identity & authentication

- 2.1. Both sides exchange HELLO (below) after TLS. deviceId = first 16 hex chars of fingerprint.
- 2.2. The listener MUST resolve the peer fingerprint against its trust store: (a) pinned & matching → proceed; (b) pinned & mismatching → ERR 2001 + close; (c) unknown → mark session unverified; no OFFER may be answered until the local user explicitly approves the connection (TOFU UI gate). Senders treat an unverified listener symmetrically before offering.
- 2.3. Device display names are advisory only. Identity = fingerprint. Names MUST NOT be trusted for authorization (security-architecture.md T3).

## 3. Framing

- 3.1. Frame := type(1) reserved(3, zero) length(4, uint32 BE) payload(length).
- 3.2. type 0x01 JSON control: payload = UTF-8 JSON object, first key type.
- 3.3. type 0x02 binary data: payload = ChunkHeader(68 B) + chunk bytes. ChunkHeader: sessionId(16) fileIndex(4) chunkIndex(8) chunkLen(4) reserved(4) chunkSha256(32).
- 3.4. Max JSON frame 1 MiB; max data payload = chunkLen ≤ 4 MiB. Oversize → ERR 1002.
- 3.5. Unknown control type values: MUST be ignored (frame skipped). Unknown data frames: skip payload, no error (forward-compat: [versioning-and-compatibility.md](versioning-and-compatibility.md)).

## 4. Handshake

```json
{"type":"HELLO","protocol":"CTP","version":1,"minVersion":1, "deviceId":"0f1e…","deviceName":"Pixel 8","deviceType":"phone", "capabilities":["folders","resume","multiConn"],"sessionId":"<16B hex random>", "nonce":"<16B hex random>","timestamp":1737000000}
```

- 4.1. HELLO_ACK mirrors with responder values + chosen version.
- 4.2. sessionId = 16 random bytes (client-chosen, echoed by server in all session frames).
- 4.3. nonce + timestamp MUST be included and logged with session records (replay forensics); TLS binding makes cross-session replay ineffective (security-architecture.md T5).
- 4.4. First frame MUST be HELLO; any other → ERR 1001 + close.

## 5. Version negotiation

- 5.1. Effective version = min(sender.version, receiver.version) if ≥ max(sender.minVersion, receiver.minVersion); else ERR 5001 payload {supported:[…], recommended:…} + close.
- 5.2. Capability strings are additive; receivers MUST ignore unknown capabilities.

## 6. Offer / approval (see [file-transfer-specification.md](file-transfer-specification.md))

- 6.1. Sender MUST send OFFER and receive OFFER_ACK before any DATA frame. Violation → ERR 1004.
- 6.2. Manifest entries: id,name,relPath,size,mime,sha256. relPath sanitized per §9.1 and [security-requirements.md](security-requirements.md); v1 does not specify a complete sanitisation algorithm.
- 6.3. Receiver reply: OFFER_ACK{sessionId, accepted:[ids], chunkSize} (may be empty = decline) or REJECT{code}.
- 6.4. BEGIN{sessionId, order:[ids]} starts streaming. Files transfer sequentially in order; chunks within a file in order; ≤ 4 in-flight DATA frames (receiver MAY slow ACK to throttle).

## 7. Data & verification

- 7.1. Each DATA frame's chunkSha256 MUST match payload bytes; mismatch → receiver sends ERR 3004{fileIndex, chunkIndex}; sender retransmits that chunk ≤ 2 times → file fails.
- 7.2. Receiver ACKs progress every ≥ 1 MiB or ≥ 4 chunks: PROGRESS_ACK{fileIndex, bytesOk, nextChunk}.
- 7.3. Last chunk of a file → receiver verifies whole-file SHA-256 → FILE_RESULT{id, ok|failed, bytesOk}.
- 7.4. Session end: sender sends SESSION_DONE{results:[…]}; receiver replies SESSION_ACK → close. Either side MAY CANCEL{sessionId, code} at any point; receiver cleanup per local policy.

## 8. Resume

- 8.1. RESUME_QUERY{manifestHash} → if receiver holds state: RESUME_INFO{sessionId, files:[{id, bytesOk, nextChunk, chunkSize}]} else RESUME_MISSING{}.
- 8.2. Resume of a manifest whose file hashes no longer match local sources MUST fail at verify (§7.3) — partial acceptance is forbidden (ADR-009).

## 9. Security requirements (normative summary; full: [security-requirements.md](security-requirements.md))

- 9.1. Filenames/relPaths MUST be sanitized: reject absolute paths, .., drive letters, control characters; clamp length ≤ 255 B per component; receiver MUST re-root under its destination.
- 9.2. Text-message payloads ≤ 128 KiB, MUST NOT contain control chars other than \n\t.
- 9.3. Offers per peer rate-limited: ≤ 5 pending offers; excess → ERR 3008.
- 9.4. Implementations MUST NOT execute, preview, or auto-open received content.

## 10. Errors

```json
{"type":"ERR","code":3004,"message":"chunk hash mismatch","sessionId":"…","context":{…}}
```

— registry: error-codes.md. After ERR, the sender decides retry/resume/abort.

## 11. Profiles (transport capability)

HELLO.capabilities MAY include "multiConn" → per-file secondary data connection MAY be opened (TLS, same handshake, DATA-only). Spec v1 defines it; support is optional.
