# Pairing & authentication

Status: normative · Related: ADR-005, ADR-006

## Trust states

unverified → pairing → paired (trusted); transitions: Forget→unverified; Verify→trusted-verified. Trust store row: {fingerprint PK, name, state, pairedAt, autoReceiveFiles:bool=false, autoReceiveText:bool}.

## Pairing handshake (after TLS + HELLO/HELLO_ACK)

```mermaid
sequenceDiagram
participant A as Device A (scanned QR)
participant B as Device B (displayed QR)
Note over A,B: TLS 1.3 done; fingerprints known in-session
A->>B: PAIR_REQUEST{tok, myFingerprint, deviceName}
B->>A: PAIR_CHALLENGE{tok, myFingerprint, challenge=<16B random>}
A->>B: PAIR_RESPONSE{challenge}
B->>A: PAIR_CONFIRM{trust=true}
Note over A,B: both write trust store rows (state=paired)
```

Rules (normative):

- tok MUST match the QR payload; single-use; expires 5 min after exp.
- Both sides MUST compare the in-connection fingerprint to the QR fp; mismatch → ERR 2002(possible MITM) and abort. This is the out-of-band check that defeats first-contact MITM.
- PAIR_CHALLENGE.challenge is echoed verbatim (liveness, binds pairing to this TLS session).
- Verification words: both UIs derive and display 6 words from the shared fingerprint pair via HKDF(fingerprintA ‖ fingerprintB sorted, "caring-verify-words") — visual confirmation 🔶 (UX convenience over already-pinned fingerprints; not a security requirement).

## TOFU (fallback without QR)

Unpaired connections surface both fingerprints + word code in a modal; explicit user confirm writes paired state; decline closes the session with ERR 2003.

## Authentication on ordinary sessions

Paired peers: listener requires fingerprint == pin (else 2001). Unpaired peers: approval gate (never silent). There are no passwords, accounts, or tokens beyond the pairing token.

## Revocation & re-pairing

Forget removes the row; the next contact is unverified again. If a device's key changes (reinstall), its fingerprint changes → old row mismatches → 2001 + "device identity changed" flow (security-architecture.md T3).
