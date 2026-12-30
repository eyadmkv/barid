# Screen specifications

Each screen lists purpose, content, actions, and all states (loading/empty/error/permission/offline). Related: [user-flows.md](user-flows.md) · tokens: [design-tokens-and-theming.md](design-tokens-and-theming.md)

## S1 Home/Send

- Content: primary "Send files" / "Send text" actions; recent destinations (paired devices); availability toggle.
- States: empty (no devices → QR/IP entry); scanning (skeleton cards ≤3 s); permission-denied (nearby-networks coaching card); offline (Wi-Fi down banner).

## S2 Device picker

- Cards: avatar-ish type icon, name, trust badge (✓ paired / • new), last-seen. Sort: paired first, then signal recency. Stale devices greyed with "left the network".
- Actions: tap = select; long-press/right-click = trust menu; "+ Add by IP / Scan QR".

## S3 Session detail (transfer)

- Header: peer + direction; aggregate progress, speed, ETA; per-file list with per-file states (queued · transferring · paused · verified · failed_hash · failed_network · cancelled).
- Actions: Pause/Resume, Cancel (confirm), Retry failed, "Save log" 🔶.
- States: as above + reconnecting (animated, honest: "reconnecting, resumable").

## S4 Receive hub

- Availability toggle with clear copy: "Visible to nearby Barid devices"; default download folder row; pending approval cards.
- Approval sheet (S4a): sender name+fingerprint, item count, total size, type chips; actions Accept / Choose files 🔶 / Reject; security note for unverified peers ([user-flows.md](user-flows.md)).

## S5 Devices

- Sections: Paired (trust actions: Verify words, Rename, Auto-receive toggles, Forget) · Nearby (pair action).
- Pairing screen: big QR + "enter code instead"; confirm dialog shows both fingerprints + word code ([user-flows.md](user-flows.md)).
- Identity-changed error state: red banner + "Verify or Forget".

## S6 History

Filters: direction, outcome; rows: peer, summary, size, when, outcome icon; tap → detail + "Send again" (reconstructs offer).

## S7 Settings

Groups: General (device name) · Transfers (download dir, auto-receive policy, keep-partials, retention) · Network (discovery toggles incl. UDP probe, port override with warning) · Appearance (theme: system/light/dark) · About (version, protocol version, licenses — pending [../../LICENSE.md](../../LICENSE.md)).

## State coverage checklist (applies to every screen)

loading · empty · success · permission-denied · disconnected/offline · device-stale · identity-changed · storage-full · protocol-mismatch ("update other device").
