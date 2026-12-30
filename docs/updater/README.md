# Barid updater: implementation plan

Plan only, no code. Windows install method is fixed: plain `.exe` built with NSIS, per the decision of 30 Dec 2026. Android: sideloaded APK from barid's own site. No backend, no accounts, one developer.

Every claim about a platform API or a library below is cited to its official documentation. Where I could not confirm something, it is listed in section 8 and marked inline.

---

## 0. The shape of the update system

Three pieces, no server code:

1. **A static manifest** at a fixed URL on his site, plus a detached signature file next to it.
2. **Signed artifacts** next to the manifest, at versioned URLs that never change.
3. **A check-and-install path inside each app.**

Two keys, not one, and they have different lifetimes:

| Key | Signs | Enforced by | If lost |
| --- | --- | --- | --- |
| Android APK signing key (keystore) | the APK | Android's package manager | No further updates to that package name, ever. See 2.5. |
| Release key (Ed25519 / minisign) | the manifest, and the Windows installer | Barid itself, using a public key baked into the binary | Rotatable, if you plan for it. See 1.5. |

Do not reuse one key for both jobs. The Android key must stay offline and long-lived; the release key is used on every build.

---

## 1. The manifest

### 1.1 Fields

One JSON document, one entry per platform, pointing at immutable artifact URLs.

```
schema          1
channel         "stable" | "beta"      (one file per channel, not a field you filter on)
release_id      monotonically increasing integer (see 1.4)
pub_date        RFC 3339
version         "1.4.0"
notes           { "en": "...", "ar": "..." }
min_supported   lowest version you will still let run (security floor)
platforms: {
  android: {
    version_code   10400
    url            https://barid.app/dl/barid-1.4.0.apk
    size           6512640
    sha256         "..."
    min_sdk        26
  }
  windows-x86_64: {
    url            https://barid.app/dl/barid-1.4.0-setup.exe
    size           12845056
    sha256         "..."
    min_os         10.0.17763
    installer      "nsis"
  }
}
```

Rules that matter:

- **Artifact URLs must be immutable.** `barid-1.4.0.apk`, never `latest.apk`. A CDN or a proxy that serves a cached "latest" will hand an old file to a new manifest, and the hash check will fail in a way that looks like an attack.
- **Both the hash and the signature** belong in the manifest. The hash is what the app checks; the signature is what makes the hash trustworthy.
- **`version_code` for Android, `version` for humans.** They must be bumped together by the release script, and the app must compare the one the platform compares (2.6).
- If he uses `tauri-plugin-updater`'s static JSON, the format is fixed by that plugin and is smaller (`version`, `notes`, `pub_date`, `platforms.<os-arch>.{url,signature}`), and the signature it carries is the signature **of the artifact**, not of the JSON ([Tauri updater docs](https://v2.tauri.app/plugin/updater/)). Adding a detached signature over the JSON itself is a small addition on top, and section 1.3 explains why it is worth doing anyway.

### 1.2 How it is fetched

- One `GET` to a hardcoded HTTPS URL, no user-supplied URLs, no redirects followed to a different host, 10 second timeout.
- Send `If-None-Match` and accept `304`, so a daily check costs nothing.
- Do not trust `Content-Type`, `Content-Length` or any header for correctness. Parse, then verify.
- Treat every failure (DNS, TLS, timeout, non-200, unparseable body) as "no update available", log it, and never surface it as an error dialog on launch.

### 1.3 Not trusting a tampered manifest

TLS alone is not enough here, for one concrete reason: **a captive portal**. Hotel and airport Wi-Fi intercepts the connection and returns its own page with a 200. On a captive portal the app gets HTML where it expected JSON, which fails to parse and is harmless. The dangerous case is a proxy that terminates TLS with a trusted-by-the-device certificate (a corporate MITM box, an installed root CA, or a compromised host), because then TLS succeeds and the bytes are attacker-controlled.

So the order is:

1. Fetch manifest bytes.
2. **Verify the detached signature over those exact bytes** against the embedded public key. Reject on failure, no fallback, no "continue anyway".
3. Parse JSON. Reject unknown `schema` values (that is how you keep the door open for a future format without accepting garbage today).
4. Compare `release_id` and version against what is installed (1.4).
5. Download the artifact to a temp file, streaming.
6. Verify `sha256` against the manifest **and** verify the artifact's own signature.
7. Only then hand it to the installer.

Step 6's second check is not redundant: the artifact signature is what survives if the manifest signing key is ever rotated badly, and it is the only check Tauri's plugin does on its own.

Signing format: minisign (`Ed25519` keys, `.minisig` detached signatures) is the right fit because Tauri's toolchain already produces it and the verifier is ~100 lines in Rust. The tool documents both SLH-DSA and Ed25519 keys; **use Ed25519 explicitly** (`minisign -G -E`), because the newer default key type is not verifiable by older implementations and you want boring here ([minisign docs](https://jedisct1.github.io/minisign/)).

