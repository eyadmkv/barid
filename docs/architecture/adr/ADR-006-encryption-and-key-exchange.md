# ADR-006: Encryption & key exchange — TLS 1.3 + pinned Ed25519 device identity

Status: Accepted · Date: January 2026

## Context

All traffic is LAN-local but the LAN is adversarial by default (shared dorm/office/café Wi-Fi, ARP spoofing tools are trivial). We need authenticated encryption without any PKI.

## Requirements

- Every connection encrypted + mutually authenticated; fingerprint identity; no CA; no pins in code.
- Platform-independent; implemented once in the Rust core (rustls) to avoid OS TLS variance (e.g., .NET's SslStream relies on Schannel, whose TLS 1.3 defaults differ across Windows builds).

## Options

| Option | Assessment |
| --- | --- |
| TLS 1.3, self-signed Ed25519 cert per device, SHA-256(DER) fingerprint pinned | ✅ Chosen: modern AEAD suite, PSK-free mutual auth via fingerprints, rustls implements it identically everywhere |
| TLS 1.2 (broader compat) | Unneeded — both ends are us; 1.3-only simplifies policy |
| Noise protocol framework (XX pattern) | Elegant, but TLS 1.3 gives us mature tooling, session tickets, and easier third-party implementation |
| Manual symmetric key exchange | Weaker identity model; rejected with pairing choice (ADR-005) |

## Decision

- Each device generates an Ed25519 key pair at first run; a self-signed certificate (Ed25519 signature, 10-year validity) wraps the public key.
- Fingerprint = SHA-256 of the certificate DER, shown in UI as hex groups + word code.
- TLS 1.3 only, both directions verify peer fingerprint against the trust store: paired → must match pin, else abort 2001; unpaired → TOFU UI gate before any payload.
- Cipher policy: rustls defaults (TLS13_AES_128_GCM / CHACHA20_POLY1305); no configuration knobs exposed.

## Consequences

- ✅ Identical security on every platform; no reliance on OS TLS defaults; MITM fails closed.
- ✅ Fingerprint doubles as stable device identity across IP changes (discovery-architecture.md).
- ⚠️ Key loss (app data cleared) = identity loss; re-pairing required (documented behavior, not a security defect).
- ⚠️ Ed25519-in-TLS supported by rustls; third-party implementers must use a TLS 1.3 stack with Ed25519 cert support (requirement recorded in ../protocol/security-requirements.md).

## Sources

RFC 8446 (TLS 1.3, accessed Jan 2026); rustls + ring/ed25519 docs (accessed Jan 2026); LocalSend's fingerprint approach studied as prior art
