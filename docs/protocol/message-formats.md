# Message formats

Status: normative · Framing: [protocol-specification.md](protocol-specification.md) §3

## Frame header (8 bytes, big-endian)

| Offset | Size | Field |
| --- | --- | --- |
| 0 | 1 | type: 0x01 JSON control · 0x02 binary data |
| 1 | 3 | reserved (zero) |
| 4 | 4 | payload length (uint32) |

## Control messages (JSON)

| type | Direction | Key fields (beyond type,sessionId) |
| --- | --- | --- |
| HELLO / HELLO_ACK | both | protocol:"CTP", version, minVersion, deviceId, deviceName, deviceType, capabilities[], nonce, timestamp |
| PAIR_REQUEST | sender | tok, myFingerprint, deviceName |
| PAIR_CHALLENGE | listener | tok, myFingerprint, challenge |
| PAIR_RESPONSE | sender | challenge |
| PAIR_CONFIRM | listener | trust:true |
| OFFER | sender | manifestHash, files:[{id,name,relPath,size,mime,sha256}], totalBytes, text? (≤128 KiB, files may be empty) |
| OFFER_ACK | listener | accepted:[ids], chunkSize, downloadDir not disclosed |
| REJECT | listener | code |
| BEGIN | sender | order:[ids] |
| DATA | sender | binary frame — ChunkHeader + bytes ([protocol-specification.md](protocol-specification.md) §3.3) |
| PROGRESS_ACK | listener | fileIndex, bytesOk, nextChunk |
| FILE_RESULT | listener | id, ok, bytesOk |
| PAUSE / RESUME | both | — (RESUME receiver-side implies offsets already known) |
| RESUME_QUERY | sender | manifestHash |
| RESUME_INFO | listener | files:[{id,bytesOk,nextChunk,chunkSize}] |
| RESUME_MISSING | listener | — |
| CANCEL | both | code |
| SESSION_DONE | sender | results:[{id,ok,bytesOk}] |
| SESSION_ACK | listener | — |
| PING / PONG | both | ts |
| ERR | both | code, message, context? |

## Canonicalization rules (for manifestHash)

JSON with sorted keys, no whitespace, UTF-8; manifestHash = SHA-256(canonical OFFER.files array JSON).Both sides MUST derive identically ([chunking-and-resumption.md](chunking-and-resumption.md)).

## Example OFFER

```json
{"type":"OFFER","sessionId":"a1b2…","manifestHash":"9f2c…","totalBytes":1048576, "files":[{"id":"f1","name":"report.pdf","relPath":"docs/report.pdf",           "size":1048576,"mime":"application/pdf","sha256":"<64hex>"}]}
```
