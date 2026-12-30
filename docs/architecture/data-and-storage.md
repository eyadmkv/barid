# Data and storage

Status: Accepted · Related: ADR-009 · NFR-13

## Stores (all local, all inside the core)

| Store | Tech | Contents | Retention |
| --- | --- | --- | --- |
| Identity | Keychain-equivalent: app-private file, 0600 | Ed25519 seed, device name, settings | Until app data cleared |
| Trust store | SQLite | Peer fingerprint, display name, paired-at, verify state, per-device auto-receive flag | Until user Forget |
| Session state | SQLite | manifest hash, peer fp, chunk size, per-file: size, path (.cpart), chunk bitmap, contiguous offset, state | 72 h after last activity (configurable) |
| History | SQLite | session summary + per-file outcome, timestamps, peer, direction, bytes | 90 days default (configurable, max entries 5,000) |
| Partials | .cpart files in destination dir | Received bytes | Deleted on cancel (unless keep-partial), on verify-fail per policy, on retention expiry |
| Settings | SQLite KV | Download dir, auto-receive policy, discovery toggles, theme | Persistent |

## Schema principles

- All IDs are content-derived (manifest hash, file SHA-256) — restart-safe, replica-safe.
- No absolute source paths of sender's machine ever persisted on receiver (privacy); receiver stores destination-relative paths only.
- Filenames sanitized at schema level too: stored name is the sanitized name used on disk.

## Android/Windows destination mapping

| Platform | Default receive location | Picker |
| --- | --- | --- |
| Android | App-scoped Downloads via MediaStore (public Downloads collection) | SAF tree picker for custom root |
| Windows | %USERPROFILE%\Downloads\Caring | Native folder picker |

## Privacy invariants

- No telemetry tables, no network-visible storage.
- Clear-all action wipes trust store + history + partials (documented destructive action).
- Backups of app data by OS are allowed but contain no secrets beyond the identity key (device-local value).
