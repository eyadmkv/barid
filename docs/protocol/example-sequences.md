# Example communication sequences

Worked examples for implementers. Hex is abbreviated (…). Related: [protocol-specification.md](protocol-specification.md)

## 1. Happy path — one file (paired peers)

```mermaid
sequenceDiagram
participant S as Sender
participant R as Receiver
Note over S,R: TCP + TLS 1.3 (fingerprints pinned ✓)
S->>R: 01 HELLO v1 caps=[resume,folders] sessionId=aa11…
R->>S: 01 HELLO_ACK v1 caps=[resume] sessionId=aa11…
S->>R: 01 OFFER manifestHash=9f2c… files=[f1 report.pdf 1MiB sha256=beef…]
R->>S: 01 OFFER_ACK accepted=[f1] chunkSize=524288
S->>R: 02 DATA file=0 chunk=0 len=524288 sha256=12ab…
S->>R: 02 DATA file=0 chunk=1 len=524288 sha256=34cd…
S->>R: 02 DATA file=0 chunk=2 len=4096 sha256=56ef…
R->>S: 01 PROGRESS_ACK file=0 bytesOk=1048576 nextChunk=3
R->>S: 01 FILE_RESULT id=f1 ok=true bytesOk=1052672
S->>R: 01 SESSION_DONE results=[{f1,ok}]
R->>S: 01 SESSION_ACK
Note over S,R: close_notify → FIN
```

## 2. Interrupted transfer + resume (receiver-authoritative)

```mermaid
sequenceDiagram
participant S as Sender
participant R as Receiver
Note over S,R: session aa22… chunk 5/1000 → Wi-Fi dies
Note over R: .cpart holds 5 chunks; state row persisted
S->>R: (new TCP+TLS) 01 HELLO sessionId=aa22…
R->>S: 01 HELLO_ACK
S->>R: 01 RESUME_QUERY manifestHash=9f2c…
R->>S: 01 RESUME_INFO files=[{f1, bytesOk=2621440, nextChunk=5, chunkSize=524288}]
S->>R: 02 DATA chunk=5 … (continues)
```

## 3. MITM attempt on unpaired pairing (fails closed)

```mermaid
sequenceDiagram
participant S as Sender
participant M as Attacker (proxy)
participant R as Receiver
S->>M: TLS (scanned QR fp=AAAA…)
M->>R: TLS (own cert fp=BBBB…)
R->>M: PAIR_CHALLENGE
M->>S: PAIR_CHALLENGE (relayed)
S->>M: PAIR_RESPONSE tok match? fp≠AAAA…
Note over S: in-connection fingerprint BBBB… ≠ QR AAAA… → ERR 2002 → abort, alert shown
```

## 4. Error + recovery: receiver storage full

- S→R DATA chunk=77 → R→S ERR 3001 "storage full" (context: file=f1).
- Engine: session → paused (sender), receiver state intact.
- User frees space → receiver UI "Resume" → engine resumes at nextChunk per chunking-and-resumption.md — no re-approval (same manifestHash).
- docs/ux/
