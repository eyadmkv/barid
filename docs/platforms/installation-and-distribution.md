# Installation & distribution

Status: planned · Related: [windows.md](windows.md) · [android.md](android.md)

## Windows

| Channel | Artifact | Notes |
| --- | --- | --- |
| Direct download | NSIS installer .exe (x64) | Per-user install; one optional elevated step adds the Private-profile firewall rule, and declining it falls back to the Windows prompt (DECISIONS.md) |
| Microsoft Store | MSIX | Not used — the Tauri pipeline produces the NSIS .exe only, and distribution is from his own site (DECISIONS.md, ADR-001) |
| winget | Manifest PR to winget-pkgs | Points to the release download on his own site |
| Portable zip | Unpacked build | No firewall rule — first-run card guides manual allow |

Signing: decision pending (EV cert vs Azure Trusted Signing) — tracked in [../project/open-decisions.md](../project/open-decisions.md); required before v1.0 stable.

## Android

| Channel | Artifact | Notes |
| --- | --- | --- |
| Play Store | AAB | Not used — distribution is from his own site (DECISIONS.md) |
| Direct APK | Signed APK | "Install unknown apps" flow documented; same signing key as Play |

## Common

- Auto-update: Windows through tauri-plugin-updater against the signed manifest on his own site; Android downloads the new APK by itself on unmetered connections and asks the user to install it ([updater plan](../updater/README.md)). That manifest fetch is the only non-LAN request the app makes (NFR-1).
- Release artifacts are reproducible from CI; checksums published per release.
- No telemetry-gated installers, no bundled offers, no download-redirect chains (product principles).
- docs/quality/
