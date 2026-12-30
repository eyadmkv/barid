# Decisions

Settled decisions for Barid, recorded with the reason behind each one, so a later reader knows why a choice was made rather than only what it was. Every entry below was decided on **30 December 2026**.

The planning documents in this repository were written before these decisions and were not rewritten. Where one of them disagrees with this file — the discovery and transfer port numbers, Windows packaging, the product name — this file is the current decision and the older text is the reasoning that led here. The updater plan is in [docs/updater/README.md](docs/updater/README.md).

---

## One Rust core behind UniFFI, shared by both platforms

**Decided 30 Dec 2026.** One implementation of the core, in Rust, used by both Android and Windows: Windows links it as a Rust crate and Android reaches it through UniFFI. Not two implementations of the same logic in two languages.

**Why:** the protocol, the cryptography, discovery, chunking, hashing and resume are where the bugs and the security risk live. Two implementations would drift the first time one side got a fix, and a protocol mismatch between our own apps is the kind of failure that is hard to see and expensive to debug. One core keeps the wire behaviour identical on both platforms and leaves one place to fix a defect. The UIs stay native, so each platform still looks and behaves like itself.

## Android and Windows only

**Decided 30 Dec 2026.** These two platforms are the whole scope. No iOS, no macOS, no Linux.

**Why:** one developer can carry two platforms properly. Each extra platform is not a build target, it is another UI, another packaging and update path, another background-execution model and another set of OS restrictions to learn and keep up with. iOS and macOS also bring signing and distribution costs that do not pay for themselves at this stage. Linux adds packaging permutations without adding users we cannot already reach. The other platforms are out of scope now, not judged worthless.

## No LocalSend interoperability in version one

**Decided 30 Dec 2026.** Version one speaks only its own protocol. A compatibility mode with LocalSend is wanted later, and Quick Share interoperability was raised as a further option; both are deferred.

**Why:** interoperability means implementing and then tracking someone else's pairing model, framing and quirks, and a half-compatible mode is worse than none because it fails in ways users blame on us. Shipping our own protocol first keeps the first release small. Both are recorded as deferred rather than dropped so the option stays open and the protocol is not designed in a way that forecloses it.

## The product name is Barid

**Decided 30 Dec 2026.** The product is called Barid. "Caring" was the working title and is now retired everywhere.

**Why:** the name was an open decision with the working title standing in for it. It is now settled, so the documentation says Barid where it names the product.

**Revised 30 Dec 2026.** The first version of this entry kept the old name in the repository name, URLs, file paths, crate and assembly names and protocol strings, on the reasoning that renaming them would break clones, links, on-disk paths and wire identifiers. Nothing has shipped, so nothing depends on those names and there is no compatibility to preserve. The repository is now `eyadmkv/barid`, and the mDNS service, QR scheme, storage paths, tool names and protocol acronym (`BTP`, Barid Transfer Protocol) follow it.

## Distributed from his own site

**Decided 30 Dec 2026.** Downloads come from his own website. Not the Play Store, not the App Store. No domain has been chosen yet.

**Why:** self-distribution keeps the app outside store policy, store review timing and the store's cut, and it keeps the release schedule in one person's hands. It also fits the product: the app is offline-first and has no accounts, so there is no store infrastructure it needs. The cost is that the site and the update manifest become part of the release process, which is why the manifest is signed (see below). The domain is still open, and the manifest URL depends on it.

## Chunk size 512 KiB

**Decided 30 Dec 2026.** Files are transferred in 512 KiB chunks.

**Why:** large enough that per-chunk overhead (framing, TLS records, syscalls) stays a small share of the bytes on the wire, small enough that a chunk is cheap to hold in memory on a phone, cheap to re-send after a drop, and fine-grained enough that resume and progress reporting stay smooth.

## One fixed discovery port, 47823

**Decided 30 Dec 2026.** Discovery uses the fixed port 47823. The transfer connection's port may vary, so the Windows firewall rule is scoped to the program rather than to a port.

**Why:** a fixed discovery port makes discovery predictable for users and for anyone writing firewall guidance, and it is one port to open instead of a range. The transfer port cannot be fixed the same way: it is negotiated per session, so a port-scoped rule would be wrong half the time and would break quietly. A program-scoped rule covers every port the app uses and survives changes to the transfer port.

## Windows installs as a plain .exe with an NSIS installer

**Decided 30 Dec 2026.** Windows is a plain `.exe` built with NSIS, installed per-user rather than into Program Files. Install performs one optional elevated step that adds a Private-profile firewall rule. If the user declines elevation, the app still installs and falls back to the normal Windows firewall prompt on first use.

**Why:** a per-user install avoids an elevation prompt for the ordinary case and leaves the installed files writable by the user who runs them, which is what an in-app updater needs; a machine-wide install would make every update an admin action. The only thing that genuinely needs administrator rights is the firewall rule, so it is the only elevated step, it is optional, and declining it degrades to the Windows prompt instead of a broken install.

## Updating uses tauri-plugin-updater, and the manifest is signed

**Decided 30 Dec 2026.** Windows updates go through `tauri-plugin-updater` and the NSIS installer. The update manifest is signed, not only the artifact.

**Why:** the manifest is what tells the app which version exists and which URL to fetch. Signing only the artifact would still let an attacker hand the app an older but validly signed installer, or point it at a different artifact, so the signature has to cover the version, the URL and the hashes. Signing the manifest binds those together and makes a downgrade or a redirect a verification failure. The signature is checked against a key baked into the binary.

## Android updates download automatically on unmetered connections

**Decided 30 Dec 2026.** The Android build checks for updates, downloads them by itself when the connection is unmetered, and shows a single notification.

**Why:** there is no store to do this, so the app has to. Downloading only on unmetered connections avoids spending the user's mobile data without asking, and one notification keeps the user informed without nagging. Installing still needs the user's tap, which Android requires.

## Windows rollback by re-releasing old code under a higher version

**Decided 30 Dec 2026.** To undo a bad Windows release, the old code is released again under a higher version number, and a manual download link to the previous version is kept available.

**Why:** the updater refuses to move backwards, and it should, since that refusal is what stops a malicious downgrade. So a rollback has to look like an ordinary upgrade: same code, higher version. The manual link covers the case where the bad build cannot start well enough to update itself.

## Still open

Two things are deliberately not decided yet. Both are needed before release, neither blocks the work that comes first.

- **Android developer verification** — whether to register the app, take a limited-distribution account, or rely on the power-user flow for installing unverified apps. It depends on Google's current policy and on whether distributing from his own site is workable without registration.
- **Licence** — not chosen. It interacts with the wish for other people to be able to implement the protocol, so it should be settled before the first public release rather than by default.
