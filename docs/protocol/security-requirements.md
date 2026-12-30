# Security requirements (normative)

Status: normative · Related: security-architecture.md · ADR-005/006

## MUST

- TLS 1.3 only; reject anything else (5002/2005). No plaintext mode may exist in code.
- Identity = Ed25519 self-signed cert; fingerprint = SHA-256(DER); verify against trust store on every connection; mismatch → 2001 close.
- No file/text byte transfer before OFFER_ACK (enforce in state machine, not just UI).
- Sanitize every name/relPath: no absolute, no .., no drive letters, no control chars; re-root at destination; cap component length 255 B.
- Rate-limit: ≤5 pending offers/peer; ≤2 concurrent sessions/peer.
- Persist trust rows + history with peer fingerprint (forensics for replay/impersonation review).
- Ignore unknown JSON keys; skip unknown frames (forward compatibility is a security property: prevents misparse-as-trust).
- Zero egress except updates: implementations MUST NOT open non-LAN connections other than the signed update-manifest fetch on the project's own site (DECISIONS.md); no other update or telemetry traffic is permitted.

## MUST NOT

- Execute/preview/auto-open received content; render received text as HTML.
- Trust device names, mDNS records, or IPs for authorization.
- Cache "verified" status across fingerprint changes.
- Log file contents; logs carry hashes/metadata only (privacy).

## SHOULD

- Memory-zero key material; use OS key storage where trivially available (Keystore/DPAPI) 🔶.
- Constant-time fingerprint comparison.
- Fuzz manifest/filename parsers (see [../quality/security-testing.md](../quality/security-testing.md)).

## Guaranteed vs not (mirrors security-architecture; repeated here for implementers)

- ✅ Encrypted, authenticated channel after pairing; approval-before-bytes; content-verified delivery.
- ❌ No protection for malicious payload inside an approved file; no protection if user approves an unverified impersonator; no availability guarantee on isolated networks.
