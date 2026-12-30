# User flows

Related: [screen-specifications.md](screen-specifications.md) · protocol sequences: [../protocol/example-sequences.md](../protocol/example-sequences.md)

## Flow 1 — Send files

```mermaid
flowchart TD
A[Send tab] --> B[Choose content\nfiles / folder / text]
B --> C{Devices found?}
C -->|yes| D[Pick device card]
C -->|no| E[Empty state:\nScan QR · Enter IP · Help]
E --> D
D --> F{Peer trust state?}
F -->|paired| G[OFFER sent]
F -->|unverified| H[Verify sheet:\nname + fingerprint words]
H -->|confirm| G
H -->|deny| A
G --> I[Receiver approves]
I -->|accepted| J[Progress screen]
I -->|rejected| K[Polite decline state]
J --> L[Done summary\nOpen folder / Send more]
```

## Flow 2 — Receive

```mermaid
flowchart TD
A[Receive availability ON] --> B[Incoming OFFER]
B --> C[Approval sheet:\nsender, count, size, types]
C -->|Accept all| D[Save + progress]
C -->|Choose 🔶| E[File checklist → Accept selected]
C -->|Reject| F[Sender told; nothing written]
D --> G[Completed notification\nOpen / Show in folder]
```

## Flow 3 — Receive approval (first contact / security)

Approval sheet shows: device name and short fingerprint; "This device is new — verify before accepting" with word-code compare; Accept-once / Always-from-this-device 🔶 / Reject. No content preview of unknown types (security posture: [../architecture/security-architecture.md](../architecture/security-architecture.md)).

## Flow 4 — Pairing (QR)

```mermaid
flowchart TD
A[Devices → Pair new device] --> B[Show QR + 'or enter code']
B --> C[Other device scans]
C --> D[Both show: names + fingerprints]
D --> E{Both confirm?}
E -->|yes| F[Paired ✓ trusted]
E -->|no / mismatch| G[Abort + explain identity mismatch]
```

## Flow 5 — Interrupted transfer recovery

```mermaid
flowchart TD
A[Transfer active] --> B[Connection lost]
B --> C[Status: Reconnecting… auto ×3]
C -->|back online| D[RESUME → continue from offset]
C -->|offline| E[Paused state + Resume button]
E --> F[User resumes later\nfrom Transfers or notification]
D --> G[Verify → Done]
```

## Flow 6 — Onboarding & permissions

Welcome (what Caring is; offline promise) → 2. Device name → 3. Platform permission coaching (contextual, with "why") → 4. Optional tour of pairing. Permission-denied paths always offer: retry / open settings / continue-degraded (manual IP only).
