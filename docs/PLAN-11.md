# Mission 11 plan: bulletproof

> **For whoever carries on:** the brief is `docs/design-refs-11/MISSION-11-bulletproof.md` (git-ignored with its refs,
> screens and logs); read it with this plan. State, proof and what's next are in `docs/PROGRESS.md`, top section. The
> brief says "don't wait for me", so this plan isn't held for review. Test first for everything with logic, picture
> first for everything with a look.

**Goal:** a dropped connection heals by itself, fast and calmly; one steady Sending screen; every key does what it
says; Ithmo's own pop-up; the app quiet when it has nothing to do. Then stop and ask before 0.6.0-beta.5.

**Architecture:** the core (`portal-core`) learns to judge a link by whether it speaks, not by whether it closed: it
opens a second one beside a silent one and moves the transfer over, and computes one display state per transfer that
every part of the window uses. What goes out on the network is decided by one planner with its own clock, so an hour can
be tested in a millisecond. The window keeps one mounted Sending screen per send. The shell gets one place that shows
and hides windows and one pop-up window. No new subsystem beyond that, no new dependency without a line in DECISIONS.

**Spec:** the brief, §1–§14; build order §15.

## Global constraints
- CLAUDE.md "This Mac: what to avoid" and brief §0.1. No release build, nothing into ~/Applications, no in-app update,
  Open at login untouched on this Mac, no npm/Node repair, no Playwright upgrade, no source installs. If the security
  software reacts: stop everything.
- The other chat's fixes (DECISIONS 569–571, 575–578) stay and are checked again at the end:
  `scripts/clip-row.mjs`, `clip-switch.mjs`, `tile-rings.mjs`, `recent-remove.mjs`, `dim-contrast.mjs`,
  `src/core/openAtLogin.test.ts`, `src/window/stage/OpenAtLoginRow.test.tsx`, `src-tauri/src/login_item.rs`.
- Public repo: no names, addresses or places from the logs; the pack and screenshots stay out of git.
- Older versions keep working: only added messages and optional fields; `PROTOCOL_VERSION` stays 6. What a computer can
  do is said in its hello (`can`), and beta.4 gets the old rules.
- Every result is labelled: CI on real macOS/Windows · loopback between processes · loopback (one process) · this Mac
  only · untested on real hardware.

## §2 The connection (one pair of hands)

**Causes on today's `main` (file and line at `5bd03dc`)**
| What was seen | Cause |
|---|---|
| Paused, active, paused within seconds | `net/link.rs` `SILENCE` closes a busy link after 2.5 s of quiet, whatever the network does; each close is a change of `phase`, and `Stage.tsx` keys the whole screen by it |
| A new link is turned away while the old one is dead | `node/mod.rs` "Two links to one peer": the leader keeps the busy link without asking whether it still speaks |
| A link made after the network change is on trial for it | `node/netwatch.rs` `on_network_change` puts every link into `probing` |
| 1–3 s before data flows again, growing with the file | `transfer/recv.rs` `restore` and `transfer/send.rs` `read_all` read everything again after every drop |
| Only one address is ever tried | only addresses that connected are stored; a path nobody confirms is forgotten after 90 s (`PATH_TTL`) |
| 143 series of sweeps in 22 h | `node/netwatch.rs` `maybe_sweep` runs whenever every paired computer is away, and starts over at each wake, change and Try now |
| Asks for Resume after a quit | `transfer/journal.rs` `Stopped::asks()` is true for Quit and Crash |
| Found by the harness: on a slow network nothing seems to move for up to 14.5 s | one piece is always 1 MiB (`transfer::CHUNK`): over 8 s at 1 Mbit/s, and progress counts whole pieces |

**Decisions**
1. **When is a link dead?** It closes after 15 s without a word, or when the system says so. A peer that can't move a
   transfer (beta.4) keeps the old rules (2.5 s, grace 4 s).
2. **Beside it.** After 2 s of quiet (longer when answers usually take longer: 4 × the usual gap, at most 8 s) the node dials
   beside the old link. One computer decides, always the same one (the leader: the smaller device id). On a second link
   the follower says which one it uses and how long that one has been quiet (`link_heard`); the leader moves to the new link
   when either side heard nothing on the old one for 1 s (`link_use` on the new one), else keeps the old and closes the new.
   Only the leader closes a link that works (DECISIONS 608).
3. **A spare** for the first 10 s after an outage or network return, when both can: the side that dialled the first link
   dials a second. Both ping every 250 ms meanwhile. First quiet for 1 s while the spare answers: move.
4. **Moving a transfer** is the existing drop-and-resume on the new link, made fast (5) and invisible (7).
5. **Nothing is read again** while the app stays open: the sender keeps a clone of its running check every 8 MB for what
   isn't confirmed; the receiver keeps its open file's check. Files are read back only after a restart or when size or
   date changed.
6. **Addresses:** each side tells its own (`addrs`), at hello and on change. Kept per network (router's address and
   hardware address), 8 per computer, 30 days, tried only on that network; when the network can't be told, only the
   last one that worked. Tries are per address: at most two in flight, 250 ms apart, dropped at a network change.
7. **One display state** (`transfer/shown.rs`), computed in the core from what was heard and confirmed, with the steady
   rules in one place (stays ≥ 1.5 s, back after 0.5 s of confirmed bytes, ≤ 1 change in 1.5 s). The window, tile, list,
   Details and menu only translate it.
8. **What goes out** is decided by `node/effort.rs`: tries, questions, announces, mDNS questions, sweeps, all from one
   clock that a test can turn. A sweep needs a person looking at "Looking for computers".
