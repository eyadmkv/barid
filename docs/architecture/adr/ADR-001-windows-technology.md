# ADR-001: Windows desktop technology

Status: Accepted (planning), validation spike required before M1 exit · Date: 30 December 2026 · Supersedes the January 2026 WinUI 3 decision, which is recorded under "What this replaces" · Related: ADR-002, DECISIONS.md, [../windows-architecture.md](../windows-architecture.md)

## Context

Windows is a first-release platform. The choice decides the UI toolkit, the packaging and update path, and how the Rust core reaches the UI. The brief asks for technologies evaluated objectively rather than a default cross-platform UI framework.

Most of the stack is settled elsewhere: one Rust core shared with Android behind UniFFI (ADR-002), a per-user NSIS install, and `tauri-plugin-updater` (DECISIONS.md). What is left is the Windows UI shell, and the question it raises is build cost, not protocol design. The wire behaviour, the cryptography, chunking, hashing and resume come from the core whichever shell sits on top.

## Requirements

- Windows 10 21H2 and Windows 11, light and dark, keyboard and screen-reader access.
- Reaches the Rust core directly, with no managed runtime in the transfer path.
- A signed installer, and background networking without app-store restrictions.
- One toolchain a single developer can build, sign, ship and update.

## Options

| Option | Nativeness | Core interop | Packaging | Risk |
| --- | --- | --- | --- | --- |
| Tauri 2 (chosen) | ★★, web UI in WebView2 | Direct: the core is a Rust crate in the Tauri backend | NSIS `-setup.exe`, per-user, `tauri-plugin-updater` | Web UI on Windows; a larger attack surface in the webview; the renderer is not native |
| WinUI 3 / .NET 10 | ★★★ (Mica, native controls, Fluent) | UniFFI-generated C# bindings plus a .NET runtime | NSIS .exe, per-user | A second UI language, a second binding surface and a .NET runtime to build, ship and update, for a UI the core does not need |
| WPF + .NET 10 | ★★ (mature, dated default look) | Same as WinUI 3 | Mature | The same .NET cost; off-Fluent look on Windows 11 |
| Avalonia | ★★ | UniFFI C# bindings, or a Rust-side binding | Good | Third-party stack with its own Fluent approximations; still .NET |
| Flutter Desktop | ★★ (own rendering) | FFI | Good | Draws the whole UI instead of native controls; LocalSend's choice, and we deliberately differ |
| Electron | ★ | node FFI | Heavy | Memory and binary size; rejected on leanness |
| Qt/C++ | ★★★ | Native | Good | A second language next to Rust; licensing care |

## Decision

Tauri 2 for the Windows shell, over the same Rust core that Android binds through UniFFI, packaged as a per-user NSIS `.exe` and updated with `tauri-plugin-updater` (DECISIONS.md).

Why:

- **One toolchain.** The core is Rust, and under Tauri the shell is Rust as well. WinUI 3 would add C#, UniFFI-generated C# bindings and a .NET runtime to build, sign, ship and update, and none of it would touch the protocol, the crypto or the transfer engine.
- **The installer and the updater already exist.** NSIS output and `tauri-plugin-updater` come with a toolchain he already ships with, and the updater plan in [../../updater/README.md](../../updater/README.md) is written against them. WinUI 3 would need the same installer built another way.
- **The "two UI paradigms" objection does not survive inspection.** It was the January 2026 reason for rejecting Tauri: a web UI would sit beside Compose as a second paradigm. WinUI 3 sits beside Compose in exactly the same way. It is XAML and C#, not Compose. Sharing a toolkit with Android was never on the table, so being different from Android is not a cost Tauri adds.

What the decision does not claim: that a Tauri window looks or behaves like a native Windows app. It does not. The costs are real and are accepted:

- **A web UI on Windows.** The interface is HTML, CSS and TypeScript in WebView2, not native controls. Window chrome, menus and drag and drop are imitated, not inherited.
- **A larger attack surface in the webview.** The UI runs a browser engine. It is not a network client: the app loads no remote content, the webview opens no connections, and the core still owns every socket. But a renderer that parses markup and runs script is more code exposed to hostile input than a native control tree.
- **A renderer that is not native.** Text rendering, input methods, high-contrast behaviour and screen-reader semantics come from the webview's UI Automation tree rather than from WinUI. They can meet the accessibility bar; they do not meet it by default.

## Consequences

- ✅ One language across the core and the Windows shell. UniFFI stays an Android concern, and there is no C# surface to keep in step with the Rust one.
- ✅ The decided packaging holds without extra work: per-user NSIS install, files writable by the user, `tauri-plugin-updater` with the signed manifest (DECISIONS.md).
- ⚠️ WebView2 is part of Windows 10 (April 2018 onward) and Windows 11, so the supported versions already have it. The installer's default mode downloads the WebView2 bootstrapper when the runtime is missing, which would be an install-time network request; the spike has to choose between `skip` and the embedded offline installer (about 127 MB) to keep the install offline (NFR-1).
- ⚠️ Spike M1 must validate: the core linked as a crate with async events reaching the webview without stalling it; Dnssd register and browse from the Rust backend; the per-user NSIS install with the optional elevated firewall step; tray, single instance and the updater's quiet install mode; and the webview's accessibility tree with Narrator and Accessibility Insights.
- ⚠️ If the spike shows the webview cannot meet the accessibility or performance bar, the fallback is a native shell (WinUI 3 or Avalonia) over the same core, recorded in a new ADR that supersedes this one.

## What this replaces

The January 2026 version of this ADR chose WinUI 3 on .NET 10 and rejected Tauri in its options table on "web-UI accessibility/perf overhead; two UI paradigms". Both statements are superseded as of 30 December 2026 by the decision above, and the WinUI 3 row now appears in the options table as the considered alternative.

The nativeness reasoning was right and is not retracted: WinUI 3 is the more native result. What it got wrong was the price. It counted the native look and did not count the second UI language, the generated C# binding surface and the .NET runtime that come with it, and it treated "a different paradigm from Compose" as a fault in Tauri when WinUI 3 has the same fault.

## Sources

- Tauri, "Windows Installer": NSIS and WiX targets, `installMode`, WebView2 installation modes, 127 MB offline installer ([v2.tauri.app/distribute/windows-installer](https://v2.tauri.app/distribute/windows-installer/), accessed 30 Dec 2026)
- Tauri, "Single Instance" plugin ([v2.tauri.app/plugin/single-instance](https://v2.tauri.app/plugin/single-instance/), accessed 30 Dec 2026)
- Tauri, "Updater" plugin: signatures, `installMode` ([v2.tauri.app/plugin/updater](https://v2.tauri.app/plugin/updater/), accessed 30 Dec 2026)
- Microsoft, "Windows App SDK / WinUI 3" docs (developer.microsoft.com/windows/apps, accessed Jan 2026)
