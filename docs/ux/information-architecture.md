# Information architecture

Related: [navigation-structure.md](navigation-structure.md) · [screen-specifications.md](screen-specifications.md)

## Top-level objects

| Object | Definition | Lives |
| --- | --- | --- |
| Device | A peer (discovered/paired), with fingerprint + trust state | Devices |
| Session | One offer→transfer unit (direction, peer, manifest) | Transfers |
| File item | One entry in a session, with state | inside Session |
| History entry | Ended session record | History |
| Settings | Preferences grouped by concern | Settings |

## IA (identical across platforms)

```text
Caring
├── Send            (pick content → pick device → session)
├── Receive         (availability toggle, pending approvals, active receives)
├── Transfers       (active + recent sessions; tap → detail)
├── Devices         (nearby / paired; trust actions)
├── History         (past sessions, re-send)
└── Settings        (General · Transfers · Devices & trust · Network · Appearance · About)
```

## Navigation rules

- Max 2 taps: Home → any top-level section.
- Sessions open as sheets (Android) / in-place detail (Windows), not new top-level tabs.
- Approval is always modal-ish and blocking — a system-level concern, never buried.
- Deep links: notification tap → specific session detail; QR scan result → pairing confirm.
