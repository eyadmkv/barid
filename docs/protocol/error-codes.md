# CTP error codes

Status: normative · Usage: ERR{code,message,context} ([message-formats.md](message-formats.md))

## 1xxx — Protocol/framing

| Code | Meaning | Expected aftermath |
| --- | --- | --- |
| 1001 | First frame not HELLO | close |
| 1002 | Frame exceeds size limits | close |
| 1003 | Malformed JSON / unknown required field | close |
| 1004 | DATA before OFFER_ACK | close (security invariant) |
| 1005 | Offset/size out of supported range | close |

## 2xxx — Identity & security (fail closed; never auto-retry)

| Code | Meaning |
| --- | --- |
| 2001 | Fingerprint mismatch vs pin |
| 2002 | Fingerprint ≠ QR/PAIR claim (suspected MITM) |
| 2003 | TOFU declined by user |
| 2004 | Pairing token invalid/expired/used |
| 2005 | TLS policy violation (e.g., < TLS 1.3) |

## 3xxx — Transfer/session (recoverable)

| Code | Meaning | Typical recovery |
| --- | --- | --- |
| 3001 | Receiver storage full | free space → resume |
| 3002 | Destination write error (permissions) | receiver changes folder → resume |
| 3003 | Path invalid after sanitization | sender fixes name |
| 3004 | Chunk hash mismatch (context: fileIndex, chunkIndex) | retransmit ≤2 → file fail |
| 3005 | Manifest hash mismatch (offer vs resume) | fresh session |
| 3006 | File hash mismatch at completion | re-send; keep-partial optional |
| 3007 | Approval timeout (120 s) | re-offer |
| 3008 | Offer rate-limit exceeded | back off |
| 3009 | Conflicting active session (same manifestHash) | wait for existing |
| 3010 | Cancelled by peer | cleanup per policy |

## 4xxx — Local environment (receiver-reported)

| Code | Meaning |
| --- | --- |
| 4001 | Listener unavailable (app closing) |
| 4002 | Discovery/probe disabled by policy |
| 4003 | Text payload rejected (size/chars) |

## 5xxx — Compatibility

| Code | Meaning | Context |
| --- | --- | --- |
| 5001 | No version intersection | {supported:[…],recommended:…} |
| 5002 | Required capability missing (e.g., resume requested, peer lacks it) | context.cap |

UI mapping rules (one primary action per error): [../architecture/error-handling-and-recovery.md](../architecture/error-handling-and-recovery.md).
