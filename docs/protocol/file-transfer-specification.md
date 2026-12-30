# File transfer specification

Status: normative · Related: ADR-007/008/009 · transfer-engine

## 1. Offer semantics

- Manifest = complete, immutable list of files[] with content hashes. Manifest hash is the session identity key for resume ([chunking-and-resumption.md](chunking-and-resumption.md)).
- text MAY accompany files (text-only share: empty files[]).
- Receiver OFFER_ACK.accepted ⊆ offered ids; empty = polite decline (SESSION_DONE follows).

## 2. Streaming

- Files in BEGIN.order, sequential; chunks in order; ≤ 4 in-flight DATA (flow control via PROGRESS_ACK cadence — [protocol-specification.md](protocol-specification.md) §7.2).
- Receiver appends verified chunks to <dest>/<sanitized relPath>.cpart at chunkIndex × chunkSize (sparse writes; last chunk may be short).
- Receiver MUST verify chunk hash before counting bytes; a failed chunk triggers one re-request cycle ([protocol-specification.md](protocol-specification.md) §7.1).

## 3. Completion

- Per file: whole-file SHA-256 over .cpart == manifest sha256 → atomic rename to final path → FILE_RESULT{ok} → history row.
- Mismatch → keep .cpart only if user enabled keep-partial; else delete; FILE_RESULT{failed}.
- Folder mode: empty directories are represented in manifest with size:0, dir:true and are created at completion time; zip-slip sanitizer runs on every relPath (security-architecture.md T7).

## 4. Pause / resume / cancel

| Action | Sender | Receiver |
| --- | --- | --- |
| Pause | PAUSE; stop sending; keep source handles | stop ACK window; persist state |
| Resume | RESUME_QUERY on new connection → stream from nextChunk | reply RESUME_INFO; continue .cpart |
| Cancel | CANCEL{code}; close | delete partials (unless keep-partial); history cancelled |

Resume re-approval: not required when manifestHash matches the paused session (identity is content, not user gesture); required again if the offer changes (new hash = new session).

## 5. Text/link messages

OFFER{text} → approval (unless paired auto-receive-text) → SESSION_DONE{results:[{id:"text",ok}]}; receiver shows text with copy action; ≤ 128 KiB; no HTML rendering — display as plain text (injection safety).

## 6. History rows (normative fields)

```text
{direction, peerFp, peerName, manifestHash, startedAt, endedAt, outcome: verified|failed_hash|failed_network|cancelled|rejected, files:[{name,size,ok}]}.
```
