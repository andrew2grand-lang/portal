# Mission 07: Ithmo, ready

**Product:** Ithmo (free app), formerly SeamDrop
**Owner:** the owner
**Goal:** turn today's app into **Ithmo, complete and ready**. That means:
- the new look, finished (the restyle plus round 2);
- the new name and icons;
- the agreed final tool set: cuts, quieter defaults, a slimmer Shelf, Pause, History, right-click "Send with Ithmo";
- everything that worked before still working;
- 0.6.0-beta.1 published, so all three of the owner's computers run it.

After this mission the owner runs a full real-hardware test round, then further passes.

Read this whole file before doing anything. Work in the existing repo.

This file came in `mission-07-pack.zip` with `boards/`, the round-2 boards 09–11 (HTML for exact values, PNG for the look). Boards 01–08 are already in `docs/design/restyle/` on the `restyle` branch.

Items marked **(our addition)** weren't asked for by the owner. They're our answer to something he said, so he may change them.

---

## 0. How to work

1. **Start from the `restyle` branch.** It holds the approved look (decisions up to 367 and its screenshots). Copy `boards/` into `docs/design/restyle/`.
   - Work on `restyle`, and **merge it into `main` at CI milestone 1** (§11), once the rename and the round-2 look are in and the tests pass. From then on, work on `main`.
   - Keep `design-pass` (never merged) and the tag `look-seamdrop-0.5`, as `CLAUDE.md` says.
2. **Skills first.** List every skill you have. Load and use all that are relevant: Rust, Tauri, frontend/UI design, motion, accessibility, UX writing, macOS and Windows platform integration, security, planning, test-driven development, systematic debugging, verification, code review. List them at the top of `docs/PROGRESS.md`.
3. **Work autonomously. Don't ask questions.** Decide, record the decision in `docs/DECISIONS.md` with a one-line reason, and keep going. Anything only the owner can do goes under "Needs the owner" in `docs/PROGRESS.md`, with exact steps.
4. **Plan, then build.** Write the plan in `docs/PLAN-07.md`, then start.
5. **Keep what works working.** Every existing test must still pass. That includes:
   - the Rust suites, the UI tests, the UI ↔ Rust contract test, the end-to-end smoke test, and the overlap check;
   - discovery, typed-code pairing, resume after a drop, the queue, quit vs crash vs drop, clipboard sync, private markers, the Shelf's sharing rules and encryption, received-file options, and the updater.

   Change a test only when this brief changes the behaviour it checks, and say which test and why.
6. **Bugs: cause first.** For any bug, write down the cause you actually found (file and line) before fixing it, and add a test that fails before the fix.
7. **Honest reports.** Label every result as one of:
   - "CI on real macOS/Windows"
   - "loopback between processes"
   - "this Mac only"
   - "untested on real hardware"
8. **Speed rules.**
   - Look work happens live in `npm run tauri dev` and the browser mock (`/?mock=…`).
   - While building, run only the tests for what you touched. Run the full suites at the end of each step of §11.
   - Push at the end of each step, but **don't wait for CI between steps**. Check CI only at the three milestones in §11.
   - The repo is public, so Actions minutes are free; still, no heavy suites on every push.
   - Don't throttle builds or cap CPU. Record how long each step took.
   - **Time limit for the should-haves:** if the mission has run more than about 6 hours when you reach §11 step 7, skip what's left of it and list it.
9. **Screenshots are the proof for the look.** For every screen you change, save PNGs at the default size (552 × 780) and the minimum size, Mac and Windows, in `docs/screens/m07/`. Compare them with the boards yourself before you call a screen done.

### Decisions already made (by the owner)
- **The name is Ithmo** (lower-case "ithmo" in the logo; "Ithmo" in sentences). Trademark searches in the UK, EU and US found nothing. The domains aren't registered yet, so **no build links to any website or email address** (§1.6).
- **No migration from SeamDrop.** Ithmo starts fresh with a new identifier and a new data folder. The owner re-pairs his computers once.
- **The look is the restyle:**
  - Portal's structure: the device header, the Send · Clipboard · Shelf switch, one raised card, keycap buttons, the Details bar;
  - on the original fresh white theme;
  - **light only, no yellow, no LED dots on keys**;
  - the blue/orange glow only as a main key's backlight.
  - Every new screen in this mission follows it.
