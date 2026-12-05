# Plan: Mission 08, the real-world pass

Spec: `docs/evidence-08/MISSION-08-the-real-world-pass.md` (git-ignored with the logs and screenshots, which hold
addresses and names). Started 2026-12-05 14:45 GMT on `main`. Executed natively in one session; §12.6's three
reviewers are subagents.

**Goal:** fix what the owner's three-computer round found, bring back the old transfer layout in the new style,
polish, and ship 0.6.0-beta.2 through the in-app updater.

**Architecture:** the Rust core (`crates/portal-core`) owns every rule (privacy gate, liveness, transfers, clipboard
switches); `crates/portal-sys` owns OS calls (pasteboard, sockets); `src-tauri` owns the window, Dock/taskbar and
updater; the React window (`src/window`) only shows the snapshot. Mock first (`src/dev/mockCore.ts`), then wire.

## Global constraints (from the spec)
- Light only; restyle language (device header, Send · Clipboard · Shelf, one raised card, keycaps, white theme,
  blue/orange glow only as a main key's backlight, no yellow, no LED dots). Every colour in `src/styles/tokens.css`.
- Owner's decisions, 5 Dec: Ask every time for new pairings; pause belongs to whoever pressed it; cancel stays
  one-sided and the other side is told; the window comes forward (switch); the edge light stronger (switch);
  clipboard sync one-sided per device, pairing is the trust; old transfer layout in the new style; stay on Tauri;
  spend nothing; no key or token in app or repo.
- One `PROTOCOL_VERSION` bump, 5 → 6, for every wire change of this mission, done once all messages are final.
- Every existing suite passes; a test changes only where this brief changes its behaviour (named in PROGRESS).
- Results labelled: CI on real macOS/Windows · loopback between processes · this Mac only · untested on real hardware.
- Evidence stays out of git; PROGRESS quotes only times and messages (device names, no addresses or user names).
- Writing rules (Mission 07): short titles, at most one helper line, no paragraphs outside Help, no banners for
  expected behaviour.

## Review focus (failure modes no single step's tests cover)
1. A private copy reaching another computer by a side door: the Shelf's quick add, manual Send clipboard, a re-read
   after Busy, a received item copied again as rich text. Pinned by gate-caller tests in step 2.
2. A reconnect while one side holds a resume record and the other only an offer (the 12:52 loop), or both sides
   dialling at once mid-setup. Pinned by the loopback "sender has only an offer" and "duplicate link during setup"
   tests in step 3.
3. A slow disk (fsync, folder numbering) or a slow pasteboard call on the node task freezing everything else on
   that computer. Pinned by the "receiver takes 3 s to set up" test and by moving every blocking call off the
   node task.
4. Old settings files (Mission 07 consent fields, `incoming: Always` defaults) read by the new build: must migrate,
   never silently turn sync on or files to Always. Pinned by store migration tests in step 4.
5. The transfer screen when several transfers start and end in the same second (one finishes while another
   starts): no layout jump, no finished row lingering. Pinned by mock scenarios and the overlap check in step 5.

---

## Step 1: Plan, evidence (done first)
`.gitignore` has `docs/evidence-08/`; the pack is unzipped there; this plan. PROGRESS gets the skills list.

## Step 2: Privacy (§1.1, §1.2, §1.9 wording and Shelf lock)
**Files:** `crates/portal-sys/src/clipboard/{mod,macos,win}.rs`, `crates/portal-core/src/clip.rs`,
`crates/portal-core/src/node/clip.rs`, `crates/portal-core/src/node/shelf.rs`, `crates/portal-sys/examples/clip_formats.rs`,
new `docs/research/mac-password-pasteboard.md`.
- **One gate**, `clip::gate(read: Read, source_app: Option<&str>) -> Gate` (`Gate::Send(Contents)`,
  `Gate::Private{marker, source}`, `Gate::Echo`, `Gate::Nothing(Read)`), used by every path that reads the clipboard
  to send it (watch, retry after Busy, Send clipboard, Shelf quick add). macOS reads the types of **every**
  pasteboard item, not only `types`; any private marker on any item makes the whole read private.
- **Private apps:** copies made while Apple's Passwords, Keychain Access or a password manager is the frontmost
  app count as private (macOS: `NSWorkspace.frontmostApplication` at read time; Windows already knows the source
  .exe). The list and its limits (the Passwords menu-bar extra doesn't become frontmost) in the research note.
- **Echo guard:** the node remembers a fingerprint of the normalised plain text (trimmed, whitespace folded) of the
  last received items and of the last sent item. An automatic read whose text matches anything received is never
  sent ("came from <device>"); after a private skip, a read equal to the last sent item isn't sent again (the
  clipboard went back to it: §1.2's cause, see below).
- **Never show a private item's text:** `shelve` already hides private items; received items whose text matches a
  private marker also show dots; the Shelf's paste turns its lock on when the pasted text was copied private.
- **Windows wording:** `private_words` becomes "<app> marked this copy as private (for example a password), so it
  wasn't sent."
- **Evidence logging:** each automatic read logs, technical log only, the pasteboard type names and frontmost app
  (never content), so the next round shows which copy paths carry no marker.
- **Tests (portal-core, MemoryClipboard):** `concealed_item_with_rich_and_plain_text_sends_nothing`,
  `after_a_private_copy_the_previous_copy_is_not_sent_again` (A sent; private; clipboard back to A → nothing;
  copy B → B once), `a_received_item_copied_again_as_rich_text_is_not_sent_back`,
  `every_send_path_goes_through_the_gate` (watch, Busy retry, Send clipboard, Shelf quick add with a private copy),
  `a_copy_made_in_the_passwords_app_is_private`, `windows_private_wording_is_general`,
  `pasting_a_private_copy_on_the_shelf_locks_it`.

## Step 3: The engine, test-first (§1.3, §1.8, §1.7, §1.6, §1.4, §1.5; §3 speed logging) → CI milestone 1
**Files:** `crates/portal-core/src/net/{link,listen,dial}.rs`, `crates/portal-core/src/node/{mod,xfer,resume,connect}.rs`,
`crates/portal-core/src/transfer/{send,recv,plan,mod}.rs`, `crates/portal-core/src/proto.rs`,
`crates/portal-core/tests/*` (loopback).
- §1.3: nothing blocking on the node task between accept and first bytes: folder numbering, staging and the first
  journal save move to `spawn_blocking` (Accept is sent when they're done); `write_private_file`'s `sync_all`
  (F_FULLFSYNC on macOS) stays only where a crash would lose trust data. Reconnect: the receiver's `ResumeAsk` for
  a transfer the sender holds only as an offer gets a definite answer (restart from the offer, or "ended"); a
  cancel reaches the other side at once; an empty numbered folder is removed on cancel/failure; unreadable or
  vanished files are skipped and reported, not a dropped link.
  Tests: `a_receiver_that_takes_3s_to_set_up_does_not_drop`, `first_transfer_in_numbered_mode_is_quick_and_leaves_no_empty_folder`,
  `reconnect_where_the_sender_has_only_an_offer_ends_cleanly`, `cancel_during_setup_from_each_side`,
  `unreadable_file_is_skipped_and_said`, `file_deleted_between_offer_and_send`, `zero_byte_file`.
- §1.8: idle links get a longer silence (`IDLE_SILENCE`, 20 s) and the strict 2.5 s only while a transfer is set
  up or moving; duplicate simultaneous links resolved by a fixed rule (lower device id keeps its dialled link) that
  never touches a transfer. Tests: `an_idle_link_survives_a_6s_doze`, `a_busy_link_still_drops_in_3s`,
  `simultaneous_dials_keep_one_link_by_rule`.
- §1.7: `set_nodelay(true)` on accepted sockets too (dialled ones have it). Test:
  `a_1kb_file_finishes_quickly_whichever_side_dialled` (< 200 ms on loopback).
- §1.6: no per-file `F_FULLFSYNC` at checkpoints (one `fsync` of the staging folder per checkpoint, data files
  flushed by size), batched small files, "Waiting" only when liveness is silent. Test: 20,000 files of 1–100 KB,
  no waiting lines; throughput before/after recorded.
- §1.4: per-receiver read-ahead and send loops already separate? Measure; fix what's shared; speed per receiver
  every 10 s in the log; on-screen speed from the last few seconds. Test: two receivers, one throttled, the slow
  one speeds up when the other finishes.
- §1.5: bundles sent whole as one archive item (tar keeping symlinks, modes, xattrs), unpacked on a Mac, saved as
  an archive on Windows; safe relative symlinks in plain folders Mac↔Mac; "Done · N items left out" with the list.
  Test: a built `.app` with a framework and symlinks sent over loopback keeps its tree and runs (macOS CI).

## Step 4: Decisions (§2.1–2.6) and the rest of §1.9
**Files:** `crates/portal-core/src/{store,model,events,proto}.rs`, `crates/portal-core/src/node/{clip,trust,xfer,pair}.rs`,
`src-tauri/src/{shell,updates,lib}.rs`.
- §2.1 `Incoming::Ask` for new pairings (existing pairings keep theirs).
- §2.2 `Msg::Hold { by }`; each side keeps its own pause; resume only lifts your own.
- §2.3 `Cancelled by <device>` on the other side at once; nothing half-received kept.
- §2.4 window forward on delivery/offer without stealing focus, Dock bounce / taskbar flash; switch, on by default.
- §2.5 the edge light a little stronger; switch.
- §2.6 one switch per device "Send my copies to <device>"; `ClipSync` messages dropped from the wire; migration
  (agreed pairs keep both on); the pairing question. Tests: store migration old → new; one-sided send; receive
  needs no switch.
- §1.9 only connected devices tickable; fresh-install receive default; updater "no release" as info; "1 items".

## Step 5: The look, mock first (§4.1–4.12, §5, §6 must) → CI milestone 2
**Files:** `src/window/stage/*.tsx`, `src/components/*`, `src/styles/tokens.css`, `src/dev/{mockCore,scenarioList}.ts`,
`scripts/overlap.mjs`, `scripts/shots.mjs`, `e2e/smoke.mjs`. Screenshots in `docs/screens/m08/` (552 × 780 and
420 × 560, Mac and Windows).

## Step 6: §7.1–7.2 and the fresh-eyes review
Updater: beta.2 carries the new public key (already in config, decision 416), signed with the current secrets.
Windows CI port race. Three reviewer subagents with only screenshots and Help.

## Step 7: Should-haves (time limit: skip what's left after ~6 h and list it)
## Step 8: Final CI, publish 0.6.0-beta.2, update this Mac in-app, final message.