9. **After a quit or crash** a transfer goes on by itself. Two unexpected closes in a row at the same place (same file,
   less than 64 MB further) wait for Resume.
10. **Pieces fit the network:** 64 KB to 1 MB, about a quarter of a second's worth.
11. **Goodbye** gets a reason ("asleep"); one log line per outage; the system's own network events beside the 3 s poll.

**Test bench:** `tests/common/air.rs` (a network that fails like Wi-Fi: no answer while away, old connections stay dead as
TCP's own retries would have it, one direction alone, another address, a connection that goes quiet) and `tests/outages.rs`
(the 13 cases). On `main` before any fix: 8 of the 12 short cases fail; the list is in PROGRESS.

## One line per item

| Item | What | Files | Proof |
|---|---|---|---|
| 1.1 | every key pressed in the real app, second core process | `e2e/smoke.mjs`, `examples/peer.rs`, a macOS way in (no WebDriver there) | e2e on Windows and macOS; a key without a check fails |
| 1.2 | the mock says no like the core | `src/dev/mockCore.ts`, `scripts/contract.mjs`, `src-tauri` contract test | one table against both |
| 1.3 | ids that can't be mixed up | `src/engine/types.ts`, `bridge.ts`, `portal-core` `proto.rs`/`events.rs`/`history.rs`/`shelf.rs` | it no longer compiles wrong |
| 1.4 | every frame recorded | `scripts/frames.mjs`, `.github/workflows/ui.yml` | Chromium, Edge, WebKit |
| 1.5 | dark greys neutral, shapes visible | `src/styles/tokens.css`, `tokens.test.ts` | vitest |
| 1.6 | old parts can't come back | `src/oldParts.test.ts` | vitest |
| 1.7 | look at every screen, twice | `scripts/shots.mjs`, contact sheets from CI | PROGRESS, one line per screen |
| 2.2 | network changes at once | `portal-sys/src/netevents.rs`, `node/netwatch.rs` | unit test per system on CI |
| 2.3 | no sweeps for computers we know | `node/effort.rs`, `node/netwatch.rs`, `net/discovery.rs` | one hour on a test clock |
| 2.4 | every address, both sides | `proto.rs`, `store.rs`, `node/addrs.rs`, `node/tries.rs` | cases 4, 5; another network: not one try |
| 2.5 | dead only when dead; the spare | `net/link.rs`, `node/links.rs`, `node/next.rs` | cases 1–3, 9, 13 |
| 2.6 | nothing read again | `transfer/{send,recv,bundle}.rs`, `node/resume.rs` | ≤ 0.3 s at 90 % of 10 GB |
| 2.7 | carries on after a quit | `transfer/journal.rs`, `node/resume.rs` | case 7, between processes |
| 2.8 | one state table; goodbye; awake; the outage's log line | `transfer/shown.rs`, `node/outage.rs`, `src/engine/sendState.ts` | one table test in Rust, one in TS |
| 2.9 | the outage table | `tests/outages.rs`, a CI job on macOS and Windows | loopback |
| 3.1–3.8 | the Sending screen | `src/window/stage/send/*` (new), `views.ts`, `Stage.tsx`, `transfer/plan.rs`, `transfer/estimate.rs` | frames, vitest, core tests |
| 4.1–4.5 | Received | `Done.tsx`, `node/xfer.rs`, `src/components/art/*`, `node/deliver.rs` | failing test first for Copy; e2e reads the clipboard |
| 5.1–5.4 | the grid | `Ready*.tsx`, `scripts/ready-grid.mjs` | grid checks in WebKit too; budgets on CI |
| 6 | the Shelf's page | `Shelf*.tsx` | overlap, frames, vitest |
| 7.1–7.3 | the pop-up, warnings, dictation | `src-tauri/src/popup.rs`, `src/popup/*`, `node/clip.rs` | Rust tests, frames, e2e with another app in front |
| 8.1–8.2 | tips; where files land | `src/window/tips/*`, `Settings.tsx` | "never over a key" sweep |
| 9 | every window size | `Stage.module.css`, `src-tauri/src/shell.rs` | overlap at every size |
| 10 | the last of the old dark | `tokens.css`, `Help`, `WifiIcon` | 1.5, first-paint test |
| 11.1–11.2 | Help and Report | `Help.tsx`, `Report.tsx`, `src-tauri/src/report.rs` | redaction test |
| 12.1–12.7 | a well-behaved app | `portal-sys`, `src-tauri/src/{instance,shell,lib}.rs`, `tauri.conf.json` | Windows CI; idle numbers |
| 13 | dig | as found | one test each |
| 14 | easy to miss | see the brief's list | ticked one by one |

## Order
The brief's §15: this plan → the checks → Copy, the ignored ×, the old copy resent → the connection (**CI 1**) → the
Sending screen (**CI 2**) → Received, grid, Shelf → the pop-up → tips, sizes, dark, Help, first full look (**CI 3**) → §12
(**CI 4**, idle numbers) → dig → fresh eyes → second full look, final CI → changelog, notes, test list, then ask.

## Review focus (what's most likely to go wrong)
1. A computer that's asleep for hours with a transfer waiting: tries must thin out, nothing may pile up.
2. Two links for one transfer, or bytes written twice, when both computers open a link in the same moment.
3. The source file changed in the gap: the check that no longer re-reads must still catch it.
4. A café's network with the same private addresses as home.
5. beta.4 on the other side of any of this.
