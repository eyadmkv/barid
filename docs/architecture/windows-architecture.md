# Windows architecture

Status: Accepted (planning) · Related: ADR-001 · [../platforms/windows.md](../platforms/windows.md)

## Structure

```text
Barid (Tauri 2: plain .exe installed per-user by an NSIS installer)
├─ src/ (web UI: HTML, CSS, TypeScript, bundled with the app, no remote content)
├─ src-tauri/ (Rust: Tauri commands, tray, single instance, updater hooks, FirewallGuide)
└─ core (Rust crate linked into src-tauri; the same core Android binds through UniFFI)
```

## Key design points

| Concern | Decision |
| --- | --- |
| Eventing | Core emits a serialized event struct through a single callback; the Tauri backend forwards it to the webview as a Tauri event, and the UI subscribes to it and holds its state in the frontend |
| Networking | Core owns sockets (tokio), Winsock used transparently; the backend opens no transfer sockets and the webview makes no network requests |
| Discovery | Adapter wraps Windows.Networking.ServiceDiscovery.Dnssd, called from the Rust backend; a Rust mDNS shim as fallback if the spike finds API gaps |
| Single instance | `tauri-plugin-single-instance`, registered before the other plugins; a second launch focuses the running window instead of starting a second copy |
| Webview | WebView2, present on Windows 10 (April 2018 onward) and Windows 11; the UI loads only bundled assets, no remote content, and the CSP is locked to them |
| Firewall | Install performs one optional elevated step that adds an inbound allow rule for the app, Private profile only; if elevation is declined the install still completes and the first transfer falls back to the normal Windows prompt; first-run page verifies the rule and guides the Public-profile choice ([../platforms/permissions-and-os-restrictions.md](../platforms/permissions-and-os-restrictions.md)) |
| Storage | %APPDATA%\Caring for state DB; receives default to Downloads\Caring, per-transfer picker available |
| Background | Desktop apps may run freely; still a visible UI/notification while a session runs; tray icon with quick receive toggle (Should-have, M5) |
| Packaging | One output: a plain .exe with an NSIS installer, installed per-user, downloaded from his own site; updates through tauri-plugin-updater ([../updater/README.md](../updater/README.md)) |

## Spike checklist (before ADR-001 exits "validation")

- Core linked as a Rust crate, with async events reaching the webview without stalling it.
- Dnssd register/browse from the Tauri backend.
- Per-user NSIS install + loopback-free LAN sockets confirmed; the optional elevated firewall step, and the fallback to the Windows prompt when it is declined.
- Tray icon, single-instance focus, and the updater's quiet install mode on a per-user install.
- Accessibility: Narrator and Accessibility Insights over the webview, and light/dark tokens from [../ux/design-tokens-and-theming.md](../ux/design-tokens-and-theming.md) applied to it.