- **Keep the thinking orb** (`thinking-orbs`, MIT, decision 77) in the progress ring.
- **The receiving window-edge light runs clockwise, like sending.**
- **No banners for expected behaviour** (§4.6).
- **Spend nothing.** Betas only, never a stable release. Never put any API key in the app or repo.

### Earlier decisions this mission changes
Find every decision in `docs/DECISIONS.md` this mission supersedes (the rename, device pictures, mini mode, the Shelf's names and Share buttons, the private-copy notice, incoming defaults, Pause, Settings structure, and anything else you touch). Add one row per change saying which decision it replaces and how.

---

## 1. Rename: SeamDrop → Ithmo

Today about 120 files mention SeamDrop. Rename everything a person or the system sees. Leave internal crate and module names (`portal-core`, `portal-sys`, the `portal` repo) alone unless renaming is free; record what you left and why.

### 1.1 Identity
- `productName` and `mainBinaryName`: **Ithmo**. `identifier`: **`com.ithmo.desktop`**, in `tauri.conf.json` and the per-OS configs, plus `BUNDLE_ID` in `consts.rs`.
- The build-time name variable (`SEAMDROP_APP_NAME`): rename it, keeping one source of truth (`build.rs`).
- Version: **0.6.0-beta.1** at the end.

### 1.2 Network and files
- DNS-SD service: `_ithmo._tcp.local.`, including macOS `NSBonjourServices`. Host prefix `ithmo-`. Staging folder `.ithmo-incoming`. Log file, Shelf file, temp files: all `ithmo`.
- **Keep the ALPN (`portal/1`) and the other protocol ids.** `consts.rs` says they're deliberately independent of the product name.
- **Protocol version:** bump `PROTOCOL_VERSION` once for every wire change in this mission (Pause, §4.4). Do it before any build reaches the owner's machines, and only when every new message is final. With no migration, the bump costs nothing.
- **The legacy migrations:** `LEGACY_BUNDLE_ID` (`com.project1000.portal`) and `LEGACY_INCOMING_DIR` must **not** import Portal-era settings into Ithmo. Remove the Portal migration (only the owner's machines ever ran Portal) and record it. Don't add a SeamDrop migration.

### 1.3 System integration
Rename all of these and check each one by hand on this Mac:
- the macOS bundle, menu names, About, login item, and the Local Network permission text;
- the Windows NSIS installer, Start menu entry, uninstaller, autostart registry value, AppUserModelID and notification sender name;
- the tray tooltip and the window title bar.

### 1.4 Text
Rename every UI string, Help section, notification, error, README section and the CHANGELOG heading for this release. Historical docs (old DECISIONS rows, old missions, CHANGELOG history) stay as written.

### 1.5 A test that keeps it renamed
Add a test that fails if `SeamDrop` or `seamdrop` appears in shipped source, config or UI strings. It needs a short allowlist: history docs, plus anything that must still name the old app (§6.4).

### 1.6 Links
- `src/links.ts`: website `https://ithmo.com` and feedback `feedback@ithmo.com`, with **`confirmed: false` kept**, so nothing opens them. Update the capability allowlist to match and drop the seamdrop.com entries.
- List under Needs the owner: "Register ithmo.com (and .app if wanted), set up the feedback address, then flip `confirmed`."

---

## 2. Brand kit into the app

The kit is in `brand/` (its README explains each folder). There's no accent colour: the owner dropped yellow. Update the README's colour line to match the restyle (white theme, navy-black keys, blue/orange backlight).
- **App icon:** `05-app-icon/app-icon-dark.svg`, a black tile with a white mark. Generate every size Tauri needs from the SVG (`tauri icon` or equivalent): macOS `.icns`, Windows `.ico`, and PNGs. Check it in the Dock, Finder, the Windows taskbar, Start, Explorer, the installer and notifications.
- **Tray / menu bar:**
  - macOS: `04-tray` black as a **template image**, so macOS recolours it.
  - Windows: white or black depending on the taskbar theme. Read `SystemUsesLightTheme` and follow changes live.
  - Check 16 and 32 px for crispness at 100 % and 200 %.
- **Title bar mark:** the small mark from `02-mark`, already in the restyle. Keep it.

---

## 3. The look: finish the restyle (round 2, boards 09–11)

### 3.1 The device panel (boards 09, 10)
**The header** becomes one panel (translucent white, rounded):
- **Device tiles:**
  - One target: its tile.
  - Several: their tiles **overlapping side by side**, at most 4, then a "+2" tile. Each tile casts a **faint shadow onto the one behind it** (`drop-shadow(4px 0 4px rgba(20,30,60,.22))`), so they read as separate tiles.
- **Text:**
  - One target: the name in bold, with "Windows · Connected" under it.
  - Several: "**3 computers**" in bold, with their **names** under it (ellipsis if long) and a status dot. The dot is green if all are connected, otherwise the honest state.
- **A "Change ▾" keycap** on the right replaces the tiny ▾. With only one paired device, no Change key.

**The chooser** is a **full-width card under the header**, never running off the window edge, with the rest of the window dimmed slightly:
- "Send to" and **Select all**.
- One row per paired device: its tile, name, "macOS · Wi-Fi" with a dot, and a **tick box** (a black keycap tick when on, an empty box when off).
  - The selected rows sit on a faint grey card.
  - Unreachable devices are greyed out and can't be ticked.
- **Pair another computer** and **Done** at the bottom.
- Esc, a click outside, or Done closes it.

### 3.2 Settings in tabs (board 11)
A **tab switch** under the title: **General · Devices · Received files · Clipboard**, in the same raised-tray style as the main switch.
- **General:**
  - Name, Open at login, **Skip system files**, **Keep original dates** (the owner wants these kept as standard settings), Get test builds;
  - then **Help · About · Advanced** keys.
- **Devices:** **one card per paired computer**, clearly separated.
  - The card header has the tile, name, OS and status, and a **⋯** key holding Rename, Disconnect and Remove.
  - Then that device's own rows: Incoming files (Ask / Always accept / Never), Clipboard sync, Shelf sharing.
  - **Pair another computer** at the end.
- **Received files:** the folder, Change…, and the three ways to receive.
- **Clipboard:** the shortcut and its Change….
- **Advanced:** Connect by IP, Connection check, this computer's addresses, Save technical log.

### 3.3 The owner's settings decisions
- **Remove:** the website line ("not live yet") and the tray menu's Appearance switch.
- **Keep:** Open at login, Skip system files, Keep original dates, the received-files choice, Save technical log.

### 3.4 New screens in this mission
History, the Pause button and paused state, the right-click arrival, and anything else new follow the restyle: device header, a headline in the card, one short line, keycaps. Screenshot them like the rest.

---

## 4. The tool set (the owner's tools review)

### 4.1 Cut, properly
The restyle hid some of these. Now remove them for real:
- **Device pictures:**
  - Remove the picture sync and the stored pictures (the UI is already gone).
  - An incoming picture message from an older peer is ignored harmlessly.
  - Devices show their OS icon.
- **Mini mode:** remove `MiniWindow`, `useMini` and their tests.
  - Set a sensible minimum window size for the restyled layout, record it, and keep the three window configs in step (the test from decision 306).
  - Update the overlap check to it.
- **The private-copy notice** ("Not synced: the app you copied from marked it private…"):
  - Remove it.
  - Marked copies are still never synced; Help explains why. The Shelf's lock is the way to send a private thing on purpose.
- **The Shelf's name field and Share buttons:** remove them (the UI is already hidden). Existing names are dropped from the display. Keep the data format readable.

### 4.2 Quieter
- **Device selection only when there's a choice.** With one other device, no Change key; it's simply the target (§3.1).
- **The queue as one line:**
  - On the transfer screen it's the "Up next" cell.
  - On Send, while something is queued: one line, "**Next for Desk PC:** 2 files", with ✕.
  - The queue's behaviour from Mission 05 stays.
- **Always accept by default between your own computers.**
  - New pairings default to **Always accept** for incoming files. Pairing already needs the typed code on both machines.
  - The per-device choice lives in Settings → Devices.
- **Received-file options only in Settings.** Remove the first-arrival notice and any other place they appear. The offer shows only "saves to <folder>".

### 4.3 The Shelf: slimmer
- **One text box, the lock key, Add.** No name field.
- **Rows:** text, "<device> · time", **Copy**. Private rows show dots.
- **To remove an item:** a small ✕ appears on hover or focus, or right-click → Remove. Both ask first, with Undo. Clear Shelf stays in Settings, red, asking first.
- **Sharing without Share buttons (our addition):**
  - Pairing *is* the mutual consent (both sides typed or saw the code), so **new pairings share the Shelf by default**.
  - Each device has a **Shelf sharing** switch in Settings → Devices.
  - No relaying, the no-plaintext rules and the item limits stay as Mission 05 built them.
  - Record that this replaces the "Share the Shelf with <device>?" question.

### 4.4 Add
1. **Pause / Resume** (must have, the owner asked for it):
   - A **Pause** key on the transfer screen (ink, lit, as on board 03) and **Resume** in the paused state, on both the sending and the receiving computer.
   - Either side can pause. The other side shows "**Paused by <device>**" with its own Resume and Cancel.
   - A paused transfer keeps everything already verified, and resumes exactly like after a network drop (same re-hash and verified ranges).
   - **A manual pause is not a stall:**
     - liveness keeps running while paused;
     - the time-left logic shows no estimate;
     - the window-edge light and the orb stand still (as in the paused state today).
   - **Rules with what already exists:**
     - **Quit while paused:** on the next launch it asks Continue / Cancel (Mission 05's rule).
     - **A network drop while paused:** it stays paused; it doesn't resume by itself.
     - **The queue waits** behind a paused transfer.
   - It's a wire change: it goes in this mission's one protocol bump (§1.2).
   - **Tests (loopback):**
     - pause and resume from each side;
     - pause, then quit, then relaunch → asks;
     - pause, then the network drops → still paused when it's back;
     - a long pause never trips liveness;
     - pause during the re-hash after a resume;
     - Cancel while paused, from either side, cleans up both.
2. **History with "Send again"** (must have). This also fills the **Recent** list the restyle couldn't build:
   - **On Send:** the last 2–3 entries under the drop area (board 01), with **See all** opening History.
   - **Entries:** sent and received, newest first, with direction, item name or "3 files", device, size and time.
   - **Actions:**
     - Sent: **Send again** (to the same device, enabled only if the items still exist at their paths; otherwise "Moved or deleted").
     - Received: **Show in Finder/File Explorer** if the files are still there.
   - **Stored on disk:** local, up to 200 entries, paths and names only, never contents, never clipboard or Shelf items.
   - **Clear history** in Settings → General.
3. **"Send with Ithmo" from the file manager** (must have):
   - **macOS:** a Services entry ("Send with Ithmo") for files and folders in Finder's right-click menu. No extra extension target or signing; record if a Finder Sync extension would be better later.
   - **Windows:** a per-user context-menu verb on files and folders, registered by the NSIS installer and removed by the uninstaller. On Windows 11 it sits under "Show more options"; the top-level menu needs a packaged app identity (later, with the Store). Record it.
   - **What it does:** brings Ithmo to the front with those items staged for the current target (or the chooser if there's a choice). One click on Send. A second launch hands the paths to the running instance.
   - **Tests:** paths with spaces and Unicode, 200 files, a folder, a mix.
4. **Drop onto the tray / menu-bar icon** (should have):
   - **macOS:** dropping files on the menu-bar icon stages them (and sends straight away if there's exactly one target; choose and record).
   - **Windows:** as far as we know, Windows doesn't support dropping onto notification-area icons. Confirm it. If so, record it and skip; don't fake it.
   - Dropping onto the Dock icon (macOS): add it if cheap.

### 4.5 The receiving light
Confirm it runs **clockwise, like sending**, with a test on the direction for both modes. It already does (decision 365, brought over from `design-pass`): keep its test, check it in the built app, and record it.

### 4.6 No banners for expected behaviour
- **The rule:** a notice appears only when **something the person asked for didn't happen** and there's something they can do. Normal behaviour is never announced. Explanations live in Help.
- **Audit every banner, notice, toast and inline message.** Remove the ones that describe expected behaviour. Examples:
  - a private copy not synced;
  - sync waiting because a device is away (show it as the device's grey state instead);
  - "files go to Downloads" on first arrival;
  - "Ready to paste";
  - "<device> isn't reachable. Is it on and awake…" lines under the devices;
  - "<device> removed this pairing" as a banner (make it the device's state plus its choices);
  - an update downloading.
- **Keep, in one short line with a fix button:** a failed transfer, a copy too big for the clipboard (**Send as file**), a copy that couldn't be read, pairing failed, a folder that can't be written.
- **Pending notifications must not show inside Settings** (the owner's report).
- Record the before and after list in PROGRESS.md with screenshots.

### 4.7 Writing rules (unchanged)
- A title of at most about 6 words.
- At most one helper line of about 12 words, only where it prevents a mistake.
- No paragraphs outside Help.
- Record word counts per screen before and after.

---

## 5. Things to check that are easy to miss
- **Window background colours** are set so there's no white or dark flash on open, on either OS.
- **Text contrast** passes WCAG AA, including grey text on the white cards and on the navy-black keys.
- **Focus order and screen-reader labels** for the device panel, chooser, tabs, code boxes and icon-only keys.
- **Notifications** use the new name and icon on both OSes.
- **The installer and uninstaller** use the new icon and name. Uninstalling removes the context-menu verb and the autostart entry.
- **No layout shift** when a transfer starts or when the chooser opens.
- **Reduced motion:** no key travel animation, no pulses, a still orb and light.

---

## 6. Getting Ithmo onto the owner's computers

### 6.1 The releases repo
- New public repo **`andrew2grand-lang/ithmo-releases`**:
  - If `gh` on this Mac is logged in with rights, create it (public, README only). Otherwise put the exact steps under Needs the owner.
  - Point `publish-release.mjs`, `release.yml`, `updates.rs` (stable and beta feeds) and `tauri.conf.json` at it.
- **`seamdrop-releases` stays frozen.** Never publish to it again. Its `beta.json` stays at 0.5.0-beta.2, so old SeamDrop installs never "update" into Ithmo. Record why.
- `RELEASES_TOKEN` must be able to push to the new repo. If the publish fails with 403 or 404, put the exact fix under Needs the owner, plus the command to publish after.
- Keep the same updater signing key (only the repo changes). Never print or commit it.

### 6.2 This Mac: local install
- Build a release locally.
- Quit the running app, then install `Ithmo.app` in the same Applications folder and launch it.
- Move the old SeamDrop apps (including the two saved .zip copies of the old and cream looks) into a folder `~/Applications/Old SeamDrop/`. Don't delete them.
- Check About, the icon, the menu-bar icon and Local Network permission. Say so if macOS asks again.

### 6.3 The beta
- Publish **0.6.0-beta.1** as a pre-release to `ithmo-releases`, with the beta feed.
- **(our addition)** New installs default to **Get test builds: on** while the version is a beta, so the owner's machines get beta.2+ in-app. Record it; a stable build defaults to off.

### 6.4 Hand installs and cleaning up SeamDrop
Write these under Needs the owner as short numbered steps:
- **On the PC:**
  1. Download the installer from the pre-release page.
  2. SmartScreen shows "Windows protected your PC": click **More info → Run anyway**. It appears because the installer isn't signed yet.
  3. Uninstall SeamDrop: Settings → Apps → SeamDrop → Uninstall.
  4. Check that SeamDrop's autostart entry is gone.
- **On the MacBook Air:**
  1. Download and install it.
  2. Run `xattr -dr com.apple.quarantine /Applications/Ithmo.app`. Use the real path you install to, and say which.
  3. Delete SeamDrop.app.
- **Pair once:** PC ↔ this Mac, then PC ↔ MacBook Air, then the Macs.
- **SeamDrop's old data folders** (`com.seamdrop.desktop`, and `com.project1000.portal` if present): give the exact paths on each OS and say they can be deleted. **Don't delete them yourself.**

---

## 7. Definition of done

**Must have:**
1. The rename (§1): no SeamDrop left in anything a person or the system sees, the grep test passes, the Portal migration is gone, and the links stay unconfirmed.
2. The brand kit (§2): app icon and tray icons, checked on macOS here and on Windows in CI screenshots.
3. Round 2 of the look (§3), matching boards 09–11, with screenshots. Every new screen follows the restyle.
4. §4.1 cuts, §4.2 quieting, §4.3 Shelf, §4.4 items 1–3 (Pause, History, Send with Ithmo), §4.5 the light test, §4.6 the banner audit.
5. **Nothing that worked before is broken:** every existing suite passes, plus the new tests.
6. `ithmo-releases`, the local Mac install, and 0.6.0-beta.1 published (or the exact steps listed). Hand-install and clean-up steps.
7. CI green on macOS and Windows at the final milestone, including the end-to-end smoke test updated for the new screens and names.

**Should have (time limit §0.8):**
- drop onto the menu-bar icon and the Dock icon (§4.4 item 4)

---

## 8. The test round for the owner

This is the full real-hardware round that follows this mission.
- Give it as a **plain numbered list in your final message** (he prefers that to a file). Also put it at the top of `docs/MANUAL-TESTS.md`.
- About 30–40 minutes, ordered by what matters most.
- Each step says what to do, what he should see, and what to send back (a screenshot where the look matters).
- Use all three computers:
  - install and clean-up;
  - pairing;
  - the device panel and chooser with several devices;
  - send both ways;
  - **Pause and Resume from each side**;
  - quit mid-transfer;
  - the clockwise receiving light on the MacBook Air;
  - right-click "Send with Ithmo" on both OSes;
  - History and Send again;
  - the Shelf with a private item;
  - clipboard sync;
  - Settings tabs;
  - every screen at the smallest window size.

---

## 9. Fresh-eyes review before finishing

Run three subagents with none of the mission, plan or decision files. Give them only the built app's screenshots, the Help text, and the line "Ithmo moves files and your clipboard between your computers, and keeps a shared Shelf." Personas:
- **A non-technical person** with two laptops: first launch, pairing, sending, pausing, finding the file, the Shelf.
- **A developer** moving keys and snippets between a Mac and a PC all day: clipboard, Shelf, private items, History, right-click send.
- **A designer:** does every screen look like one calm, polished, tactile app? What looks unfinished or inconsistent?

Write `docs/review-07/SUMMARY.md` ranked by severity. **Fix everything ranked "blocks use", "confuses" or "looks broken"**, re-check those fixes with screenshots, and list the rest.

---

## 10. Order of risk
- Do the rename and the round-2 look first (§11 steps 2–3). They touch the most files but are well understood.
- Pause is the riskiest change, because it touches transfer state, liveness, resume and the queue. Build it test-first, and run the full Rust suite and the loopback drop/resume tests after it.

---

## 11. Build order

1. Plan. Copy the boards.
2. **The rename (§1)**, the links, and the brand kit (§2).
3. **Round 2 of the look (§3).** Run the full suites, merge `restyle` into `main`. **CI milestone 1.**
4. **The tool set:** §4.1 cuts, §4.2, §4.3, then **Pause (§4.4 item 1)** test-first, then History (item 2). Then §4.5 and the §4.6 audit. **CI milestone 2.**
5. **"Send with Ithmo"** on both OSes (§4.4 item 3).
6. **The §9 review**; fix what it finds.
7. **Should-haves**, within the time limit.
8. **Final CI milestone.** `ithmo-releases`, the local install, 0.6.0-beta.1 (§6). The final summary with the §8 list and Needs the owner.

---

## 12. Future notes (don't build now)
- **A dark theme** made from the white one (`docs/design/THEMES.md` says how).
- **The website** at ithmo.com, once registered: download page and waitlist.
- **Signing:** Apple Developer ($99/year) for no Gatekeeper warning; for Windows SmartScreen, a code-signing certificate or the Microsoft Store.
- **The iPhone app** from the phone boards (the numpad Pair screen, the percentage over the orb), then **Android**.
- **Command-line sending** (`ithmo send <file> --to <device>`).
- **Ithmo Plus** (Anywhere relay, Project Send) and **Ithmo for Teams**, in the separate private repo.
