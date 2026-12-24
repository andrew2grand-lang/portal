# Releasing Ithmo

A release is a git tag `vX.Y.Z` (semantic versions). The tag starts `.github/workflows/release.yml`, which builds both apps, signs the update packages, and publishes everything to the public repo **[andrew2grand-lang/ithmo-releases](https://github.com/andrew2grand-lang/ithmo-releases)**. Installed apps read `latest.json` from there (`releases/latest/download/latest.json`) every 4 hours and 10 seconds after they start.

The releases repo holds only release files, `beta.json` and a README, so installed apps never need a token. (`seamdrop-releases` is frozen: SeamDrop's last releases stay there; nothing new goes up.)

## Steps

1. **Pick the version.** Patch (`0.3.1`) for fixes, minor (`0.4.0`) for new features. The protocol version (`PROTOCOL_VERSION` in `crates/portal-core/src/consts.rs`) is separate: bump it only when old and new apps can no longer talk, and say so in the notes ("Update both computers").
2. **Set it everywhere** (Cargo, Tauri, npm, the lockfiles):
   ```bash
   node scripts/version.mjs 0.4.0
   ```
3. **Write the notes** in `CHANGELOG.md` under `## 0.4.0`: two or three short lines in plain words. They're shown in the app's update notice ("What's new: …") and on the release page.
4. **Commit and tag:**
   ```bash
   git commit -am "Release 0.4.0"
   git tag v0.4.0
   git push && git push origin v0.4.0
   ```
5. **Wait for the release run** (Actions → release, about 15 minutes). It checks the tag matches the version and the notes exist, builds macOS (universal) and Windows, and signs the update packages with the updater key.
6. **Publishing:**
   - With the `RELEASES_TOKEN` secret (see "Needs the owner" in `docs/PROGRESS.md`), the run publishes by itself.
   - Without it, the run ends with "Built and signed, not published". From a Mac with the GitHub CLI logged in:
     ```bash
     npm run release:publish -- v0.4.0
     ```
     It downloads that run's files, writes `latest.json`, creates the release in ithmo-releases, and checks that `latest.json` now says 0.4.0.
7. **Check it:** open the release page; the notes end with the files' SHA-256 checksums and the update key's fingerprint (also in `SHA256SUMS.txt`). The files are `Ithmo_0.4.0_universal.dmg` and `Ithmo_0.4.0_x64-setup.exe` (for people), the `.app.tar.gz`, `.sig` and `latest.json` (for the updater). An installed older Ithmo shows "Ithmo 0.4.0 is ready" within 4 hours, or at once with Settings → About → Check for updates.

## Test builds (betas)

A tag `vX.Y.Z-beta.N` (say `v0.5.0-beta.1`) is a test build. The steps are the same (`node scripts/version.mjs 0.5.0-beta.1`, notes under `## 0.5.0-beta.1`, tag, push, wait for the run, publish), but publishing differs:

- The release goes up as a GitHub **pre-release**, never marked latest, with `beta.json` instead of `latest.json`.
- `beta.json` on the releases repo's `main` branch is replaced: that file's address is the **beta feed**, compiled into the app (`BETA_FEED` in `src-tauri/src/updates.rs`, `https://raw.githubusercontent.com/andrew2grand-lang/ithmo-releases/main/beta.json`). GitHub may serve the old file for a few minutes.
- The **stable feed** (`releases/latest/download/latest.json`) ignores pre-releases. The script checks it says the same before and after, and stops with an error if not.

In the app, a test build checks both feeds and takes the higher version, so a beta user still gets the stable release when it comes (0.5.0 is above 0.5.0-beta.2). Since 0.6.0-beta.4 **there is no "Get test builds" switch**: every release is a beta, and the owner found it pointless ("why would anyone want to get 'test builds' from the updates tab. that just increases chance for error"). The core turns it on at every start of a build whose version contains `-beta` (`Node::new`, tested in `crates/portal-core/tests/test_builds.rs`), including an install that had it switched off, and a stable build keeps whatever was saved. Updates are at the top of **Settings → General**. The updater only ever offers a version above the running one, so a beta user stays on the beta until a stable release passes it.

**At the first public (stable) release** (not built yet): the saved switch is gone entirely, and a stable build checks only the stable feed. How testers then get test builds is a decision for then (a separate download of the beta, or a hidden way to switch to the beta feed); until it is made, a stable install has no way to get betas.

**Version numbers in the installers.** macOS takes the version as it is (`CFBundleShortVersionString` 0.5.0-beta.1). Windows needs numbers in the installer's file version, so the bundler gives the NSIS installer `VIProductVersion` 0.5.0.0 (it drops the `-beta.1`), while its product version and the name stay `0.5.0-beta.1`. MSI would refuse a pre-release version; we don't build MSI.

## What the release run needs

| Secret (the `portal` repo) | What it is |
|---|---|
| `TAURI_SIGNING_PRIVATE_KEY` | The updater's private key (minisign, made with `tauri signer generate`). Its public key is in `src-tauri/tauri.conf.json` → `plugins.updater.pubkey`. |
| `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | Its password. |
| `RELEASES_TOKEN` | A fine-grained token that can write to ithmo-releases only (Needs the owner). Optional: without it, publish from a Mac as above. |
| Apple / Windows signing secrets | Optional, for signed apps: `docs/SIGNING.md`. |

**If the updater's private key is lost, installed apps can't be updated any more**: they only accept packages signed with it. People would have to download and install a new version by hand. Keep the backup (Needs the owner).

## How updates behave in the app

- Checks quietly 10 s after starting and every 4 hours. Nothing appears unless there's an update.
- **The feed says which macOS the update needs** (`"needs": { "macos": "14.0" }`, written by `scripts/feed.mjs` from `bundle.macOS.minimumSystemVersion` in `src-tauri/tauri.conf.json`; to change it, change it there). An older Mac reads "Ithmo 0.7.0 is out. This update needs macOS 14." in Settings, and nothing is downloaded; if another feed has a lower version that runs there, that one is offered. Copies up to 0.6.0-beta.4 don't know the line and take whatever is newer; nothing in the feed can tell an old Mac from a new one for them.
- **Install updates automatically** (Settings → About, on by default): downloads and verifies in the background, then shows "Ithmo 0.4.0 is ready. What's new: …" with **Restart Ithmo to update** and **Later**. Off: it shows "is available" with **Update and restart Ithmo**.
- Never restarts by itself, and never during a transfer: after **Restart Ithmo to update** is pressed during one, it says "Ithmo restarts to update when the transfer finishes" and does so when it ends. A paused transfer doesn't block the restart: it continues after it.
- The signature is checked before anything is installed; the signed version must match the announced one (`requireSignedVersion`). Failures say what happened in plain words ("Couldn't reach the update server…", "The update didn't download correctly, so it was thrown away. Nothing on this computer changed…") with **Try again** and **OK**, and the current version keeps running.
- Windows installs per machine, so each update shows the administrator prompt (the installer runs in passive mode: a progress bar, no questions).
- Support: starting the app with `--update-now` checks and installs at once (as if Restart Ithmo to update was pressed).

## Local builds

A local build doesn't need the key: build without the update package, as CLAUDE.md says:

```bash
npx tauri build --config '{"bundle":{"createUpdaterArtifacts":false}}'
```

Signed update packages come only from the release run, with the GitHub secrets.

## Rotating the update key

Installed apps accept only updates signed with the key whose public half is in *their own* `src-tauri/tauri.conf.json` (`plugins.updater.pubkey`). So a new key takes two releases: the first is signed with the old key and carries the new public key; every one after is signed with the new key. **The rule, checked by `npm run release:publish` before anything goes up:** a release is signed with the key the version before it trusts (it reads that version's config from git, so the publish job fetches every tag). It stops with an error if the signing secrets were switched one release too early, or not switched after. Key ids are printed the way minisign prints them; they're public.

**The rotation in progress (decided 2026-12-01, decisions 415–418):**

| | Key id | Where |
|---|---|---|
| Old | `E63DFE9684E80FCB` | Retired: `~/.tauri/retired/seamdrop-updater.key` since 2026-12-18 (its password isn't on this Mac; PROGRESS, Needs the owner 7); no longer in the GitHub secrets. Signed 0.5.0-beta.2, 0.6.0-beta.1 and 0.6.0-beta.2, its last |
| New | `DB69BAFD0114E17E` | `~/.tauri/ithmo-updater.key`, `.key.pub` and `ithmo-updater.password` (all 0600), made with `tauri signer generate` and a 64-character random password. Its public key is in `tauri.conf.json` from commit "Rotate the update key, step 1"; `scripts/updater-key.test.ts` fails if the app trusts any other key. In the GitHub secrets since 2026-12-18; signs 0.6.0-beta.3 on |

1. ✅ Make the new pair and put its public key in the app (no release just for this).
2. ✅ **The next beta** (0.6.0-beta.2, published 2026-12-05; the Air and the PC run it) is released as usual, **with the secrets unchanged**: it's signed with `E63DFE9684E80FCB`, which 0.6.0-beta.1 trusts, so it arrives as a normal update. `release:publish` says "trusts a new update key, DB69BAFD0114E17E: once it is published, switch the signing secrets", and its notes say so too.
3. ✅ **Only after that beta is published**, switch the secrets and retire the old key (never delete it). Done by the owner on 2026-12-18, before 0.6.0-beta.3: 0.6.0-beta.2 trusts only `DB69BAFD0114E17E`, so a beta.3 signed with the old key would have been turned away. Name the repo (`-R`): this clone also has the `archive` remote, so `gh` can't tell which repo is meant:
   ```bash
   gh secret set -R andrew2grand-lang/portal TAURI_SIGNING_PRIVATE_KEY < ~/.tauri/ithmo-updater.key
   gh secret set -R andrew2grand-lang/portal TAURI_SIGNING_PRIVATE_KEY_PASSWORD < ~/.tauri/ithmo-updater.password
   gh secret list -R andrew2grand-lang/portal     # both show today's date
   mkdir -p ~/.tauri/retired && chmod 700 ~/.tauri/retired
   mv ~/.tauri/seamdrop-updater.key ~/.tauri/seamdrop-updater.key.pub ~/.tauri/retired/
   ```
   (`gh secret set` reads the value from the file; nothing is printed. `~/.tauri/retired-2026-11-24/` holds the key before `E63DFE9684E80FCB`; leave it as it is.)
4. The release after that (0.6.0-beta.3) is signed with `DB69BAFD0114E17E`; `release:publish` checks it.

**Keeping a copy in a password manager.** These copy a file without showing it, marked private (`org.nspasteboard.ConcealedType`), so clipboard-history apps and Ithmo's clipboard sync leave it alone. Paste each into its own field, then clear the clipboard:

```bash
copy_private() { osascript -l JavaScript -e 'function run(argv) { ObjC.import("AppKit"); const s = $.NSString.stringWithContentsOfFileEncodingError($(argv[0]), $.NSUTF8StringEncoding, null); const pb = $.NSPasteboard.generalPasteboard; pb.clearContents; pb.setStringForType(s, $.NSPasteboardTypeString); pb.setStringForType($(""), "org.nspasteboard.ConcealedType"); return "copied, marked private" }' "$1"; }
copy_private ~/.tauri/ithmo-updater.password   # paste into the entry's password field
copy_private ~/.tauri/ithmo-updater.key        # paste into a secure note in the same entry
copy_private ~/.tauri/ithmo-updater.key.pub    # public; paste into the note too
pbcopy < /dev/null                             # clear the clipboard
```

Name the entry with the key id, `Ithmo update key DB69BAFD0114E17E`. Losing the key and the password means installed apps can't be updated any more.
