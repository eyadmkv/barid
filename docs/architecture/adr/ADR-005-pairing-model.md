# ADR-005: Pairing model — QR fingerprint exchange + TOFU + explicit approval

Status: Accepted · Date: January 2026

## Context

An attacker on the same LAN can run a fake discovery record or intercept an unauthenticated first connection. We need a pairing experience as easy as SHAREit's, with LocalSend-grade privacy, and a trust model that survives "the same stranger appears twice".

## Requirements

- First-time pairing in one gesture; mutual verification; resistance to MITM and impersonation.
- Usable without QR (manual IP path); revocable; no accounts/servers.

## Options

| Model | Assessment |
| --- | --- |
| Shared password / PIN typed both sides | Familiar but typos, weak entropy in practice, no persistent identity |
| Blind TOFU only | MITM-vulnerable on first contact; fine as fallback with explicit fingerprint display |
| QR fingerprint exchange (Signal-style safety check) | Out-of-band channel defeats MITM at pairing; one scan; also carries direct-connect info (IP/port/token) |
| Pre-shared symmetric key from QR | Simpler crypto, but loses per-device identity → weaker revocation/impersonation story |

## Decision

Three trust states per remote device:

- Unpaired: every incoming offer requires explicit approval; sender sees receiver fingerprint; optional "verify" screen compares 6-word/emoji code derived from fingerprints.
- Pairing: scanning the QR imports {fingerprint, ip, port, oneTimeToken}; both sides confirm the pairing handshake (pairing-and-authentication.md); the fingerprint is then pinned.
- Paired (trusted): fingerprint pinned; optional auto-approve-receive per-device toggle (default off for files, on for text — configurable); revoke = Forget.

TOFU remains the fallback when pairing happened over manual IP: first connection shows the fingerprint prominently and requires confirmation to trust.

## Consequences

- ✅ Impersonation and first-contact MITM are defeated by the out-of-band fingerprint check; repeated connections are pinned (security-architecture.md).
- ✅ No server, no account; trust data is local-only (data-and-storage.md).
- ⚠️ Auto-approve convenience is opt-in and clearly labeled as a trade-off; documented in ../ux/screen-specifications.md settings spec.
