# Connection lifecycle

Status: normative · Related: [protocol-specification.md](protocol-specification.md) §4, §6

## Connection state machine

```mermaid
stateDiagram-v2
[*] --> Connecting: TCP dial (sender) / TCP accept (listener)
Connecting --> TlsHandshake
TlsHandshake --> FingerprintCheck: TLS 1.3 established
FingerprintCheck --> Aborted: mismatch (ERR 2001/2002)
FingerprintCheck --> Hello: match or TOFU gate passed
Hello --> Ready: HELLO/HELLO_ACK + version negotiated
Ready --> InSession: OFFER/… or PAIR_*
InSession --> Draining: SESSION_DONE/CANCEL
Draining --> Closed: SESSION_ACK
Connecting --> Failed: unreachable/timeout
TlsHandshake --> Failed: TLS error
Failed --> Closed
Aborted --> Closed
Closed --> [*]
```

Timeouts (normative): TCP connect 5 s; TLS 10 s; HELLO 10 s; OFFER_ACK ≤ 120 s (user approval); between-chunk idle 30 s → sender may send PING{ts} → PONG within 10 s, else treat as dead. All timeouts are engine config, not UI concerns.

## Session state machine (sender view)

drafting → offering → active → paused → completing → done | failed | cancelled

- offering ends at OFFER_ACK/REJECT or 120 s approval timeout (ERR 3007).
- paused entered by PAUSE frame, local user, or connectivity loss with live receiver state.
- completing = final whole-file verifications in flight ([file-transfer-specification.md](file-transfer-specification.md)).

## Receiver view

Mirrors: idle → offer-pending (user approval) → receiving → paused → verifying → done | failed. Receiver MUST NOT accept DATA while offer-pending (test AC-T7).

## Close semantics

- Graceful: SESSION_DONE → SESSION_ACK → TLS close_notify → FIN.
- Abrupt: RST/timeout → receiver keeps resume state (ADR-009); sender marks interrupted.
- Either side MAY send CANCEL{code}; cleanup rules in [file-transfer-specification.md](file-transfer-specification.md).