What signing the manifest does and does not buy you:

- It stops a forged manifest from redirecting the app to an attacker's artifact. Without it, the artifact signature still saves you, but only after a full download of whatever the attacker pointed at.
- It does **not** stop an attacker from withholding updates (denial of service). Nothing client-side can.
- It does not need to be a full TUF implementation. TUF ([theupdateframework.io](https://theupdateframework.io/)) solves key compromise and freeze attacks with a roles system; for a one-developer app with a static file it is more machinery than the threat model justifies. The one TUF idea worth stealing is the **key id in the manifest**, so a key can be rotated (1.5).

### 1.4 Downgrade and replay protection

A signed manifest can be replayed: an attacker who captured `manifest-1.2.0.json` can serve it again later, and the signature is still valid. Two cheap defences, both client-side:

- **`release_id` must be greater than the installed `release_id`** (stored at install time), not merely different. Version comparison alone is not enough because semver strings are easy to get wrong; an integer is not.
- **`pub_date` age limit.** Refuse a manifest older than, say, 180 days, and log it. That bounds replay of a very old file, and it is the only thing that catches "the site was restored from a backup".

On Android the platform already refuses a lower `versionCode` (2.6). On Windows nothing does, so the client check is the only one.

### 1.5 Key rotation

Put `key_id` in the manifest, and ship **two** public keys in the binary: the current one and a "next" one. Rotating then means: start signing with the next key, ship a release signed by it, and only later promote it to current. Without this, the day the release key is lost or leaked, every installed copy of Barid is un-updatable and the only fix is a reinstall.

---

## 2. Android

### 2.1 Correcting one premise first

The per-source "install unknown apps" model is **not** Android 14. It dates from **Android 8.0 (API 26)**, which removed the global "Allow unknown sources" switch and replaced it with a per-app permission, and told apps to check `canRequestPackageInstalls()` instead of the old setting ([Android 8.0 behaviour changes](https://developer.android.com/about/versions/oreo/android-8.0-changes)). The settings screen is `Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES`, added in API 26, and it takes an optional `package:` data URI to open the toggle for one specific app ([Settings reference](https://developer.android.com/reference/android/provider/Settings#ACTION_MANAGE_UNKNOWN_APP_SOURCES)).

What is actually new on 14+ and matters here:

- Android 14 refuses to install anything targeting below API 23 ([Android 14 behaviour changes](https://developer.android.com/about/versions/14/behavior-changes-all)). Not a risk for a Compose app, but it is the only install-related change on that page.
- Android 14 added **update ownership** (`SessionParams.setRequestUpdateOwnership`, permission `ENFORCE_UPDATE_OWNERSHIP`), which lets an installer claim a package so that other installers need user action to update it ([SessionParams](https://developer.android.com/reference/android/content/pm/PackageInstaller.SessionParams#setRequestUpdateOwnership(boolean))). Barid does not need it, since nothing else installs Barid.
- The one that will actually bite: **Android developer verification**. From 30 September 2026, installs on certified devices in Brazil, Indonesia, Singapore and Thailand are gated for apps from participating stores, with global rollout in 2027 ([developer verification](https://developer.android.com/developer-verification)). A self-hosted APK is exactly the case this targets. There is a limited-distribution account (up to 50 devices, no ID or fee) and a power-user "advanced flow", both named on that page. This is a release risk, not an updater detail, and it is in section 7.

### 2.2 What the user sees

**First install, from the browser:**

1. Tap the download link. Chrome warns that this type of file can harm the device, then downloads it.
2. Tap the APK. The browser is not an allowed source, so Android blocks with a "for your security" screen and a Settings button.
3. Settings > Install unknown apps > Chrome > Allow from this source.
4. Back in the installer: the system install screen with the app name, icon and the permission list. `REQUEST_INSTALL_PACKAGES` shows up there, labelled by the system, not by him.
5. Play Protect scans the APK as part of installing. Google documents that it "checks apps when you install them", that it "may ask you to send unknown apps to Google", and that it "may prevent an application from being installed that is unverified and uses sensitive device permissions" ([Play Protect](https://support.google.com/googleplay/answer/2812853)). So a second, differently-worded block is possible after the first one.
6. Install > "App installed" > Open.

**Update, from inside the app:**

1. In-app banner: "Version 1.4.0 is available, 6.2 MB".
2. Download runs in the background with progress.
3. "Install" button hands off to the system installer sheet: "Update app?" with the version and permissions.
4. User taps Update, then "App updated" or "Open".

The step people miss: **when Barid installs its own update, the installer is Barid**, so the permission that must be granted is Barid's own "install unknown apps" switch, which is a *different* switch from the browser's. A user who installed from Chrome has not granted Barid anything. The app must check `canRequestPackageInstalls()` and, when false, send the user straight to the per-app toggle with the `package:` URI. That is one extra tap, once, and it is the difference between an update flow that works and one that silently fails for most users.

### 2.3 What the app must declare

- `android.permission.REQUEST_INSTALL_PACKAGES` in the manifest ([permission reference](https://developer.android.com/reference/android/Manifest.permission#REQUEST_INSTALL_PACKAGES)).
- Nothing else. Do **not** request `INSTALL_PACKAGES`; it is a privileged permission a sideloaded app cannot obtain, and requesting it achieves nothing.
- `REQUEST_INSTALL_PACKAGES` is a restricted permission for Play distribution. He is not on Play, so the Play declaration process does not apply.

### 2.4 Applying the update: PackageInstaller session versus ACTION_VIEW

**Use a `PackageInstaller` session.** The `Intent`-based path is the fallback.

| | `PackageInstaller` session | `ACTION_VIEW` with the APK |
| --- | --- | --- |
| What it is | You create a session, stream the APK into it with `openWrite(name, offset, length)`, `fsync`, `close`, then `commit(statusReceiver)` ([Session](https://developer.android.com/reference/android/content/pm/PackageInstaller.Session), [PackageInstaller](https://developer.android.com/reference/android/content/pm/PackageInstaller)) | You hand a `content://` URI to the system installer and it takes over |
| Result reporting | Real callbacks: `STATUS_PENDING_USER_ACTION`, `STATUS_SUCCESS`, `STATUS_FAILURE_ABORTED`, `STATUS_FAILURE_BLOCKED`, `STATUS_FAILURE_INCOMPATIBLE`, `STATUS_FAILURE_INVALID`, `STATUS_FAILURE_STORAGE`, `STATUS_FAILURE_TIMEOUT` | None. You learn the outcome by re-reading `PackageInfo.versionCode` when the app resumes |
| Resume after a broken download | Yes, `openWrite` takes a byte offset, so the app can resume into the session | No. The file has to be complete before the installer sees it |
| Disk cost | One staged copy | A full copy in shared or app storage, then the system's own copy |
| Extra plumbing | A `PendingIntent` status receiver | A `FileProvider` with a read grant, because `file://` URIs have been banned since API 24 |
| How it fails | `SecurityException` if a `openWrite` stream is still open at `commit`; `IllegalArgumentException` if the status receiver is an **immutable** `PendingIntent` and the app targets API 35 or above; `STATUS_FAILURE_ABORTED` when the user backs out of the confirmation | Fails invisibly; the user is left in the system installer with no app-side state |

Two details that cost a day each if you find them late:

- The **mutable `PendingIntent`** requirement on targetSdk 35+ is documented on `commit()`. Building the `PendingIntent` with `FLAG_IMMUTABLE` out of habit produces an immediate `IllegalArgumentException` on new devices only.
- `setSize()` on the session lets the system check free space before committing ([SessionParams](https://developer.android.com/reference/android/content/pm/PackageInstaller.SessionParams#setSize(long))). Use it: it turns "disk full" into a clean pre-flight message instead of `STATUS_FAILURE_STORAGE`.

### 2.5 Signature enforcement, and the day the key is lost

Android will only replace an installed app with an APK signed by the **same certificate**. There is no override, no developer-mode bypass, and no equivalent of Play App Signing holding a copy for him. Practical consequences:

- The keystore is a single point of failure for the product's entire update path. Generate it once, on an offline machine. Keep three copies: one offline encrypted backup, one in a different physical location, one in a password manager as an attachment. Record the signing certificate's SHA-256 fingerprint in the repo README so a build can be verified against it.
- **Rotate deliberately, while you still have the old key.** `apksigner rotate` produces a certificate lineage, and `--rotation-min-sdk-version` controls which platforms use the new key ([apksigner](https://developer.android.com/tools/apksigner)). Rotated keys are used through the v3.1 signing block, which means Android 13+ by default; `--rotation-min-sdk-version 28` extends it down to Android 9. Rotation is a planned operation, not a recovery operation: it requires the old key to sign the handover.
- **If the key is lost, the app cannot be updated again.** Every installed copy will reject every new APK. The only path is a new package name (a different app, users must install fresh and lose app data) or asking users to uninstall and reinstall, which also loses app data. Both are worse than any bug he is trying to fix.

This is the single most consequential item in this document. Everything else is recoverable in a day.

### 2.6 versionCode

- It is a positive integer, and the system uses it "to protect against downgrades by preventing users from installing an APK with a lower `versionCode` than the version currently installed" ([version your app](https://developer.android.com/studio/publish/versioning)). Play's ceiling of 2,100,000,000 does not apply to him, and the manifest field is a 32-bit integer, so he will never reach it.
- **Ship a build with a lower versionCode and the install is simply rejected.** The user stays on the newer, broken build. That is the real cost: the previous build cannot be reinstalled over a newer one. The only fix is a new build with a higher versionCode.
- `versionName` is the only string users see. Never show `versionCode` in the UI, but do log it, because it is the number that decides whether an install is even possible.

### 2.7 Can it update silently?

**No, not on a normal phone.** The `PackageInstaller` documentation is explicit: committing "may require user intervention to complete the installation, unless the caller falls into one of the following categories, in which case the installation will complete automatically: the device owner, the affiliated profile owner" ([PackageInstaller](https://developer.android.com/reference/android/content/pm/PackageInstaller)). `commit()` repeats it: "If the installer is the device owner, the affiliated profile owner, or has received user pre-approval of this session, there will be no user intervention" ([Session.commit](https://developer.android.com/reference/android/content/pm/PackageInstaller.Session#commit(android.content.IntentSender))).

There is one documented path that looks like an exception: `setRequireUserAction(USER_ACTION_NOT_REQUIRED)` combined with the `UPDATE_PACKAGES_WITHOUT_USER_ACTION` permission and a target-SDK floor that rises every release ([setRequireUserAction](https://developer.android.com/reference/android/content/pm/PackageInstaller.SessionParams#setRequireUserAction(int))). I could not confirm that permission's protection level for an ordinary sideloaded app: the reference page does not state it, and third-party lists disagree. **Plan as if it is unavailable**, and treat any silent path as something to test on a real device before relying on it.

Play Core's in-app updates library is not an option: it is a Google Play feature and only works for Play-distributed apps ([in-app updates](https://developer.android.com/guide/playcore/in-app-updates)).

So the honest flow, made as painless as possible:

1. Check on launch, then at most once every 24 hours.
2. Download quietly over unmetered networks (section 4), with a progress indicator the user can ignore.
3. Notify once: "Update ready. Install now / Later." Nothing modal, nothing on first launch after an update, no re-prompt more than once a day.
4. "Install" opens the system sheet. That single tap is unavoidable and should not be dressed up as anything else.
5. "Later" snoozes 24 hours. A `min_supported` security floor is the only thing that escalates to a blocking screen, and it should be rare enough that users do not learn to ignore it.

### 2.8 Rollback

There is no rollback by downgrade (2.6). The real options, in order:

1. **Forward fix.** Ship a corrected build with a higher versionCode, fast. This is the only in-place recovery, so the release process must make a same-day patch release cheap.
2. **Keep the last two APKs published** at their versioned URLs, so support can tell a user "uninstall and install this file" as a last resort, accepting the data loss.
3. **Make the data loss smaller** before you need it: an export path for whatever Barid stores, so a reinstall is inconvenient rather than destructive. This is the only thing that makes option 2 acceptable.

---
## 3. Windows (NSIS, per the decision of 30 Dec)

### 3.1 The one thing in his spec that needs a design change

His requirement is: the installer asks for admin once, adds a Private-profile firewall rule, and if the user declines, the app still installs and falls back to the normal firewall prompt on first transfer.

That behaviour is **not** what Tauri's stock NSIS modes do. The documented modes are ([Tauri Windows installer](https://v2.tauri.app/distribute/windows-installer/)):

- `currentUser` (the default): installs to `%LOCALAPPDATA%`, no admin prompt at all.
- `perMachine`: installs to `Program Files`, requires admin.
- `both`: lets the user choose, and "the installer will require Administrator privileges to execute".

With `perMachine` or `both`, declining UAC aborts the install. There is no installed app to fall back to. So the spec as written maps onto **`currentUser` plus one optional elevated step**, not onto `perMachine`:

1. Installer runs unelevated, installs to `%LOCALAPPDATA%\Programs\Barid`.
2. In `NSIS_HOOK_POSTINSTALL`, it runs one elevated command via `ExecShell "runas"` ([NSIS ExecShell](https://nsis.sourceforge.io/Reference/ExecShell), and `runas` is documented as "Launches an application as Administrator. User Account Control (UAC) will prompt the user for consent" ([ShellExecute](https://learn.microsoft.com/en-us/windows/win32/api/shellapi/nf-shellapi-shellexecutea))). That command adds the firewall rule.
3. If the user declines that UAC prompt, the shell call fails, the hook ignores the failure, and the install completes. First transfer then hits the normal Windows firewall dialog, exactly as specified.

This is also the better design for updates, because of 3.2. It costs one thing: the app lives in `%LOCALAPPDATA%`, not `Program Files`. For a one-developer file-sharing app that is fine, and it is where Velopack and most modern Electron/Tauri apps install anyway.

The firewall rule itself:

```
New-NetFirewallRule -DisplayName "Barid" -Direction Inbound -Program "$INSTDIR\barid.exe" -Profile Private -Action Allow
```

`-Program`, `-Direction`, `-Profile` and `-Action` are all documented parameters ([New-NetFirewallRule](https://learn.microsoft.com/en-us/powershell/module/netsecurity/new-netfirewallrule)), and the same rule can be written with `netsh advfirewall firewall add rule` if he prefers the older tool ([netsh advfirewall](https://learn.microsoft.com/en-us/windows-server/administration/windows-commands/netsh-advfirewall)). Scope it to the program path and the Private profile: a port-based rule for an app that can pick its own port is worse, and a Public-profile rule is a needless hole on café Wi-Fi.

Because the install path does not change between versions, the rule survives updates. The installer should check for it and skip re-adding, rather than stacking duplicate rules on every update. Remove it in `NSIS_HOOK_POSTUNINSTALL`.

### 3.2 What the install method costs the updater

Under `currentUser`, updates need no elevation at all, which unlocks Tauri's `quiet` install mode: "There will be no progress feedback to the user. With this mode the installer cannot request admin privileges by itself so it only works in user-wide installations or when your app itself already runs with admin privileges" ([updater docs](https://v2.tauri.app/plugin/updater/)). Read that line carefully: **`quiet` is only safe because the install is per-user.** A `perMachine` install would force `passive` (a progress window plus a UAC prompt on every single update) or `basicUi`.

So the choice in 3.1 buys a silent, unattended update on Windows. That is worth more than `Program Files`.

If he later wants `perMachine`, the updater's `installMode` is a build-time constant in `tauri.conf.json`, so it means shipping a different build, not a runtime decision.

### 3.3 Replacing a running executable

A running `.exe` can be renamed but not unlinked, which is the whole reason this problem exists: "when an executable launches it can be renamed, but it cannot be unlinked" ([self-replace](https://docs.rs/self-replace/latest/self_replace/)). Three real mechanisms, and one recommendation:

**1. Installer-driven (recommended).** The app downloads `barid-1.4.0-setup.exe`, verifies it, launches it, and exits. The installer replaces the files and restarts the app. This is what `tauri-plugin-updater` does: the docs state that the NSIS `-setup.exe` is produced by the normal build and "will be re-used by the updater" ([updater docs](https://v2.tauri.app/plugin/updater/)). The installer is the helper process. Nothing extra to build, and the install stays defined in exactly one place: the NSIS script that also owns the firewall rule, the uninstaller and the Add/Remove entry.

Requirements for this to be reliable:

- The app must close before the installer writes. Have the app exit immediately after spawning the installer, and have the installer detect a still-running `barid.exe` and offer to close it rather than writing over a live image.
- The installer must be safe to run twice. NSIS overwrites in place, so a half-finished install followed by a re-run should converge to a good state. Test that: kill the installer mid-copy, then re-run it.
- Relaunch after install, not before. The Tauri updater's API has the app call `restart()` after `download_and_install` returns.

**2. A dedicated helper process.** A small `barid-updater.exe` that waits for the main process to exit, renames the old exe aside, moves the new one in, restarts, then deletes the leftover. `self-replace` implements exactly this pattern (rename aside, copy itself, reopen the copy with `FILE_FLAG_DELETE_ON_CLOSE`, spawn it, wait for the parent to quit). It works, and it is what you would build if you had no installer. With an NSIS installer it is a second, weaker definition of "installed", and two update paths means two ways to end up with a broken install. Do not build it.

**3. Rename or replace on reboot.** `MoveFileEx` with `MOVEFILE_DELAY_UNTIL_REBOOT` stores the operation in `HKLM\SYSTEM\CurrentControlSet\Control\Session Manager\PendingFileRenameOperations` and performs it "immediately after AUTOCHK is executed, but before creating any paging files" ([MoveFileEx](https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-movefileexa)). It requires admin, and it only happens at the next boot, so the user's "update" silently becomes "update after you reboot". NSIS has the same facility: `Delete /REBOOTOK` and `Rename /REBOOTOK` defer the operation to reboot and set the reboot flag ([Delete](https://nsis.sourceforge.io/Reference/Delete), [Rename](https://nsis.sourceforge.io/Reference/Rename)). This is the fallback for a file that is still locked, not the primary path: an update that requires a reboot for a file-sharing utility is a bad update.

Worth knowing: Windows has a purpose-built API for the general problem, the **Restart Manager**, which lets an installer ask which processes hold a file and shut them down gracefully ([Restart Manager](https://learn.microsoft.com/en-us/windows/win32/rstmgr/restart-manager-portal)). NSIS does not use it by default and wiring it in means writing a plugin. For a single-app installer that already tells the user to close Barid, it is not worth it.

### 3.4 Library: what to use

| Option | What it gives you | What it costs |
| --- | --- | --- |
| **`tauri-plugin-updater`** | Static JSON manifest on his own site, minisign signature verification that "cannot be disabled", reuses the NSIS setup.exe, `installMode` passive/basicUi/quiet, download progress events, Rust and JS APIs ([docs](https://v2.tauri.app/plugin/updater/)) | Full installer download every time, no delta updates. JSON schema is fixed by the plugin. |
| **Velopack** | Complete install and update framework: `Setup.exe`, full and **delta** `.nupkg` packages, `releases.json` on any static host, official Rust crate, `UpdateManager` with check/download/apply ([intro](https://docs.velopack.io/), [Rust quick start](https://docs.velopack.io/getting-started/rust), [packaging](https://docs.velopack.io/packaging/overview)) | Replaces his NSIS pipeline and install layout with its own; the `vpk` packaging CLI requires the .NET SDK 8 installed at build time; a much bigger commitment than one app needs. |
| **`self_update` crate** | Updaters for Rust executables from GitHub/GitLab/Gitea/Gitee/S3 or a static "manifest" backend, with SHA-256 checksum verification and zipsign signature verification ([docs](https://docs.rs/self_update/latest/self_update/)) | It replaces **a single executable**. It does not run an installer, so no firewall rule, no uninstaller, no registry entry, no sidecar files. Wrong shape for an NSIS install. |
| Hand-rolled | Full control | Every failure mode in section 4 becomes his bug. |

**Recommendation: `tauri-plugin-updater` plus his existing NSIS installer, with `installMode: "quiet"`.** It is the smallest thing that is already written, it matches the Tauri pipeline he already has, and it verifies signatures by default. Velopack is the right answer only if delta updates become a real problem (a 12 MB full download per update, on a utility people install once, is not a problem yet).

Two things Tauri's updater does not do, which the plan has to add:

- It signs the **artifact**, not the JSON. If he wants the manifest itself signed (1.3), that is a small wrapper: fetch `manifest.json` and `manifest.json.sig`, verify, then hand the parsed result to the plugin's builder API rather than to the endpoint fetcher.
- Its version comparison refuses anything that is not newer. The docs note that a dynamic server can override the comparison, which is how a forced rollback would be done. With a static JSON, rollback means re-releasing (3.6).

### 3.5 Verifying the Windows download

Three checks, in this order:

1. **Signature over the artifact** (minisign, key baked into the binary). Mandatory, and Tauri enforces it.
2. **SHA-256** from the signed manifest, computed while streaming to a temp file. Catches a truncated download that happens to be signed-valid (it will not be, but the check is free) and catches a manifest/artifact mismatch from a bad release.
3. **Authenticode signature on the setup.exe**, verified with `SignTool verify` before running it ([SignTool](https://learn.microsoft.com/en-us/windows/win32/seccrypto/signtool)). This is what makes Windows itself show a publisher name in the UAC prompt and what SmartScreen uses for reputation. Sign the installer with `signtool sign /fd SHA256 /tr <timestamp-url> /td SHA256`. Without a timestamp, the signature expires with the certificate and old installers start warning.

Note the asymmetry: Authenticode is a *reputation* mechanism, not a security boundary you control. A newly issued certificate has no reputation, so early users will see a SmartScreen warning regardless. The only fix is downloads over time. Do not let that push him into an EV certificate he does not need.

### 3.6 Rollback on Windows

Unlike Android, Windows will happily install an older build, so a rollback is technically possible. Two ways, and he needs both:

1. **Re-release the old code under a new, higher version number.** Works with the static manifest and the updater's version comparison, and it is the only rollback that reaches users automatically.
2. **A manual "previous version" link** on the download page and in the app's update log screen, pointing at the previous setup.exe. This is the escape hatch when the new build will not start at all and the updater therefore cannot run.

Keep the last two installers online for this, at their versioned URLs.

---

## 4. Failure modes

| Failure | Android | Windows |
| --- | --- | --- |
| Partial download | `openWrite` with a byte offset resumes into the same session. If the session was abandoned, start a new one. Never commit a partial stream. | Download to `%TEMP%\barid-update.exe.part`, hash while streaming, rename on success. Never run a partial file. |
| Connection lost mid-download | Same as above. Retry with backoff, three attempts, then "check again later" silently. | Same. `tauri-plugin-updater` surfaces download progress callbacks, so a stall is detectable. |
| Connection lost mid-install | The session is committed or it is not. If the device reboots mid-install, re-commit; the docs state the session may be committed again after a reboot ([commit](https://developer.android.com/reference/android/content/pm/PackageInstaller.Session#commit(android.content.IntentSender))). | The installer is mid-copy and the install is now broken. This is the ugliest case: the app must be re-runnable, and the site must still serve the same version. Mitigation: the app writes an "update in progress" marker before launching the installer (section 6). |
| Mobile data | Check `NetworkCapabilities` for `NET_CAPABILITY_NOT_METERED` before auto-downloading. If metered, ask, and show the size. Never auto-download 6 MB on a metered connection without a setting. | Not applicable; a desktop is assumed unmetered, but do not download an update while the user is on a tethered connection if it is detectable. |
| Disk full | `setSize()` on the session makes the system check before committing, and a failure surfaces as `STATUS_FAILURE_STORAGE` instead of a corrupt install. | Check free space in `%TEMP%` and in the install directory before downloading; fail with "needs 40 MB free" rather than a mid-copy error. |
| Installs but will not start | Android has no automatic rollback. Detect it: a "started" flag written on first successful launch, cleared on update. If the app starts twice and never reaches "started", show a recovery screen with a link to the previous APK and an export path. | Same marker. Plus: the updater must not run before the app is known healthy, so a crash loop does not silently install the next broken build on top. |
| UAC declined | n/a | `ExecShell "runas"` fails, the hook continues, the install succeeds without the firewall rule. For an update launched by the updater, the installer process exits non-zero; treat `1223` (`ERROR_CANCELLED`) as "user declined", not as an error ([system error codes](https://learn.microsoft.com/en-us/windows/win32/debug/system-error-codes--1000-1299-)). |
| Manifest unreachable or unsigned | No update. Log it. Never show a dialog on launch. | Same. |
| Manifest signature fails | Treat as an attack or a broken deploy: no update, log loudly, and surface it in the update screen with the hash of what was received. | Same. |

Two rules that keep most of this from becoming support tickets:

- **Nothing is installed that was not verified.** No "install anyway" button, anywhere, for any reason.
- **An update never removes the ability to get back.** On Android that means the previous APK stays published and the data is exportable. On Windows it means the previous installer stays published.

---

## 5. Diagnostics for a user with no console

The user's only diagnostic surface is the app. Design it now, not after the first bad release.

**An "Update" screen inside the app** showing:

- Installed version and versionCode.
- Last check: time, result, manifest URL.
- Last attempt: each step with a timestamp and an outcome (fetched, signature verified, hash verified, downloaded 6.2/6.2 MB, installer launched, install result).
- The exact error, in plain language, plus the raw code for support: for Android, the `PackageInstaller` status constant; for Windows, the installer exit code.
- A "Copy diagnostics" button that puts all of it on the clipboard as text.

**A log file:**

- Windows: `%LOCALAPPDATA%\Barid\logs\updater.log`. Not next to the exe: under a `currentUser` install that would be writable, but a future `perMachine` install would not be.
- Android: the app's cache directory, plus the same content in the screen above.

**An update marker** written before the installer runs and cleared after the app starts successfully. On next launch, a still-set marker means "the last update did not finish", which is the one message that turns "it broke" into "it broke during the 1.4.0 update, here is the log".

**What to log even when everything works:** manifest URL, manifest bytes' hash, artifact hash, signature result, install start and end. That is what makes a report from a user in another country actionable without a remote-debugging session.

---

## 6. Release pipeline

One script, one command, no manual steps. It should:

1. Read the version from one place.
2. Build the APK, signed with the release keystore.
3. Build the NSIS installer, signed with Authenticode (with a timestamp).
4. Compute SHA-256 for both.
5. Write `manifest.json` with an incremented `release_id` and the new `pub_date`.
6. Sign `manifest.json` with the release key, producing `manifest.json.sig`.
7. Upload artifacts, then the manifest, then the signature, in that order.

Order matters: upload the artifact before the manifest that points at it, so there is never a window where the manifest advertises a 404. And never overwrite a published artifact URL: a user mid-download gets a file whose hash no longer matches.

Keep a `releases/` directory with the last N artifacts, and a `stable` and `beta` channel as two separate manifest files. A static manifest cannot do percentage rollouts, so channels are the only staged-rollout mechanism he gets, and they are enough for one app: publish to `beta`, run it for a week, then point `stable` at the same artifact.

---

## 7. Decisions still needed from you

Each of these changes the plan, so each needs an answer before code. My recommendation is first in each line.

1. **Per-user install (recommended) or `Program Files`?** Per-user gives silent updates with no UAC ever, and the firewall rule becomes one optional elevated step at install time. `perMachine` gives a UAC prompt on every update. Your stated spec ("decline admin, still installs") only works per-user.
2. **`tauri-plugin-updater` (recommended) or Velopack?** Tauri's plugin fits the pipeline you already have; Velopack adds delta updates but replaces your installer and needs .NET at build time.
3. **Sign the manifest itself, or rely on the artifact signature only?** Recommended: sign it. It costs one file and one verification call, and it stops a tampered manifest from pointing the app at a large download.
4. **Android prompt policy:** auto-download on unmetered plus one notification (recommended), or check-on-launch only with a manual download?
5. **Android developer verification:** register the app, take a limited-distribution account (50 devices), or rely on the power-user flow? This is the one item that can stop sideloading entirely for users in the rollout regions, and it is not an updater problem.
6. **Windows rollback:** re-release old code under a higher version (recommended, automatic) plus a manual previous-version link, or only the manual link?

---

## 8. What I could not confirm

- **`UPDATE_PACKAGES_WITHOUT_USER_ACTION` protection level.** The permission reference describes what it does but does not state its protection level, and third-party lists disagree. I planned as if a normal sideloaded app cannot obtain it, which is consistent with the `PackageInstaller` class documentation. If it turns out to be obtainable, silent self-updates on Android may be possible on recent versions; test before relying on it.
- **The exact failure when the user has not allowed Barid to install unknown apps.** Check `canRequestPackageInstalls()` first rather than learning which exception or status code the platform returns.
- **Tauri's NSIS template behaviour when Barid is already running.** I did not verify the template's contents. The plan tells you to close the app before launching the installer and to make the installer re-runnable, which is correct either way.
- **Velopack's install layout and whether it can adopt an existing NSIS install.** I verified its packaging outputs and Rust support, not its migration path from a hand-rolled NSIS install.
- **The developer-verification date for Egypt.** The published timeline names Brazil, Indonesia, Singapore and Thailand from 30 September 2026, with global rollout in 2027. Nothing region-specific for Egypt is published yet.
- **Play Protect's behaviour on this specific APK.** Google documents that it may block unverified apps using sensitive permissions, but whether it does depends on scanning results you cannot see in advance.

---

## Sources

Android:
- [Manifest.permission](https://developer.android.com/reference/android/Manifest.permission) (`REQUEST_INSTALL_PACKAGES`, `UPDATE_PACKAGES_WITHOUT_USER_ACTION`)
- [PackageInstaller](https://developer.android.com/reference/android/content/pm/PackageInstaller), [Session](https://developer.android.com/reference/android/content/pm/PackageInstaller.Session), [SessionParams](https://developer.android.com/reference/android/content/pm/PackageInstaller.SessionParams)
- [Android 8.0 behaviour changes](https://developer.android.com/about/versions/oreo/android-8.0-changes) (per-source install permission, `canRequestPackageInstalls`)
- [Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES](https://developer.android.com/reference/android/provider/Settings#ACTION_MANAGE_UNKNOWN_APP_SOURCES)
- [Android 14 behaviour changes](https://developer.android.com/about/versions/14/behavior-changes-all)
- [Version your app](https://developer.android.com/studio/publish/versioning), [apksigner](https://developer.android.com/tools/apksigner)
- [Android developer verification](https://developer.android.com/developer-verification)
- [In-app updates (Play Core)](https://developer.android.com/guide/playcore/in-app-updates)
- [Play Protect](https://support.google.com/googleplay/answer/2812853)

Windows:
- [Tauri: Windows installer](https://v2.tauri.app/distribute/windows-installer/) (NSIS modes, hooks)
- [Tauri: Updater plugin](https://v2.tauri.app/plugin/updater/) (signatures, `installMode`, static JSON)
- [NSIS: Delete](https://nsis.sourceforge.io/Reference/Delete), [Rename](https://nsis.sourceforge.io/Reference/Rename), [ExecShell](https://nsis.sourceforge.io/Reference/ExecShell), [command line usage](https://nsis.sourceforge.io/Docs/Chapter3.html)
- [MoveFileEx](https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-movefileexa) (`MOVEFILE_DELAY_UNTIL_REBOOT`)
- [Restart Manager](https://learn.microsoft.com/en-us/windows/win32/rstmgr/restart-manager-portal)
- [ShellExecute](https://learn.microsoft.com/en-us/windows/win32/api/shellapi/nf-shellapi-shellexecutea) (`runas`)
- [New-NetFirewallRule](https://learn.microsoft.com/en-us/powershell/module/netsecurity/new-netfirewallrule), [netsh advfirewall](https://learn.microsoft.com/en-us/windows-server/administration/windows-commands/netsh-advfirewall)
- [SignTool](https://learn.microsoft.com/en-us/windows/win32/seccrypto/signtool)
- [System error codes 1000-1299](https://learn.microsoft.com/en-us/windows/win32/debug/system-error-codes--1000-1299-) (`ERROR_CANCELLED` 1223)

Libraries:
- [`self-replace`](https://docs.rs/self-replace/latest/self_replace/), [`self_update`](https://docs.rs/self_update/latest/self_update/)
- [Velopack](https://docs.velopack.io/), [Velopack Rust](https://docs.velopack.io/getting-started/rust), [Velopack packaging](https://docs.velopack.io/packaging/overview)
- [minisign](https://jedisct1.github.io/minisign/)
