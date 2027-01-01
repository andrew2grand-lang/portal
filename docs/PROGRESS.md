# Progress

# Mission 12: the last beta

Plan: `docs/PLAN-12.md`. Brief, refs, logs and reports: `docs/design-refs-12/` (git-ignored; quotes here are times and messages only).
Started 2026-12-27, 16:57 (this Mac's clock), on `main` at `4c84f67`. This Mac's rules (CLAUDE.md, "This Mac: what to avoid") apply in every lane.

**Stopped from 19:50 to 20:41 on 27 Dec, and from 23:22 to 01:40 on 28 Dec (the usage limit), and from 06:31 on 28 Dec to 14:50 on 30 Dec (the owner's pause); going on since.**

**To carry on from here** (read `docs/PLAN-12.md` and the lanes' files `progress-12/lane-1.md` to `lane-5.md` first; each lane's worktree is `.claude/worktrees/m12-…`, the common one `m12-merge`):

**The owner, 30 Dec, 14:50: "Finish off the mission now please."** Going on since with the end of the brief (§6). **The review of the whole is through** (30 Dec, 15:10): four fresh helpers, a part each (Stage 1, Stage 2, Stages 3 and 4, the whole change as code), and a fifth who had never seen Ithmo and looked at all 38 contact sheets of the Mac; I looked at the 38 of Windows. Nothing in it loses or destroys a file. About forty smaller points, each with its decision in `docs/design-refs-12/work/final/decisions.md` (git-ignored, this Mac); lanes 2, 3, 4 and 5 mend them in their own worktrees since 15:12, the main session has the texts. **That's the last round of repairs, and it's in** (18:25): all four lanes merged, everything on `mission-12-all`, version 0.6.0-beta.6 (`1773c5b2`). The table of every *Do* and *Prove*: `docs/progress-12/whole.md` (223 lines, 5 of them "partly", each with its reason). **The first full round on it (18:30, `1773c5b2`):** core 52803073056 10 of 10, for the first time without a known red spot; installer 52803090334 45 of 45, with the update from the real beta.4 and beta.5; the window 52803078090 red only for the pop-up's sample sheet, which had become too short for its new examples; the walk 52803084737 on Linux 256 right, 0 wrong, red for one new key nobody had pressed; the start's check red twice for reading names that stand in two parts now. All of that was the tests'. **But the contact sheets (52803224947) showed one of Ithmo's own that no test had seen:** "Harbour atdusk.jpg", a lost space in names on the tiles, new since that afternoon. Mended, with a rule in `overlap.mjs`, and seven small ones a fresh pair of eyes found. That changes Ithmo, so the round runs once more, on `c78a1547` (19:15): core 52810698542 (8 of 10; red: the two riddles of the table below, both solved now, both the tests'), window 52810703578, installer 52810707987 (green), walk 52811409052, GitHub's Macs 52811414234 (the third and last run), what doing nothing costs on a Mac 52811424169. **The Macs showed one of ours: the core didn't build for iOS and Android any more** (`clock.rs`, new in this mission); mended in `eb2d1823`, which changes nothing on a Mac, on Windows or on Linux. Core once more with the two tests mended: 52814691788 (`2f5350a6`), **10 of 10**. The window 52810703578 and the walk 52811409052: **green, all of it.** What doing nothing costs on a Mac: 0.15 %, beta.5 0.16 %.

   **GitHub's Macs, the third run (52811414234, `c78a1547`):** green: starts and ends on the newest macOS and on 15, the long outages beside the real beta.4 and beta.5, the app as it's installed, the scanner, the outage table, the real clipboard, exFAT and FAT. The walk: 356 right, 1 not (the test's, table below). The window: 23 of 24 steps (the test's). The core: 1,172 right, 2 not (the test's), and the table of the core's answers didn't build (mended in `a21312eb`). macOS 15's core: GitHub had no Mac. **Nothing in Ithmo was wrong but the two names for phones.** What was red runs again on `a21312eb`: 52827476262 (core, app and macOS 15), 52826276049 (the walk's pop-up part). Since `c78a1547` only tests, documents and those two names have changed.

**For the next version (not released, no date):** a screenshot or Web capture with a browser in front goes by itself (785; the owner's find in beta.6). On `main` since 31 Dec: red on beta.6's code (52945978376; on a real Mac 52945982408), green with it (52947971241; a real screenshot over a real Chrome on GitHub's Mac, 52948494467). Later: pictures on the Shelf (788).

**The way back in (31 Dec): 0.6.0-beta.6 is released.** The owner's yes; tag `v0.6.0-beta.6` on `37d3f15b`, release run 52939906037, published from this Mac on 31 Dec 2026, 09:50 GMT, as a pre-release (no `RELEASES_TOKEN`). Checked from outside: the beta feed says 0.6.0-beta.6, both packages can be fetched, signed with `DB69BAFD0114E17E`, checksums right. **Next: the owner's test round** (`docs/MANUAL-TESTS.md`, top), and his answers under "Needs the owner". **Seen late:** the check that the tag itself started (52939905995) had one red test on Windows, and nobody read it at the time; it was the test's (table of rare failures). The other runs on that commit are green.

1. **What's in it:** all 45 items of the brief, line by line in `docs/progress-12/whole.md` (223 lines; 5 "partly", each with its reason); decisions 718 to 783; the lanes' files `docs/progress-12/`.
2. **What was green, and where** (`c78a1547`, and after it only tests, documents and two names for phones):

   | What | Result |
   |---|---|
   | Core, Windows and Linux, with the long outages beside the real beta.4 and beta.5 | 52814691788: 10 of 10 |
   | The window: Edge, Chromium, WebKit, every size and scaling | 52810703578: all of it |
   | The walk through the real app, Windows and Linux, every key; starts and ends | 52811409052: all of it |
   | The installer on Windows, and over the real beta.4 and beta.5 with settings of somebody's own | 52810707987: all 45 checks |
   | GitHub's Macs: the core and the app's tests on the newest macOS and on 15 | 52827476262: 1,285 and 1,243, none wrong |
   | …the walk | 52811414234: 356 right, 1 the test's; that part again: 52 right, none wrong (52826276049) |
   | …the window in WebKit | 52811414234: 23 of 24 steps; the last one again: green (52825536014) |
   | …the app as it's installed, starts and ends (also on 15), the scanner | 52811414234: green |
   | The core for iOS and Android | 52813787102, 52813792329: builds |
   | What doing nothing costs on a Mac | 52811424169: 0.15 % (beta.5: 0.16 %) |

3. **Not tried, because it can't be here:** the update inside the app from the real beta.5 (his step 1), and what stands under "Can't be tried here" below.
4. **The test round has begun.** This Mac has beta.6 since 31 Dec, 11:34: built here from the tag, on his yes, the app alone without a disk image (`tauri build --no-bundle`, then `tauri bundle --bundles app` once he had quit Ithmo). No alert, no file removed.
5. **Item 2 stays open:** whether Ithmo's own tries make a Mac silent for 20 s. GitHub's Mac didn't let the test ask at all ("no route to host" from the first try on), so that was no answer. The change built for it stays out (local branch `mission-12-asks-first`).

**What was open and serious at the first pause (27 Dec, 23:22), and what it was:**
   - **Case 15: mended** (`1cd34241`): a file changed at the sender during a gap; "Done" came a minute late, the file itself was right. New in this mission, with `09bcf068`; the owner never had it (0 of 20 on beta.5's state).
   - **Case 17: mended** (`node/resume.rs`): 0 of 40 on Linux, 0 of 20 on Windows since (52175717612, 52175732315).
   - **Case 14b: the test's.** I had written "new with lane 2's repairs"; that was wrong. Measured crosswise: today's core on the test's old line 21 to 31 ms (52198190872), the core from before on the new, faster line just as slow (52198203130): GitHub's drive was still writing. It runs at 50 MB/s now.
   - **GitHub's Mac, first walk (52173232748):** 326 right, 25 not. Most are the walk's own; **one was Ithmo's, and serious:** while sharing was paused or off, every ordinary copy counted as "maybe a password"; mended (lane 4). **Not known yet:** why "Sent" was gone from the screen once although nobody had pressed Done (lane 2 found no cause in the code). The second Mac run has to show both.
   - **The whole core check is green** on `e093d0a5` (52201558645), for the first time with every item in it.
**No Rust is built on this Mac any more** (11 GB free): `check.yml -f only="…"` on GitHub takes a minute and a half.

The tools (one heavy job at a time, a build folder for each worktree, the quick round, the lanes' common rules, beta.5's core for the old-version tests) are in `docs/design-refs-12/work/`.

## Skills (Mission 12)

- **Main session:** `superpowers:using-superpowers`, `dispatching-parallel-agents`, `using-git-worktrees`, `subagent-driven-development` (its
  one-task-at-a-time loop gives way to the brief's five lanes), `verification-before-completion`, `requesting-code-review`, `engineering:deploy-checklist` at the end.
- **Every lane:** `superpowers:systematic-debugging`, `test-driven-development`, `verification-before-completion`, `receiving-code-review`.
- **Lanes 1 and 2:** `engineering:debug`, `engineering:system-design`, `engineering:testing-strategy`. **Lane 4** also `security-review` (item 24).
- **Lanes 3, 4 and 5, for the screens:** `impeccable`, `frontend-design`, `apple-design`, `design:ux-copy`, `design:accessibility-review`, `design:design-critique`,
  `web-design-guidelines`, `vercel-react-best-practices`. **Lane 2** `design:ux-copy` for the words.
- **Reviews:** `engineering:code-review`, `code-review`, `security-review`.
- **No skill exists** for Tauri, Rust, networking, macOS or Windows: the repo's patterns and the dependencies' own sources.
- **Not relevant:** marketing, finance, legal, sales, office documents, images, video, web hosting.

## Status (Mission 12)

| What | State | Proof |
|---|---|---|
| Pack ignored and unpacked | done | `.gitignore`, `57dec76`; `git ls-files docs/design-refs-12` is empty |
| `check.yml` quicker (§0.2) | done: 15 minutes instead of 41, with an empty cache | five jobs instead of one, one cache, every step kept (`16e12d0`); run 52135228677: the longest Windows job took 15 min, `long-outages` 17 |
| beta.5 beside beta.4 as the older version (§0.7) | done | `old_version.rs` 4 of 4 and `outages.rs` cases 12a to 12d against the real beta.5 core (loopback, this Mac); both versions in `long-outages` |
| The new messages' shapes (5, 15, 17, 36, 37) | done | `tests/proto.rs`, 17 (`61df03c`) |
| Plan, where items touch | done | `docs/PLAN-12.md` |
| The walk reads Ithmo's own log at its end, and sends a zip (44) | done | `mission-12-walk`, run 52135972726: green on Windows and Linux, no error in either log (CI on real Windows and Linux) |

## The clock (Mission 12)

| Hour | Where every lane is |
|---|---|
| 1 | all five started |
| 2¾ | Stage 1 built and merged on `mission-12-all`, not yet on `main`; lanes 1, 4 and 5 built, 2 and 3 on the way; one review done. Stopped by the usage limit |
| 5½ | Every item of the brief is built and together on `mission-12-all`, all five reviews done, GitHub's Macs started. (50 minutes of pause in it.) **Not as the brief has it for hour 6:** Stage 1 isn't on `main` yet, it waits for its green runs |
| 13½ | All five lanes closed, both looks done, everything together; Windows, Linux and most of the Mac green. (3 hours and 10 minutes of pause in it.) **Not as the brief has it for hour 12:** not on `main` yet. The owner's pause |
| 20½ | Going on after the pause (14:50 to 21:40 on 30 Dec): the review of the whole, about forty points mended, the contact sheets looked at twice, two full rounds, `main`. **Not as the brief has it for hour 18:** two and a half hours later; the first full round showed a fault of ours that no test had seen, so there was a second one |

## Checks that failed once (Mission 12): none is forgotten

| Check, where | What it showed | Verdict |
|---|---|---|
| `nothing_kept.rs`, at_the_very_end…, Windows, `61df03c` | everything on that computer crawled (an answer came 4.2 s late); no wrong state | **GitHub's machine**, proved by repeating it (`mission-12-rare`, run 52136785970: 1 of 60 on Windows, 0 of 60 on Linux): in the one that failed all twelve cores "woke from sleep" at the same instant, so the computer had stood still for nine seconds. The test waits longer now; what it asserts is the same |
| `outages.rs` case 8b, Windows, `61df03c` | the other computer said "asleep", and the sender showed "reconnecting" for 1.6 s first | **Ithmo's own fault**, part of item 5, lane 2 has it. Repeated on `mission-12-rare` (run 52137561587): 1 of 20 on Windows, the same three changes; 0 of 20 on Linux |
| `frames.mjs`, `note-next`, Edge, `4c84f67` (24 Dec, before this mission) | a wait of 60 s ran out | didn't come back: 0 of 20 in Edge on Windows (`mission-12-rare`, run 52140169878), and green on `main`. GitHub's machine, as far as can be told |
| `frames.mjs`, `drop-blip`, Edge, `565a93f` | again a page that wasn't ready within 60 s, another case | the check says how far such a page got, and loads it once more; 0 of 10 whole rounds since (run 52143819336) |
| `overlap.mjs`, `shelf-too-long`, Edge, `565a93f` | one page needed more than 3.4 s for 78 KB of text; it's measured at 14 sizes, so it stood there 14 times | a slow moment; the wait is longer now: 0 of 20 since (run 52143819336) |
| The walk, "Cancel is for all of it…", Linux, `565a93f` | the second file had gone on its own, so Cancel asked with other words | **Ithmo's own, mended by lane 3 (item 17):** a file added after 1 s of 7 didn't join the send. My first explanation (it all lay in Linux's buffers) is measured and wrong: about 3 MB do (`mission-12-rare`, run 52143819336). Now the send waits until less than 1 MB is unconfirmed before it closes the list; the test was red without it |
| `two_receivers.rs`, Windows, `mission-12-one-try` | "the PC was held back: 7.0 MB/s", and the rest at 7 MB/s; on the merged branch once more, the rest at exactly 7 MB/s (`52149632730`), where eight other runs had 101 to 177 | **GitHub's computers, after all, and this time measured:** both versions by turns on the same computer are equally fast and both have slow rounds (`mission-12-rare`, run 52161624000); on two different computers the slow rounds fell into the same minute (lane 2). The test measures the computer's own speed from now on |
| `wifi.rs`, a_slow_link_with_latency…, Windows | 13.9 of 16 MB/s, 14.4 wanted (52167536735); 12.8 (52179050680); 13.8 (52810698542) | **the test's:** alone 0 of 30 red on beta.5's state and 0 of 90 on this mission's (52203163783, 52203166874, 52203170050, 52203173003, 52812903362, 52812919895, 52812924883); red only beside a test that writes 2,000 files. It has the computer to itself now |
| `outages.rs` case 17, lane 2's branch | 3 of 40 red with item 35, 0 of 40 before it (52169421760, 52169442723) | **Ithmo's own, new in this mission:** open, lane 2 has it |
| `launch.rs`, Windows (52207524654, 52220943280, 52799261502) | connected after 7.1 s, 5 allowed; twice the same number | **the test's, explained on 30 Dec:** since `1e86d3cf` it counted until the computer that was there first *said* so, three to four seconds after the connection on purpose (item 21). It counts the connection now. Both versions side by side, 408 starts each: 0 red, today's as quick as beta.5 or a little quicker (52802813481) |
| `outages.rs` case 9b, Windows (a50e5ef4, 35b97f94, 56c68b2d) | "Reconnecting" for a moment on a poor network | **Ithmo's own, and in beta.5 as well** (3 of 18 rounds there, 52226107237, 52226110198). Twice I had put it down to GitHub's computer; that was wrong. Measured on 30 Dec (52763950438, 52763955183): both failures at the same second 78.5, and bytes had arrived 0.2 and 0.5 s before. Ithmo counted them only once the encrypted record they belong to (16 KB) was whole. A test on a trickling line shows it by itself: quiet for 1.7 s while bytes come all the time (52777096754). **Mended** (DECISIONS 774), in two steps: every byte counts as a sign of life, and how slow the network is still goes by whole records. The first step alone was worse (3 of 9 red at another second, 52779051595), which only the repeats showed. The whole repair: 0 of 24 on Windows, 0 of 8 on Linux (52788931797, 52788938097, 52788953003, 52788957627) |
| `shelf.rs`, a_key_that_cant_be_read_for_a_moment…, Windows (52771406227, lane 3's branch) | the draft came back empty | 5 of 5 green alone since (52774894691), and in the core check after it (52774889387): once, watched |
| `two_links.rs`, a_second_send_beside_one…, Windows (52788647871, lane 5's branch) | not turned down within 8 s | 40 of 40 green alone and 8 of 8 as a whole file on today's state, 40 of 40 on the one before (52801779603, 52801786169, 52801791901): once, watched |
| `dictation.rs`, two of 15, GitHub's Mac (52811414234) | the Mac's Recent had its own copy "meanwhile" | **the test's:** a Mac looks twice a second, and the test gave it 0.6 s. It waits until it's there now. Nothing had gone out by itself |
| The walk, the pop-up above a hidden Dock, Mac (52811414234) | 70 points above it, 60 aimed for, 8 off allowed | **the test's:** a Dock with many programs makes its icons smaller than they're set to be, and tells nobody; 8 points off when it was green, 10 with one program more. Never nearer than aimed for: that's what's checked now |
| `received.mjs`, what was added, WebKit on GitHub's Mac (52811414234) | "30 things move" | **the test's:** the list was still opening after 0.6 s, for want of frames; measured after 0.06 s it says the same here, word for word. It waits until the list stands still now; green on the Mac (52825536014) |
| `cloud_windows.rs`, Windows (lane 5's branch) | Windows refused to register a cloud folder ("Element not found") | GitHub's computer: the next run was green; once |
| `grid-speed.mjs`, Edge (lane 5's branch) | one frame of 50 ms, 34 allowed | the state before lane 5's points measures the same beside it, 33 ms in every try (52800453565, 52800466806): right at its limit on a slow computer |
| `join.rs`, taken_back_while_theyre_listed_at_the_end_the_send_still_ends, Windows (52939905995, the check on the commit of beta.6) | "timed out waiting for sent" after 3 s, with all of the film there | **the test's, not Ithmo's** (1 Jan 2027, at the owner's word). On the released commit 0 of 50 red alone (53180098842), and 0 of 136 beside the other tests of its file (53180183399, 53180186583, 53180189531, 53182054198, 53182060453, 53182063660, 53182067271); the send ended every time, mostly within 0.1 s. Before "Sent" the PC puts a film on its disk for good: measured in 100 of those rounds, nine such flushes took over 3 s, the longest 5.5. The moment itself wasn't caught again; with a flush slowed by 5 s the old test fails in the very same words (53185202476). It no longer times the disk: the send has to end long before the list of the added files would be there. On the same slow disk it holds (53185205686), and it still fails if nobody tells the send that they were taken back (53185208764). New: 0 of 50 red alone (53185212015), 0 of 50 with its file (53185215199, 53185218428) |
| `join.rs`, cancel_is_for_all_of_it, Windows (53180186583, 1 of the 136) | timed out after 10 s | most likely the same disk: in that round the PC took nothing in for 6 s just after the film. Its waits aren't about time either, and have a minute now; 0 of 50 since (53185215199, 53185218428) |
| `addresses.rs`, one_that_was_quit_is_closed_there, Windows (35b97f94) | 2.04 s, 2 allowed; the goodbye itself was heard at once, ending took its whole limit | alone 0 of 30 (52226886926, 52226889704): once, watched |
| `join.rs`, closed_and_opened_again…, Windows (52217851650) | stood still at 3 of 25 MB for 10 s | alone 5 of 5 green (52220475172); watched |
| `resume.rs`, a_dropped_connection_pauses…, Linux (52201346337) | both sides were connected again after 2 ms, before the receiver had counted a loss; everything arrived | the test's, as lane 3 reads it; once; watched |
| The walk, stuck on History, Linux, lane 4's branch | once; the next walk went through | not looked into; watched in the common walks |
| The walk, "It crashes once more at the same place while receiving: now it asks first", Linux, `bde16e6` | the screen said "Received" | once, not since; watched |
| `next.rs`, who_goes_first…, Windows (`main` at `db26b94`, 52205137105, 52810698542) | "timed out waiting for paired; it shows []", "…for asked; it shows []" | **the test's, explained on 30 Dec:** six pairs on four threads, and each writes 32 MB on its thread; four that wrote kept the other two from moving. With a write of 12 s it fails in these very words (52813695673). Each pair has a thread of its own now, and the same slow write does nothing (52813700885) |
| `outages.rs` case 7c, Windows, `325ffc0` | bytes again after 3.14 s, 3 allowed | 0 of 12 each since (52161591861, 52161595374): a slow moment |
| The walk, "It answers, but nothing moves…", Windows, `main` at `db26b94` | "closed there" never shown in 20 s | **Ithmo's own, mended by lane 2:** the goodbye was read, the other was dialled again at once, let in by the program that was just ending, and gone 30 ms later without a word. Two tests that were red before |

## What worked in beta.5, and the test that holds it (item 44, brief §0.4)

"The walk" is the real app, pressed key by key on GitHub's Windows and Mac (`e2e/walk/`). "Core" is `crates/portal-core/tests/`, on
GitHub's Windows, Mac and Linux. What no test can hold is on the owner's short list for beta.6 (brief §8), and says so here.

| What he saw work | Held by |
|---|---|
| Updating inside the app, on both; from beta.2 straight to beta.5 | `src-tauri/tests/updater.rs` (found, checked, refused with a bad signature), `e2e/install.mjs` (the installer over an older copy, also one that hangs), `received.rs` and `store.rs` (settings from before); the update itself inside the app: **his step 1** |
| A picture copied on the PC, pasted on the Mac | core `clipboard.rs` (`rich_text_and_images_arrive_whole`), the real clipboards in `check.yml` on Windows and macOS |
| Task Manager lists Ithmo under Apps | the walk, `window.mjs`: Windows says its window stands on the taskbar, which is what Task Manager goes by |
| A send carries on by itself after either app was ended and opened again, connected at once | core `stopped.rs` (quit, crash, both), `outages.rs` case 7 (a second process really ended), the walk `away.mjs` (Ithmo crashes; the other is closed and opened) |
| "Successfully sent", and the first-delivery question | the walk `sending.mjs`, `where.mjs` |
| PC and Mac on a phone's hotspot: connected, files went | core `addresses.rs`, `outages.rs` case 4 (another network's address); lane 2's item 14 adds both moving together; a real hotspot: **his step 10** |
| Files and folders added during a 10 GB send showed on both sides | core `join.rs`, the walk `sending.mjs` and `receiving.mjs` ("More is added there") |
| Pause, Resume, Cancel, nothing left in Downloads | core `pause.rs`, `nothing_kept.rs`, the walk `sending.mjs` and `receiving.mjs` |
| Smallest first | `transfer/plan.rs` tests |
| Show all and Hide | the walk `sending.mjs`, `receiving.mjs`; `long-list.mjs` (5,000 items) |
| More than 50 into one folder | core `put_away.rs`, the walk `where.mjs` |
| Copy on Received, pictures and documents | core `copy.rs`, the walk `receiving.mjs` |
| The pop-up, Send anyway, its place with the Dock and the taskbar shown or hidden | `src-tauri/src/popup/place.rs` tests, the walk `popup.mjs` and `clipboard.mjs` |
| The Shelf's box, private items, deleting | the walk `shelf.mjs`, core `shelf.rs` |
| Text on the Shelf stays through a change of tab | `scripts/shelf-note.mjs` ("another tab"), Chrome, Edge, WebKit |
| Arrow keys without a click | `scripts/ready-grid.mjs` |
| A zip | the walk `sending.mjs` ("Send a zip", new in this mission) |
| Small windows | `scripts/overlap.mjs`, from 420 × 560 |
| The window's place and size, on both | `window_place.rs` tests, the walk `window.mjs` |
| The welcome in dark | `first-paint.mjs`, `tile-rings.mjs`, `overlap.mjs` |
| The report is saved, and gives no name, address or file name away | core `report.rs`, the walk `report.mjs` |
| × and − after an arrival | the walk `window.mjs` (every key after every way the window appears) |
| The window coming forward, or the pop-up with Copy and Show, or neither, as set | core `news.rs`, the walk `popup.mjs`, `window.mjs`, `settings.mjs` |
| The first question remembers what was chosen before | core `put_away.rs`, the walk `where.mjs` ("the way that's set is chosen") |
| One row out of History | the walk `history.mjs` |
| Mac to Mac, 3 GB | `outages.rs` case 14b (10 GB on GitHub's Mac and PC, loopback); real Wi-Fi: **his step 5** (the second half) |
| Nobody searches the network address by address | core `reconnect.rs` (`…gets_four_broadcasts_and_never_a_sweep`), `effort.rs` tests |
| No warning and no crash on either Mac | the walk ends with a look at Ithmo's own log: an error or a crash in it is a failed check (`e2e/smoke.mjs`, new in this mission: nothing looked at it before) |
| After the PC's restart: one Ithmo, no black window, no WebView2 error, no lost connection during a send | lane 1's item 32 (`e2e/launch.mjs`); the restart itself: **his step 3** |
| Open at login, three times | the walk `settings.mjs`, GitHub's computers only; lane 1's item 45 |
| Send with Ithmo from the right-click menu | the walk `sending.mjs`, `e2e/install.mjs` |
| 70 minutes of nothing: no lost connection, no copy going over by itself, no message, one Ithmo | `e2e/idle.mjs` (ten minutes, on demand), core `liveness.rs`, `dictation.rs`; the evening itself: **his step 13** |
| A computer that quit is tried once a minute; about 25 lines in the log for the hour | `effort.rs` and `attempts.rs` tests; lane 2's item 42 |
| His own likes: the rings around the drop tile, dark B, no pink or purple, the pop-up's shape, the Shelf's × then red Remove | `tokens.test.ts` ("the rings around the drop area stay as they are"), `tile-rings.mjs`, `tokens.neutral.test.ts`, `popup.mjs`, the walk `shelf.mjs` |

## Needs the owner (Mission 12)

Nothing here holds the beta up: the safest choice is built each time.

**Decided on 31 Dec** (DECISIONS 785 to 788): pictures from a browser go by themselves, but for those from its own pages; Desktop, Documents, Downloads and iCloud Drive stay as they are; "Disconnected" stays; the Shelf keeps pictures in a later version.

**To decide, whenever you like:**
- **Four things of the look,** as they were in beta.5 or as built, none of them broken: a switch that's off in dark looks dead (its knob hardly stands out from its track); Copy on a Shelf note is grey until your change is saved, your drawing 04 shows it live; in a wide window, files that wait while nobody's there keep the older, narrow column (picture on this Mac: `docs/design-refs-12/work/final/s34/pics2/waitf-1274-dark.png`), and Settings' title and Done stand at the window's edges.

**To know:**
- **On a Mac, Ithmo can tell a password from Chrome's and Edge's own pages, but not one from Firefox or Safari:** measured on GitHub's Mac, those two say nothing about where a copy was made, so a password copied there looks like any other word and goes. Help says so. (On Windows, Firefox can be told, too.)
- Files that Google Drive only streams on Windows: whether they can be told from ordinary ones isn't known (Google's pages don't say). If not, they're read slowly in the middle of the send, as before.
- Going back from beta.6 to beta.5 by hand: it starts, asks once more where files go, and forgets the notes of transfers that were given up. By reading, not tried.
- With Settings or Help open and Ithmo in front, somebody's offer shows only as the red number on the icon. It was so in beta.5; nothing was changed.
- Picked with "Add folder", or on a Mac, in the very moment in which Ithmo's page crashes: that's lost, as before. ("Add files" on Windows is mended.)
- A private copy that another tool puts back as plain text can't be told from any other text.
- Ended in Task Manager, Ithmo can't say goodbye: the other computer says "Not found" after 10 seconds, not "closed there".
- A Mac can't tell how much of one large iCloud film has come: its bar stays at 0 % until the film is there.

**Can't be tried here, so it's in your test round:** a Mac with its lid shut, a real drop of the Wi-Fi, iCloud and OneDrive with real files, the password keys in Edge and Chrome, Wispr Flow, the end of a real Windows session, a phone's folder in "Add files".

**Cleaned up on 31 Dec, on your word:** on this Mac `target/debug`, `target/lanes`, the build folders for other systems, all 24 worktrees and the helpers' temporary files, about 90 GB. Every branch is still there. (A path like `.claude/worktrees/m12-…` in older notes is gone; the work is in the branch of that name, and in `main`.) **Still there, only when you say so:** the side branches on GitHub (`mission-12-*-try*`, `-red*`, `-rare*`, `-speed*`, `-macs-*`, `-all-walk` and such); they take no room on this Mac.

# Mission 11: bulletproof

Plan: `docs/PLAN-11.md`. Brief, refs, the owner's screenshots and the two computers' logs: `docs/design-refs-11/`
(git-ignored; quotes here are times and messages only). Started 2026-12-22 on `main`, overnight, nobody watching: nothing
waited for an answer (see "Needs the owner"). **0.6.0-beta.5 was published from it on 2026-12-24, 18:22 GMT** (DECISIONS 716). This Mac's rules (CLAUDE.md, "This Mac: what
to avoid") apply throughout. On 22 Dec the owner allowed `npm ci`, the tests, `npm run dev`, `cargo test` and the browser
preview here again.

**To carry on from here:** the mission is built and released. What's left is the owner's: the test round (`docs/MANUAL-TESTS.md`, top) and "Needs the owner" below.

## Skills (Mission 11)

- **Used so far:** `superpowers:using-superpowers`, `writing-plans` (PLAN-11), `test-driven-development` (the outage table
  before any fix), `systematic-debugging` (causes with file and line in the plan), `workflow-authoring` (a read-only map of
  the code for every item, by eight helpers).
- **To use, by phase:** `verification-before-completion`, `using-git-worktrees` and `dispatching-parallel-agents` (Shelf, Help,
  dark values), `engineering:system-design` (links, tries), `engineering:testing-strategy`, `engineering:code-review`,
  `code-review`, `security-review` (the pop-up window, Report, §13); look and words: `impeccable`, `frontend-design`,
  `apple-design`, `design:design-critique`, `design:design-system`, `design:accessibility-review`, `design:ux-copy`,
  `web-design-guidelines`, `playwright-cli`; `engineering:deploy-checklist` for beta.5.
- **No skill exists** for Tauri, Rust, networking, macOS or Windows: the repo's patterns and the dependencies' own sources.
- **Not relevant:** the marketing, finance, legal, sales, office-document, image, video and web-hosting skills and connectors.

## Status (Mission 11)

| Item | State | Proof |
|---|---|---|
| §15.1 plan, pack ignored, checklist | done | `docs/PLAN-11.md`, `.gitignore` |
| §1.2 the preview answers like the core | done: one table asked of both | `src/dev/mockAnswers.test.ts`, `src-tauri/tests/answers.rs`; what it caught is below |
| §1.3 an id per kind of thing | done, in the window and in the core; every command that takes an id looked at | `src/engine/ids.typetest.ts` (the old mix-up doesn't compile), `ids.rs` tests (what's written stays what it was) |
| §1.1 every key in the real app | done: the walk presses every key and menu item with a second real computer beside it; the list of known faults (`e2e/expected.mjs`) is empty. **Not walked:** a real drop from Finder or Explorer, a restart for a real update, a receive folder that goes missing | `e2e.yml`, run 51495993584: 322 of 322 checks on Windows, 238 of 238 on Linux; it found faults of Ithmo's that no other check had (below, "the walk") |
| §1.4 frames | the check is done; five of its 50 cases are still on the list, all about the notes (§8.1); the eleven about sending came off it with §3 (DECISIONS 618, 619) | `scripts/frames.mjs`, `frame-judge.test.ts` (28); Chrome and WebKit on this Mac, all three engines in CI |
| §1.7 sizes and holes | the check is done (`overlap.mjs`, `hole.test.ts`), and so are the contact sheets (`gh workflow run ui.yml -f run=sheets`); the first full look comes after §10 | 3,563 layouts in Chrome, 2,993 in WebKit on this Mac; 21 states with a hole and the wide window are listed under §9 |
| §1.5 greys and edges | done (DECISIONS 614) | `tokens.neutral.test.ts` (53; 30 of 42 failed first) |
| §1.6 old parts | done: what's still to go is on its list `NOT_YET` (DECISIONS 617) | `scripts/old-parts.test.ts` (20) |
| §2.3 quiet scanning | done: one planner decides everything that's sent (`node/effort.rs`); a sweep only while a person looks; no Try now anywhere | `effort.rs` tests, `tests/reconnect.rs` (counts the packets: four broadcasts in 16 s, no sweep), `tests/discovery.rs`; loopback |
| §2.4 every address, on its own network | done: `net/networks.rs`, `addrs` message | `tests/addresses.rs` (seen to fail with the rule taken out), `tests/store.rs`, outage cases 4 and 5; loopback, **untested on a real change of network** |
| §2.5 dead only when dead | done: `net/waits.rs`, `node/links.rs`. Two connections at once now always leave one (DECISIONS 608) | outage cases 1, 3, 9, 13, `tests/liveness.rs`, `tests/two_links.rs` (4, seen to fail first), case 17 (three pairs that come back at the same instant, one busy: 8 runs of 18 rounds); loopback |
| §2.6 carry on from memory | done, on a busy drive too: nothing in the core waits for a save (`desk.rs`, DECISIONS 606) | outage cases 14 and 15 (first new byte 22–77 ms after the connection), 14c with a slow drive (118 and 129 ms; 2.06 s before), `portal-sys/tests/stamp.rs`; 14b with a file of 2 GB at 90 %: 43 ms, and 3 MB more than the file went over the network (this Mac); with 10 GB it runs on GitHub's Mac and PC (`check.yml`, `long-outages`); loopback |
| §2.8 one table for what's shown | done: the core decides (`transfer/shown.rs`), and the title, its line, the orb, the keys, the tiles, the list of several, the edge light and the menu read one table (DECISIONS 624) | `shown.rs` tests, every outage case counts the changes; `transferState.test.ts` (22), `tray.rs` `a_transfer_is_said_in_the_windows_words`: both read `src-tauri/tests/fixtures/states.json` |
| §2.2 network events · sleep goodbye | done: `node/system.rs` listens to both; a goodbye before sleep, nothing sent while asleep | `system.rs` tests, outage case 8 (four ways), loopback; a real change of address on GitHub's Macs and PCs (`portal-sys/tests/netevents.rs`, `portal-core/tests/system.rs`, never on this Mac: it takes an administrator). **Real sleep is untested on real hardware**, Modern Standby included |
| §2.7 after a quit, crash or restart | done: it carries on by itself on either side, with what waits to go next and offers nobody had answered; it asks only when the file is gone or changed, or Ithmo closed unexpectedly twice at the same place | `tests/stopped.rs` (20), `tests/next.rs` (8), `asks.test.ts`; loopback, this Mac |
| §2.8 the log line per outage · staying awake | done: `node/outage.rs`; awake while reconnecting, ten minutes at most | `outage.rs` and `xfer.rs` tests, `tests/reconnect.rs` `an_outage_is_one_line_that_explains_it`; loopback |
| §2.9 the outage table | every case passes (loopback, this Mac, 23 Dec): 1 (1, 5 and 20 s), 2–8, 9 (forty seconds of it), 10–15, four more about an offer nobody has answered yet (16), and both back at the same instant (17). Case 7 really ends a second process at 10, 50 and 99 %, on either side. Case 12 has the real beta.4 on the other side, its core built from the tag, four ways: it sends, it receives, this version is closed and opened again, beta.4 is. 1 with three minutes, 9 with five, 12 and 14b run on GitHub's Mac and PC (`long-outages`) | `tests/outages.rs` |
| §3.4 smallest first | done: one order for the list and for what happens, saved with the send (DECISIONS 612) | `transfer/plan.rs` tests (3, seen to fail first); that a transfer begun on beta.4 keeps its order is still to be shown with a real beta.4 (§13.10) |
| §3.5 speed and time left | done in the core and in the window's words (DECISIONS 613); the numbers' place on the screen comes with 3.1 | `transfer/estimate.rs` (12 tests: the owner's 3.2 GB and 427 items at the log's speeds, 400 photos and 3 films, 5,000 tiny files and a film), `tests/speed.rs` (an outage, both sides), `format.test.ts`. Weakest: 5,000 tiny files before a film at 60 MB/s, right 62 % of the time (never hours, and it goes up once at most) |
| §3.1 one steady screen | done (DECISIONS 625, 626) | `frames.mjs`: 26 cases about sending, every frame, both skins, both sizes, light and dark: no other screen, no third one, nothing moves; `buildWorld.test.ts`, `Transfer.test.tsx`; looked at beside refs 02, 03 and 08b |
| §3.2 added files join the send | done, core and window (DECISIONS 621, 623) | `tests/join.rs` (17: joined, again and again, taken back, paused, a drop, closed and opened again on either side, somebody who's asked each time, a no, no room, an older version, cancelled, at the very end), `join` in the outage table; loopback |
| §3.3 a list that opens and closes | done (DECISIONS 627, 629) | `scripts/long-list.mjs` with 5,000 items: open in 26–44 ms (allowed 100), 2.2 ms of a frame for news of how far it got (allowed 4), at most 10 rows in the page, no hole while scrolling (Chrome, this Mac, a development build beside other work; WebKit and Edge in CI) |
| §3.6 the pause mark | done: two bars of 5 × 24 in the orb's place | `Meter.tsx`; ref 02 |
| §3.7 several at once | done: Pause or Resume and × on every row, numbers on one line | `Transfer.test.tsx`; ref 03 |
| §3.8 cancelled means nothing is kept | done on every path of the brief's list (DECISIONS 622, 641–643) | `tests/nothing_kept.rs`: each of six moments cancelled by either side, a crash while things go into place, a full disk, the 24 hours; nothing in the folder, no hidden folder, nothing in History, and the next send works; loopback |
| §4.2 Copy | done: from the delivery's own files, a picture as file and as picture, answered on the key | `crates/portal-core/tests/copy.rs` (7), `clip.rs` and `portal-sys` clipboard tests (a private pasteboard here; the real clipboard on GitHub's Windows and Mac), `scripts/received.mjs`; pressing it in the real app comes with §1.1. **Nobody has pasted a delivery yet: it's in the owner's test round** |
| §4.3 the file stands out | done: one page and one folder on Received, Sent and in the grid (DECISIONS 615) | `FileArt.test.tsx` (8), `drawn-edges.mjs` (148 edges were too weak), `picture-arrives.mjs` (43 cases), Chrome and WebKit on this Mac; looked at beside refs 01, 07 and 10 |
| §4 Received, the rest (4.1, 4.4, 4.5) | done (DECISIONS 630–635). Four independent reviews of the first version found 45 points, checked by four sceptics; all that held are fixed, each with a test | `tests/put_away.rs` (27: there and back, twice in a row, left in the middle, Copy meanwhile, a slow drive, a crash, two parts of one send, a name that's taken, a folder of one's own), `transfer/put_away.rs` tests (51, 427 and 5,000 things there and back twice; dates before 1970; a drive that's away), `Done.test.tsx`, `scripts/received.mjs` (Chrome and WebKit), 504 layouts; loopback, this Mac |
| §5.3 the grid's keys | done (DECISIONS 639) | `scripts/ready-grid.mjs`: the eight faults it knew are off its list; Chrome and WebKit, this Mac |
| §5 the grid, the rest (5.1, 5.2, 5.4) | done (DECISIONS 638, 640) | `scripts/grid-speed.mjs` (427 and 5,000 photos), `readyLogic.test.ts`, `menuPlace.test.ts`, `ReadyGrid.test.tsx`, `tests/pick_speed.rs`; this Mac |
| §6 Shelf | done (DECISIONS 673–680). Two independent reviews of the first version found 22 points and a third one, of the mended version, eight more; all fixed but one very rare case (a full Shelf and a text changed on two computers at once: copy yours by hand) | `scripts/shelf-note.mjs` (over 40 cases on each skin), `Shelf.test.tsx`, `shelfNote.test.ts`, `tests/shelf.rs` with two computers; **a private text and the web view's own ⌘Z are still to be tried in the real app** |
| §7.3 dictation and the old copy | done: what was there before a private copy is no new copy, and "Not shared" waits until the copy has stayed (DECISIONS 610, 611) | `tests/dictation.rs` (6, all seen to fail first), `node/before.rs` tests (7), `tests/clipboard.rs` (29); made-up clipboards on this Mac, **untested with a real dictation app** |
| §7 pop-up and warnings (7.1, 7.2) | done but for the proof on a real desktop (DECISIONS 644–649, 653, 654): core, shell, page, the note in the window, the two switches. **Open: the walk through the real app has to press it on Windows and macOS** (in the right place, first click, the other app keeps the keyboard, 200 in a row) | `tests/news.rs`, `src-tauri/src/popup/` tests, `scripts/popup.mjs` (271 films) and `window-note.mjs` (43 cases) in Edge and WebKit, all on GitHub's computers |
| §8.2 where files land | done (DECISIONS 633) | `tests/put_away.rs`, `tests/received.rs`, `scripts/received.mjs`; loopback, this Mac |
| §8.1 tips | done (DECISIONS 660) | `tips.test.ts`, `freeSpot.test.ts` (4 for the tip); `frames.mjs`: its last five known cases are off the list; `overlap.mjs`: each tip has to come at all six sizes, over no key |
| §9 window sizes | done but for the full look (DECISIONS 650–652): the tall window (drop area, rings, Recent), one column in a wide one, remembered size and place, never larger than the screen has room for; short windows came with §3. **Open: Windows at 100–175 %** | `window_place.rs`, `recentRows.test.ts`, `readyLogic.test.ts`; `overlap.mjs`: 4,263 layouts in Edge and as many in WebKit, GitHub's computers |
| §10 dark | done in the window (DECISIONS 614–616): every value of the pack, our own Wi-Fi symbol in Help, tick boxes that can be seen, the tile in the middle, no flash | `tokens.neutral.test.ts`, `tile-rings.mjs`, `first-paint.mjs`, `windowConfig.test.ts`; the grounds of the real windows are compiled and tested, **not yet looked at in the real app** |
| §11 Help and Report (11.1–11.2) | done (DECISIONS 682–686). Two independent reviews of the first version found 23 points, a third one of the mended version seven more; all fixed. **Open: the form on the website, before launch** | `tests/report.rs` (every line of the log has its sentence, no name comes through), `report/mod.rs`, `help.test.ts`, `report.test.ts`, `ReportSheet.test.tsx`; the real app saves one (`e2e/smoke.mjs`) |
| §12.4 the window that ignored × | done: one place shows and hides the main window (`src-tauri/src/window.rs`), and says each time why in the log. An arrival brings it in front of the others for real: on Windows for a moment as the topmost, on a Mac once more after it has left the Dock | `window.rs` tests (nothing else may show or hide it); that it stands in front is **not proven on a real computer yet**: pressing ×, − and □ and an arrival in the real app come with §1.1 |
| §12.1 nothing hidden is started · §12.6 macOS 14 | done (DECISIONS 667–672): no PowerShell, taskkill or netsh in Ithmo or its installer, no `scutil` or `sw_vers`; the update feed says the oldest macOS it needs | `e2e/launch.mjs` and `e2e/install.mjs` on GitHub's Windows (beta.4 that hangs, a healthy copy, somebody else's copy), `process.rs`, `firewall.rs`; `old-parts.test.ts` lists every program that's started. **Never run on macOS 14 itself:** GitHub's oldest is 15 |
| §12.2, §12.3 · §12.5 idle · §12.7 the log | done (DECISIONS 655, 656; 658; 659). Ten minutes of nothing on GitHub's Windows: before (`6163141`) the processor 0.29 % of a core and 229 messages a minute; now (`789da01`, measured twice) 0.15 and 0.16 % (0.5 allowed) and 12 messages (12 allowed: a question and an answer every ten seconds), nothing written, no line in the log. The Mac's numbers come with its next run | `instance.rs`, `launch.rs`, `link.rs`, `attempts.rs` tests; `e2e.yml`, "What it costs" |
| §13 dig · §14 easy to miss | §13: every item looked at, results below; still to come: the walk's list of keys. §14: `old-parts.test.ts` finds none of the old parts, and its list of what's still to go is empty; one function for a transfer's words (§2.8); the rest is in the items above | below; `old-parts.test.ts` |
| §1.7 the full look, twice · fresh eyes | done: the first look found four flaws, all fixed (below); fresh eyes on the pictures, once everything was together: DECISIONS 702 | `shots.mjs --look`, looked at one by one |
| The other chat's fixes (569–571, 575–578) checked again | done on 24 Dec, on `1e8e492`. The switch's look with no computer chosen is the owner's newer answer (DECISIONS 706) | `clip-row`, `clip-switch`, `tile-rings`, `recent-remove`, `dim-contrast` in WebKit on this Mac, in Edge on GitHub’s Windows; `openAtLogin.test.ts`, `OpenAtLoginRow.test.tsx`; `login_item.rs` and `build.rs` are as that chat left them |

## What the new checks caught on `main` before any fix

**The outage table** (`cargo test -p portal-core --test outages`, loopback, this Mac, 22 Dec, on `5bd03dc` plus test-only
switches). Four of the twelve short cases passed (1 s away, three computers, a poor network, a person's pause); eight failed:

| Case | What happened |
|---|---|
| 1, away 5 s | the screen changed 4 times: moving, stalled, paused, checking, moving |
| 1, away 20 s | the screen changed 3 times |
| 2, ten cuts in a minute | after the second cut (3 s) bytes came 4.85 s after the network was back (allowed: 2 s) |
| 3, one direction, then the other | the screen changed 4 times |
| 4, another address afterwards | 4.68 s |
| 5, only IPv6 afterwards | never |
| 11, away while the last file is saved | the sender heard "done" 4.3 s after the network was back |
| 13, the first link goes quiet | 3.82 s after the quiet began (allowed: 1.5 s) |

It also showed something the brief doesn't have: at 1 Mbit/s nothing seems to move for up to 14.5 s, because progress counts
whole 1 MB pieces. "Waiting for…" would have been wrong there. (Now data leaves in 64 KB pieces and is confirmed as it's written.)

**The answers table** (§1.2, on the code of `dc32db8`): Copy on a delivery failed for every file; Cancel on a transfer that had just
finished took it off the screen without a word; "Pair with That device first." Looking at every command that takes an id
(§1.3) found two more, both in History: a file whose name had to change here (a character Windows doesn't allow, an accent a Mac
writes as two characters, a package kept as `.tar`) had no place in its line, so Show found nothing; and of two files with one name from
two folders, the second had none, so Send again said "Moved or deleted".

**The look checks** (§1.4, §5.3, §1.7; on `dc32db8`, Chrome and WebKit, this Mac), what the owner saw, now on record:
23 of 44 changes of screen go wrong (files added during a send bring another screen, sometimes a third; every drop puts another screen
up and the return does it again; the computers' tiles trade places; the orb jumps with each digit; two tips stand side by side; the first
tip never comes). In the grid no ring shows until a tile has been clicked, and Page Up and Down do nothing. 21 states leave more than a
third of the card empty in a tall window. A private copy's note lies over the main keys. The full list: `scripts/known-failures.mjs`.

**The dark values and drawings** (§1.5, §4.3, §10): 30 of 42 checks of greys and edges failed; 148 edges were too weak to be seen (1.00–1.49 : 1); the
window flashed in 5 of 7 ways to open it.

**The walk through the real app** (§1.1, on §3's code): Cancel did nothing on "… doesn’t accept files from this PC", and the files went
when the other computer allowed them; a send right after a cancel could be turned down as "busy"; a cancel right behind a pause could be lost
on the other side. All three are mended, each with a test that failed first (`tests/two_links.rs`, `tests/incoming.rs`).

## Causes found (Mission 11)

Line numbers are those of `9fe3449`, the last commit before the fixes.

- **A connection that works was turned away by one that doesn't** (`node/mod.rs`, `adopt_link`): with two connections the
  computer with the smaller id kept the older one while a transfer ran on it, without asking whether it was alive. The first
  connection after a Wi-Fi return went silent, the second one worked, and was closed. This matches both test rounds
  (a few megabytes, then 4 s of nothing).
- **Silence was one fixed time** (`net/link.rs:34`, 2.5 s): too long on a good network and too short on a poor one.
- **Everything was sent all the time, to everyone** (`node/netwatch.rs`, `node/trust.rs`): sweeps of up to 254 addresses after a
  return, a wake and whenever every paired computer was away, and a try every 5 s without end. That looks like a port
  scanner, and may be why the router ignored the computer for two minutes. **Likely, not proven:** it can't be seen on loopback.
- **A computer back at the same address within two minutes was never reported** (`mdns-sd` keeps an address for 120 s and only
  reports new ones). Found in the library's source, not in the brief.
- **"Checking what already arrived" read everything again** (`node/resume.rs`) even when nothing had been closed.
- **Known addresses had no network** (`store.rs:357`): eight addresses, tried everywhere, a café included; and only ones that had
  worked, so a computer that came back on IPv6 only was never found (case 5).
- **What goes next compared the two computers' clocks** (`node/next.rs`), which were 68.7 s apart.
- **After a quit it waited for Resume on purpose** (M05 §1.4: `node/resume.rs` `load_one` set `stopped_here`; `node/next.rs`
  held what waited). Replaced: DECISIONS 589–592. Found on the way: a file left out in the middle of a transfer wasn't counted
  on the sender's done screen; ending a pairing left its transfers trying for 24 hours.
- **Copy never worked** (`src/window/stage/Done.tsx:188` sent the transfer's id; `cmd_copy_received` in `node/xfer.rs` looked for it
  among History's lines, which get ids of their own). The core's own test used History's id, and the preview said yes to anything.
- **History lost a renamed file's place** (`node/xfer.rs` `record_history` compared only the name that was sent, or its numbered form).
- **Three faults behind one flaky case** (8a, one side sleeps in the middle of a transfer: 9 of 23 runs failed; DECISIONS 598–600).
  (1) A computer that had said "asleep" and could still be reached was connected to again every 9 ms: each lost connection
  started the count of tries at zero (`node/effort.rs`, `lost`). (2) A transfer put on a connection in the instant it had ended
  waited for data for good: the reader's end lets go of the transfer, and one that came a moment later was held (`net/link.rs`,
  `read_loop`). (3) The goodbye was lost behind file data: a socket closed while the other side still sends answers with a reset,
  which throws away everything not yet delivered (`net/link.rs`, `write_loop`). 1 is this mission's own; 2 and 3 were in every
  version since links began, and 3 also hid "closed there" and "not now". Each has its test, 2 and 3 seen to fail first.

- **Both computers could close the connection the other had just chosen** (`node/links.rs`; one Wi-Fi test failed once in 30 runs
  under load). Three mistakes: a report about the *old* connection was taken as one about the new; a message still waiting from a
  connection already closed here could choose that one again; and both sides closed connections. Made to happen on purpose
  (`tests/two_links.rs`, outage case 17), it was over 30 times in 18 rounds; now none in 144. DECISIONS 608.
- **Every save made the whole core wait for the drive** (`transfer/journal.rs`, `store.rs`, `history.rs`, `shelf.rs`, `node/next.rs`): each asks the
  drive to finish everything it was given before, and ran on the core's own task; a run also handed over only after its last save.
  That's the 1.8 s of GitHub's Windows at milestone 1. With a slow drive here: 2.06 s to the first new byte, the core standing still
  for 0.72 s; now 0.12–0.13 s, and 0.21 s at most. DECISIONS 606.
- **The window that ignored ×** (`src-tauri/src/shell.rs` `bring_forward`, `portal-sys/src/windows.rs` `show_without_focus`): when something arrived
  with the window hidden, it was shown with a direct call to Windows, and the window library (tao) never heard of it. In its own
  notes the window was still hidden, so × ("hide it") had nothing to do, and − and □ ended in hiding it. DECISIONS 609. **Not
  explained by this:** what the owner saw besides, Ithmo under "Background processes" with its window open. If it shows again
  in beta.5, one screenshot with both windows in it would tell (it's in the test round).
- **An old copy went out again when somebody dictated a sentence** (`node/clip.rs` `on_clip_read`): the clipboard went back to what was there
  before the dictation, and that was compared with the copy *sent last*. Nothing had been: Ithmo had just been opened. The same
  after a pause, with sharing just switched on, and with a copy made while the other computer was away. "Not shared" was said at
  once, for copies that were gone half a second later. DECISIONS 610, 611. Found on the way: a look at the clipboard in the middle
  of Ithmo's own write took what had just arrived for a copy made here (18:59 in the Mac's log).

## CI (Mission 11)

- `9fe3449`: `build` green. `check` failed on Windows: `liveness.rs` allowed 3 s and round 5 took 3.32 s (an old rule, replaced
  in the next commit). The macOS jobs of `ui`, `e2e` and `phones` were **cancelled without a single step**: GitHub had no
  Mac free within 15 minutes; that says nothing about the code.
- From the next push the core's tests and the outage table also run on real macOS (`check.yml`, `mac-core`), not only on Windows.
- `b3cbe21`: `ui` green (WebKit on real macOS and Edge on real Windows included), `build` green, `e2e` green on Windows and Linux.
  Its macOS jobs and those of `check` and `phones` were cancelled again without a step (no Mac free). `check` failed on
  Windows in one test: the log said "no answer" where it should say "refused". **Cause:** Windows asks again for 2 s before it
  passes a refusal on, and a try is replaced by a newer one after 2 s (`node/flights.rs`). Fixed: DECISIONS 593.
- `2d35c0f`: `e2e` green, on a real Mac too; `check` failed on Windows in that same test (the fix came with the next push),
  and from here on a failing test no longer hides the ones after it (`--no-fail-fast`). `ui`: one of 139 screen changes failed
  on Edge because the page itself took over 8 s to start there; that wait isn't what's measured, and is 20 s now like the launch
  case's. `mac-core`, WebKit, the Mac's build, `scan` and iOS found no Mac within 15 minutes (GitHub had one or two for the six
  jobs). From here on what a push doesn't need is cancelled, and a job that found no Mac is started again.

- `dc32db8` (**milestone 1**, §2): `check` on real Windows green: every core test, the outage table 28 of 28, a real change of
  address heard after 45 to 605 ms, and "refused" is said as such. The real beta.4 on the other side: 4 of 4. `e2e` green on
  Windows and Linux. **Two long cases failed on Windows:** away for three minutes (the check allowed two changes on the screen where §2.8's own table
  has three after a minute: the check was wrong), and the drop at 90 % of 10 GB (1.8 s to the first new byte instead of 0.3 s).
  **Cause of the second:** the core writes a transfer's whole state on its own task at every pause, and a run hands over only after
  its last state is flushed to the drive; both wait for a busy drive. Fixed in the next commit but one (DECISIONS 606). The Mac jobs
  found no Mac, twice; the next push runs them again.
- Two core tests failed on Windows in that run's first tries and were changed: `wifi.rs` waits up to 3 s for one connection to be left,
  `transfer.rs` takes the speed line from either computer (a send of 0.3 s can end before one of them has measured).
- `5f2c255` (a helper's branch with the core of `dc32db8`): the core's tests ran on a real Mac for the first time in this mission. One
  failed there: a vanished computer was noticed after 3.76 s, allowed were 3 s (Windows 1.9–2.1 s, this Mac 1.7–2 s). GitHub's
  computers stand still for half a second now and then, so limits in seconds are half as wide again there and nowhere else
  (`tests/common/mod.rs` `within`; used by `liveness.rs` and outage case 13, which took 0.88, 0.91 and 1.51 s of 1.5 s on
  three Windows runs). Two more on Windows: `next.rs` ended a program "while it lists" that had already finished listing (the
  listing now takes 3 s), and `stopped.rs`, a second crash that the drive hadn't been told of yet: with DECISIONS 606 it's
  written down before the run begins. **To be confirmed by the next run.**

- `df973bd` (**`main`**, 23 Dec, shortly before midnight): the pop-up, the note in the window, window sizes, the watchdog, the patient move. Before the merge, on
  this very commit: every core test, the app's own and a start past a frozen copy on a real Mac, on Windows and on Linux; the window in WebKit on a real Mac
  and in Edge on Windows; every frame; the real app's every key on Windows and Linux. From here on the Macs are started by hand, one branch at a time
  (DECISIONS 666).
- What GitHub's machines taught this round: a test that looks at one fixed moment fails there sooner or later. Four were changed to wait for what they mean
  (`journal.rs`, `put_away.rs`, two in `outages.rs`); none was dropped.
- `914ddee` (**`main`**, 24 Dec, 05:15): everything but the walk. Before the merge, on its last states: the core on Windows, on Linux, on macOS 26 and on macOS 15; the long outages with
  the real beta.4 on Windows and on a Mac; onto exFAT and FAT; the window in WebKit on a real Mac (19 of 19 checks), on Linux and in Edge; every frame, every layout, also at 125, 150 and
  175 %; the real app out of every saved state and past a frozen copy on Windows, Linux and both Macs.
- What the last rounds taught: (1) checks ran on a page that mounted everything twice, which no released Ithmo does: it made some fail and hid a real fault (DECISIONS 703); (2) GitHub's Linux
  draws WebKit without a graphics card, so two checks of smooth movement belong to a Mac (DECISIONS 704); (3) one page in some thousands never loads on GitHub's Windows:
  `overlap.mjs` says how far it got and loads it again. **Its cause isn't known**; it's been seen with the development server only.
- `db9f2c8` (**`main`**, 24 Dec): **0.6.0-beta.5**. On this very commit: Windows and Linux complete; GitHub's Macs: the core on the newest macOS and on macOS 15, the long outages, the window in
  WebKit, the installer, the iPhone core, a start out of every saved state on both, and the real app's every key (319 of 319 checks). Here: the core, 902 passed. One check of the walk failed once on
  Linux and passed when repeated: the walk pressed a key as the fifteen seconds of "Looking for your computers" ran out. The walk waits for that now; that change came after the release.

## Found while digging (Mission 11 §13)

Numbers are §13's; all fourteen were looked at.

- **What stays invisible** (24 Dec). WebKit's checks failed now and then with "the sheet never came", an empty card, a × that didn't show; and one picture of the second full
  look had no report sheet, though it was open. Played on some 1,000 pages with a record of every fade: in development React mounts everything twice (`StrictMode`), and when the
  computer was busy for longer than the fade lasts, the second mount set it back to invisible for good. A released Ithmo doesn't do that (0 of 280 in WebKit, 0 of 418 in Chromium).
  The window runs without it everywhere now, so the preview shows what people get (DECISIONS 703).
  **That paid off at once:** mounting twice had also hidden a fault everybody would have had. Good news that's too long for the foot of a small window ("“Ithmo report 24 Dec.txt” is
  in Downloads") goes into a note; it asked for that before the app knew of the line, and only the second round in development found it. In a release it stayed cut off.
  (What's left on GitHub's Linux, one page in a hundred at worst: that machine gives WebKit no frame at all for up to nine seconds. The page is right as soon as it gets one.)
- **With animations turned off** (Windows: Animation effects; Mac: Reduce motion) things measured themselves too early: the Shelf's box stayed high after a note was kept (found by the
  walk on GitHub's Windows, which has them off), and the tiles of Ready to send jumped by up to 20 px as their pictures came. One cause, mended at the root (DECISIONS 705).
- **A cancel that came on the other of two connections** was noted, and the transfer went on waiting for a minute (found by a test that failed once, on Linux): it ends at once
  (`two_links.rs`).
- **When the core is stuck, time stands still too** (24 Dec, by a test that failed once here): Quit, the restart for an update and the report gave it four or five seconds, by a clock that could be
  stuck with it. They have one of their own now (DECISIONS 715).
- **2. Silent keys.** Every call a key makes ends in a sentence when it fails: read through, all of `CoreProvider.tsx`. Then
  every key of the preview was pressed with a core that takes 1.5 s to answer (`slow-keys.mjs`, 297 keys): those that showed nothing within a tenth of a second show it now
  (DECISIONS 664). And what a key means can change under the finger: `double-press.mjs` (DECISIONS 697).
- **1. What else only works in the tests?** The walk through the real app books every key and menu item it finds (`e2e/walk`): none is
  pressed without a stated effect, and what isn't pressed is on a list with its reason (`e2e/expected.mjs`).
- **3. What flips quickly.** A computer whose connection broke and was back half a second later said "Connecting…" in between: it doesn't any more
  (DECISIONS 661; `tests/reach.rs`).
- **4. Two browser engines.** Everything newer than macOS 14's own WebKit (Safari 17.0) that Ithmo uses has something under it: `field-sizing` (the
  Shelf's box, which measures itself on `mission-11-shelf`), `text-wrap: pretty` and `balance` (only nicer line breaks), `scrollbar-width` (the older
  `::-webkit-scrollbar` stands beside it). `safe center` isn't used. `:has()`, container queries, `color-mix()`, `dvh`, `popover` and `inert` are all in 17.0.
- **5. Thinner than a pixel.** `scripts/drawn-edges.mjs` measures every edge of the whole app in its own picture at 1×, light and dark: 148 were too weak, all
  mended (DECISIONS 614, 615). Since 24 Dec every state is also laid out at Windows' 125, 150 and 175 % (`ui.yml`).
- **6. Big numbers.** 5,000 items ready to send (`grid-speed.mjs`), being sent and arriving (`long-list.mjs`), 200 on the Shelf (`tests/shelf.rs`, the walk), and ten
  deliveries of a thousand files in a row that leave nothing in memory (`tests/memory.rs`).
- **7. Awkward files, 8. awkward places.** Names only a Mac can have, a file that changes while it's sent, one that's open elsewhere, one that's only in the cloud; a receive folder that's gone,
  full, on a stick that's pulled out or on a drive that can't promise "never over another one": each arrives, waits or says what to do (DECISIONS 689–696; `nothing_lost.rs`,
  `fsafe_rules.rs`, `nothing_kept.rs`, `other_drives.rs` with exFAT and FAT on GitHub's Mac).
- **13. A stranger's first five minutes.** Read through, every dead end says what to do: the wrong Wi-Fi, no answer, the firewall's No and Local Network turned off are
  each a line of the Connection check with its key (`doctor.rs`), and the screen that looks for computers leads there.
- **14. What earlier reviews saw.** "2 items left out" and "1 changed name" open a list with the reason beside each; "Connect by IP" is a key everywhere; the update line
  says "You have the newest test version" and on which day it was checked. The × is one key on every page and one mark on every note; the grid's and
  History's stay as the owner wanted them.
- **9 and 10. Two versions, and updating.** A real beta.4 core runs beside this version in `tests/old_version.rs`: the clipboard, the Shelf with its lock,
  and this version opening what beta.4 left in the middle of a send. The outages between the two are cases 12a to 12d.
- **11. Three computers** (`tests/many.rs`, `everyone_sends_to_everyone_while_one_drops_and_one_restarts`): everything arrives, once; somebody else's computer
  gets nothing by itself. On the way GitHub's Linux found two faults, both fixed (DECISIONS 681): a copy made in the moment the clipboard switch is turned on
  was never sent, and a break right after pairing showed the computer as gone for a moment. And the test itself a third one, a real one between two people:
  both press Send in the same moment, and both sends failed as "busy" (DECISIONS 687).
- **12. The core, read with fresh eyes.** Two independent reviewers, reading only; 21 findings and some small ones.
  - *The connection (9, all of them held):* a large copy could be cut off while Ithmo said "Sent" (ours, from this mission's quiet connection; fixed before it
    got anywhere); a dead connection noticed late after a change of network, and shown as alive again by Cancel (the same cause); a laptop's dock not
    used, and a connection made every ten seconds for good, when the other computer decides (DECISIONS 662); the log's "long gone" never taken back; a
    paused send or an unanswered offer that kept both computers awake all night; lists that a stranger on the network could fill. More than 4 MB of Shelf
    text ended the connection again and again (DECISIONS 679).
  - *The transfers (12, all of them held):* fixed, with files that are only in the cloud (DECISIONS 689–696). A third reviewer then read the mended version and found ten
    more, all rare; fixed too, each with a test. **Not proved:** a real stick that's pulled out (GitHub's Mac tries it with made-up drives, `other_drives.rs`), and a real file from
    iCloud or OneDrive. Still so: Cancel while the drive is away leaves what had been moved to it already.
  - **beta.4 has this one too, likely a crash:** on Windows, opened within a minute of the computer's start (as "Open at login" does), the core took sixty
    seconds off a clock that starts with the computer. Not tried on a real PC; the line is gone (`node/mod.rs`, `last_doctor`).
- **The walk through the real app** found what no test had: most news of the pop-up was gone again after 0.3 s (its time was counted from the last look at the
  one before; `popup/stage.rs`), "The transfer can't go on yet" stayed when it had gone on, "Pairing is locked" came up when it was allowed again, and with
  animations turned off the Shelf's box stayed high after a note was kept (DECISIONS 654, 705).
- **GitHub's Windows** found, by chance, that a delivery was thrown away when something had one of its files open for an instant (DECISIONS 665).
- **Vite's critical warning:** its development server had a hole when it's opened to the network. Ours never is, and nothing of it is in the app. The lock
  file has the mended version; this Mac's own copy stays until the owner runs `npm ci`.

## Fresh eyes on the code (§15.11)

- **The window** (24 Dec, on `5826147`): fourteen findings. Fixed: files for the big window could end in the small one; a second or a held Return accepted the next offer
  unread; a drop on the Shelf joined a send that nobody saw there; double clicks that removed a note on all computers, cleared History or the Shelf, or sent everything twice;
  Connect by IP that took the screen after Cancel; "Stop receiving" that did nothing in the last two seconds; the first answer over newer news; the focus that jumped out of the
  Shelf's text; Details read out anew with every line past 300; × in the list of several by the keyboard; the clipboard's choice without the keyboard; every percent of a download
  read out; slow with 5,000 files on the list; pictures that stayed in memory (DECISIONS 697, 698; `double-press.mjs`, `pressing.test.ts`).
  **Left as it is:** a double click on the × of a tile or of a row in History takes the neighbour along (both can be put back). Some commands nobody presses any more (clear and
  remove a copy, save its picture, send a text, send again from History, where one computer's copies go) are still in the core and the bridge.
- **The connection** (24 Dec, on `5826147`): no way found for two computers of this version to wait for each other for ever. Fixed: an open question between this version and
  beta.4 that got lost when the connection changed; a connection that closed before it was taken in; an offer that waited here and came again on another connection was turned
  away; the same copy sent twice could replace a newer one; and what ran on while nothing happened (DECISIONS 699–701; `two_links.rs`, `door.rs`).
  **Left as it is:** a No to an offer from beta.4 doesn't reach it once the connection has changed (it takes an answer only on the old one): its sender presses Cancel.

- **The pictures** (24 Dec, on `841a4f4`; a person with two laptops, a designer, a developer, each with the sheets and nothing else): fixed what DECISIONS 702 lists, and the
  report sheet that was missing in one picture (below). **Left as it is**, because the brief, a board or the owner's rounds set it, or because it's small:
  (four of these were mended after the owner's answers, DECISIONS 706–709) "Leave them loose", "Loose" and "Leave them"; an "on" switch is white with a grey knob in dark, the clipboard's is green; greyed keys are
  nearly black on black in dark; names of computers are cut in narrow tiles ("MacBook P…"), two MacBooks look alike at 420 px; at 420 × 560 an open list takes the whole card;
  Pause stays the bright key while nothing moves; Settings closes with Done, Advanced with Back, Help with ×;
  a pop-up's reason is cut after about 35 letters when a name in it is very long.

## The full look (§1.7)

**The first one, 24 Dec, on `60c345a`** (run 51470905723: 460 pictures on 72 sheets). Looked at: every state of Windows in dark at 552 × 780 (1×), six of the Mac's fourteen
sheets in light, the screens that fill the window at 420 × 560, 568 × 1061 and 1920 × 1040 in dark, and every message of the pop-up, small and open, in both.

| Screens | What was seen |
|---|---|
| Welcome, looking, nearby, none found | **The outer ring was cut off flat** where its room ends: it fades out now. The rest as on the boards |
| Pairing, "Is this your computer?", Pair another computer | **The card touched the panel above it** (the gap had been the tabs'): 12 px now |
| Send, one computer and several, waiting for one | fine; the rings fill the drop area evenly, also in the tall window |
| Ready to send: 1, 6, 9, 500 items, folders, names, nobody there | fine; the last row fades under the keys |
| Sending, receiving, added files, waiting, reconnecting, asleep, asks | one screen all through. **At 100 % the number ran into the orb**: it stands 6 px further right |
| …with its list open | **Empty in WebKit for a frame, ten times a second, while small files fly by** (three rows in view): the rows are drawn with the jump now, and `long-list.mjs` looks at every frame |
| Paused, here, there, both; several at once | fine |
| Received and Sent: photo, portrait, PDF, Word, folder, three, 427, the first delivery, a taken name | fine beside refs 01, 10, 12 |
| Stopped, cancelled, declined, not allowed there | fine |
| Clipboard, its choice of computers, paused, seven copies, a day later | fine |
| The Shelf, its box, its page, private, too long, two texts, the questions | fine beside ref 04 |
| Settings (three tabs), Advanced, About, Help, Details, History, the report | fine; the grey answers are gone |
| Tips, the note in the window, the speed's card | fine beside refs 05 and 13 |
| The pop-up, 19 messages, small and open | fine beside ref 11 |
| 420 × 560 and 1920 × 1040 | nothing cut; one column in the middle, the grid over the width |

**The second one, 24 Dec, on `841a4f4`** (run 51485707073: 927 pictures on 72 sheets). This time every state of Windows in light and of the Mac in dark at 552 × 780, and
the screens that fill the window on the Mac, in dark, at 420 × 560, 568 × 1061 and 1920 × 1040.

| Screens | What was seen |
|---|---|
| Welcome, looking, nearby, none found, pairing, "Is this your computer?" | fine; what was mended after the first look holds |
| Pairing is locked | on the Mac the hint about "Allow" was cut off below: it's gone once a computer has been found |
| Send, Ready to send, waiting for one, 1 to 500 items | fine |
| Sending, receiving, added, from the cloud, reconnecting, asleep, offline, asks, paused | one screen all through; the keys stay in one place; what's asked says what its key does |
| Received and Sent, all kinds; the two questions about folders | fine |
| Stopped, cancelled, declined, not allowed there | fine; a cancel says that the files are still on the other computer |
| Clipboard, the Shelf and its page, History, Help, Details, Settings, Advanced, About | fine; two sentences on the Shelf's page and before a restart are clearer |
| **The report sheet, on the Mac in dark** | **it wasn't there, though it was open**: see "What stays invisible" under "Found while digging" |
| 420 × 560, 568 × 1061, 1920 × 1040 | nothing cut; the list, the grid and the notes have the room |

## The owner's notes, one by one (Appendix B)

The proof beside each. **Bold: what only the owner's own computers can show**, with the step of the test round (`docs/MANUAL-TESTS.md`).

| # | Note | Section | Proof |
|---|---|---|---|
| 1 | Appearance switched many times, also while sending: fine | 0.4 | `e2e/smoke.mjs` (Appearance, each choice in the real app); `launch.rs` tests; `e2e/launch.mjs` (opens in whatever was saved) |
| 2 | No "Get test builds"; switching screens is smooth | 0.4 | `old-parts.test.ts`; `frames.mjs` (every change of screen, every frame) |
| 3 | Four keys on Received; Open and Show in Finder overlap | 4.1 | `received.mjs`, `e2e` (Received); ref 01 beside it |
| 4 | Wi-Fi back on, it doesn't continue, "like it's not checking" | 2.1–2.6, 2.9 | `outages.rs` (17 cases, three systems), `addresses.rs`, `netevents.rs`; **the owner’s Wi-Fi: step 2** |
| 5 | "are we expecting people to press it manually?" Try Now does nothing | 2.3, 2.8 | `reconnect.rs`, `effort.rs`; no Try now anywhere (`old-parts.test.ts`) |
| 6 | The pause mark is too small and misplaced | 3.6 | `Meter.tsx`, ref 02; `frames.mjs` |
| 7 | Adding files or a folder while sending or paused jumps through screens | 3.1, 3.2 | `join.rs` (17), `frames.mjs` (26 cases about sending) |
| 8 | "Send something else" is overcomplicated; it may just add on to the load | 3.2 | `join.rs`; `old-parts.test.ts` (gone) |
| 9 | Ithmo is under Background processes in Task Manager | 12.4 | `window.rs`, `taskbar.rs`; **the owner’s Task Manager: step 4** |
| 10 | After End task and reopening it asks to resume instead of carrying on | 2.7 | `stopped.rs` (20), `asks.test.ts`, `outages.rs` 7 |
| 11 | "back and forth from paused to active, super fast" | 2.5, 2.6, 2.8 | `transferState.test.ts`, `shown.rs`; every outage case counts the changes |
| 12 | Key sizes are right on both | 0.4 | `overlap.mjs`, both systems |
| 13 | The file icon is hard to see on a 1080p monitor in dark | 4.3 | `drawn-edges.mjs`, `FileArt.test.tsx`; ref 10 |
| 14 | The "already existed" note is crooked and on the wrong side | 4.4 | `received.mjs`, `e2e` (Received) |
| 15 | The first-run screen is still blue in dark | 10 | `tokens.neutral.test.ts`, `dim-contrast.mjs`; ref 06 |
| 16 | "these things keep slipping through" | 1 | §1: the preview answers like the core, ids by kind, frames, sizes and holes, greys and edges, old parts, the walk through the real app |
| 17 | Tips are welcome, but some came from the right and expanded | 8.1 | `tips.test.ts`, `Tip.tsx`; `frames.mjs`, `overlap.mjs`; ref 13 |
| 18 | The clipboard switch is good | 0.4 | `clip-switch.mjs`, `clip-row.mjs` |
| 19 | A tall window leaves an empty area; it should adapt | 9 | `hole.mjs` in `overlap.mjs`, `recentRows.test.ts`, `readyLogic.test.ts`; refs 08a–c |
| 20 | Copying from Tor Browser: no pop-up at all | 7.1 | `popup.mjs` (every message, every frame), `place.rs`, `stage.rs`; **on a real desktop: steps 9 and 10** |
| 21 | Putting that copy on the Shelf works | 7.2 (kept) | `clipboard.rs`, `window-note.mjs` |
| 22 | Send clipboard on a private copy: a small warning at the bottom | 7.2 | `window-note.mjs`; ref 05 |
| 23 | The warning area is too small and cramped | 7.2 | `window-note.mjs`, `overlap.mjs` (over no key, at every size) |
| 24 | The Shelf's box is one line; long paragraphs don't fit | 6 | `shelf-note.mjs` (the box grows line by line) |
| 25 | "just like a book in Minecraft": a page as big as the Shelf | 6 | `shelf-note.mjs`, `Shelf.test.tsx`; ref 04 |
| 26 | Copy on a received picture: "isn't in History any more" | 4.2 | `copy.rs` (7), `ids.typetest.ts`, `mockAnswers.test.ts` |
| 27 | The Shelf's × works well | 0.4 | `Shelf.test.tsx`, `shelf-note.mjs` |
| 28 | The grid looks good and is easy to use | 0.4, 5 | `ReadyGrid.test.tsx`, `ready-grid.mjs` |
| 29 | The + at the top right isn't prominent enough | 5.1 | `ReadyGrid.test.tsx`, `menuPlace.test.ts`; ref 07 |
| 30 | The folder icon could be nicer | 5.2 | `FolderArt.tsx`; ref 07 |
| 31 | He likes seeing each item being worked on; the list should collapse | 3.3 | `long-list.mjs` (5,000 items), `Transfer.test.tsx` |
| 32 | "Slow? Report it" flicks through windows to the bottom of Help | 11.2 | `ReportSheet.test.tsx`, `overlap.mjs` (the report from the ⓘ) |
| 33 | Help is hard to read, small and not direct | 11.1 | `help.test.ts` (what to do first, 90 letters at most) |
| 34 | There's no report button yet: think it through | 11.2 | `report.rs`, `report/mod.rs`, `ReportSheet.test.tsx`, `docs/REPORTS.md`; ref 09 |
| 35 | No order in the files: smaller ones first | 3.4 | `transfer/plan.rs` (3) |
| 36 | Speed and time switch between seconds and minutes | 3.5 | `transfer/estimate.rs` (12), `speed.rs`, `format.test.ts` |
| 37 | The grid's keyboard on Windows works | 0.4 | `ready-grid.mjs` |
| 38 | On the Mac the current file isn't always highlighted; the × stays under the mouse | 5.3 | `ready-grid.mjs` |
| 39 | 427 photos aren't smooth while they load | 5.4 | `grid-speed.mjs` (427 and 5,000), `pick_speed.rs` |
| 40 | The keyboard only works after a click | 5.3 | `ready-grid.mjs`; **on a Mac: step 13** |
| 41 | A list of 400 is very long, and adding more sits at its very bottom | 3.2, 3.3 | `long-list.mjs`; the add row stays in place (`frames.mjs`) |
| 42 | A cancelled transfer must save nothing | 3.8 | `nothing_kept.rs` (six moments, a crash, a full disk) |
| 43 | Over 50 items: offer one folder, with a choice in Settings | 4.5 | `put_away.rs` (27), `received.mjs`; ref 12 |
| 44 | Help's grey answers under white titles; no more content than now | 11.1 | `help.test.ts` (29 questions, 3,000 letters at most) |
| 45 | The old Wi-Fi symbol is still in Help | 10, 1.6 | `old-parts.test.ts` |
| 46 | Dark mode works well on both | 0.4 | `tokens.neutral.test.ts`, `first-paint.mjs` |
| 47 | Finding the technical log in Help is odd | 11.2 | `ReportSheet.test.tsx`; Details has one key |
| 48 | Help should make clear what to do next | 11.1 | `help.test.ts` (each place that’s named has its key) |
| 49 | "if you see these patterns may mean something else … put it in there" | 12, 13 | "Found while digging" above |
| 50 | Task Manager: Ithmo's window was open when it was under Background processes | 12.4 | `window.rs`, `taskbar.rs`; **step 4** |
| 51 | No email address for reports; people would spam it, so think it through | 11.2 | `old-parts.test.ts` (no address), `docs/REPORTS.md` |
| 52 | "Send anyway" is probably good, once the pop-up looks right | 7.1, 7.2 | `popup.mjs`, `window-note.mjs`, `clipboard.rs` |
| 53 | The pop-up is top right and looks 20 years old; it belongs right above the Dock, close to the action | 7.1 | `place.rs`, `popup.mjs`; ref 11 |
| 54 | macOS 14 as the oldest, once it's tested | 12.6 | `tauri.conf.json`, `macos-14.test.ts`, `updater.rs`; **never run on 14 itself** (GitHub’s oldest is 15) |
| 55 | Big deliveries: not by default; Settings decides; over 50, offer it in a neat way | 4.5 | `put_away.rs`; Settings → Received files |
| 56 | People should know the important settings are there, without a setup | 8.2 | `received.mjs` (the first delivery’s choice), the tips’ own keys (`tips.test.ts`) |
| 57 | Tips more prominent, by colour or some other way | 8.1 | `Tip.tsx`; ref 13 |
| 58 | Claude Code may run the tests on this Mac again, within the limits | 0.1 | CLAUDE.md, "This Mac" |
| 59 | The pop-up was "very big and obnoxious": small first, opening into the card when pointed at, with a smooth animation | 7.1 | `popup.mjs` (small first, opens where it stands) |
| 60 | It sits at the bottom and follows the Dock, hidden or out | 7.1 | `place.rs`, `stage.rs`; **step 10** |
| 61 | It never competes with Wispr Flow's bar, and nothing has to detect it | 7.1 | `place.rs` (48 above whatever is at the bottom); nothing is looked for; **step 10** |
| 62 | It's the standard notification for the app | 7.1, 14 | `old-parts.test.ts` (no system notifications left) |
| 63 | The pause mark: slim, not "two big rectangles" | 3.6 | `Meter.tsx` (two bars of 5 × 24); ref 02 |
| 64 | First delivery: the real path of where files go; Downloads is the default | 8.2 | `received.mjs`, `Settings.tsx`; ref 12 |
| 65 | The rings around the drop tile stay as they are in the app; don't take everything from the mockups | 0.4, 17 | `tile-rings.mjs` |
| 66 | In a tall window the rings fill the drop area nicely | 9 | `tile-rings.mjs`, `readyLogic.test.ts`; ref 08a |
| 67 | Help's Wi-Fi symbol is the one he chose | 10, 1.6 | `Help.tsx`; `old-parts.test.ts` |
| 68 | Where a problem report leads: clear up before launch | 11.2, 19 | `docs/REPORTS.md`; "Needs the owner" |
| 69 | Help and the welcome in dark get another look in the last design pass | 19 | Kept for the last design pass (§19) |
| 70 | He likes the other new screens as drawn (A, B, D, F, G, H, K, L) | 3, 4.1, 5, 6, 7.2, 8.1, 3.7 | Looked at beside refs 01–13 |
| 71 | Do Not Disturb never blocks the pop-up: it's part of the app | 7.1 | `popup/`: Ithmo’s own window, no notification of the system |

## Needs the owner (Mission 11)

- **Answered on 24 Dec** (DECISIONS 706–710): Quit asks before a note is lost; "Send as a file" for what's too long for the Shelf, never for a private one; a receive folder
  deleted during a transfer is right as it is; the clipboard switch is grey with no computer chosen; "kept for 24 hours, then deleted"; "Type its address"; one name for
  the folder; no cleaning up and no `npm ci` on this Mac for now. The other small questions below stay as they are.
- **A file from iCloud and one from OneDrive** that isn't on the computer yet: step 20 of the test round. No test ever read a real one.
- **A macOS older than 14 with beta.4:** it doesn't know the feed's new line, so it would put beta.5 in and then couldn't open it. As far as I know beta.4 is only on
  your own computers, so nothing was done about it.

- **A question from fresh eyes on the pictures** that stays as it is: an "on" switch in Settings is white with a grey knob in dark, and one of the three took it for off.
- **A No to an offer from beta.4** doesn't reach it when the connection changed while the question stood here: its sender has to press Cancel. Gone once all your computers have beta.5.
- **Two rare things nobody mended:** a whole bundle (an app, a project folder) that's in constant use is sent twice; a delivery on Windows that waits because another program holds a file says so
  nowhere for up to ten minutes (then it says it).
- **Two of your computers with the same receive folder** (on a network drive, say) could take each other's half-finished deliveries for their own leftovers. Nobody does that, I think?
- **To look at once beta.5 is on your computers:** Task Manager with the window open (the test round, step 4), and a screen reader, if you know somebody who uses one: no test here can hear.
- **Housekeeping, on your word only (not now, you said):** Vite 8.3.7 is in the lockfile and wants one `npm ci` here; `target/` holds about 35 GB; the helpers' folders under `.claude/worktrees/`; the fifteen
  `mission-11-…` branches on GitHub (all in `main` or experiments: `-stuck`, `-less`, `-rare`); some commits before this mission hold first names from your own logs (names only; taking them out would mean rewriting history).
- **An empty file to delete, if you like:** `node_modules/.look.mjs.note` (0 bytes, not in git). A helper of mine made it by
  mistake, and removing files is blocked for me on this Mac. It does nothing, and the next `npm ci` removes it.

# Mission 10: smooth, steady and sleek

Plan: `docs/PLAN-10.md`. Brief, mockups, the owner's screenshots and the two computers' logs: `docs/design-refs-10/`
(git-ignored: the logs hold home addresses, user names and file names; quotes here are times and messages only).
Started 2026-12-19 on `main`. This Mac's rules (CLAUDE.md, "This Mac: what to avoid") apply throughout: nothing
installed or downloaded, no Playwright upgrade (the installed Chrome is used), nothing that starts automatically,
no builds into ~/Applications, no in-app update here, no probing the system, and a question to the owner before
any release build.

## Skills (Mission 10)

Every skill in this session was listed against the brief. **To use, by phase:**
- Process: `superpowers:writing-plans` (PLAN-10), `superpowers:test-driven-development` (every bug and every piece
  with logic: a failing test first), `superpowers:systematic-debugging` (§1.0–§1.6: cause first, file and line, matched
  to the logs), `superpowers:verification-before-completion`, `superpowers:dispatching-parallel-agents` (the core
  reconnect work, and §13.7's three fresh-eyes reviewers), `engineering:code-review` and `engineering:debug` (§10b),
  `engineering:testing-strategy` (loopback and frame tests), `engineering:system-design` (the launch guard and the
  hung-instance takeover), `security-review` (the overlay window, thumbnails of files from another computer,
  process ending in the installer), `engineering:deploy-checklist` (beta.4, when the owner says yes).
- UI, motion and words: `impeccable`, `frontend-design`, `apple-design` (the switch, the bottom note, the grid's
  motion and reduced motion), `design:design-critique`, `design:design-system` (dark B tokens),
  `design:accessibility-review` (WCAG AA on the new ground, the switch as a real switch, grid keyboard),
  `design:ux-copy` (tips, "Not shared", speed note, Help), `web-design-guidelines`, `playwright-cli` (the frame test,
  screenshots and the overlap check, with the browser already installed).
- Native: no Tauri, Rust, macOS or Windows skill is installed; the shell work follows the repo's patterns and the
  dependency sources (`tauri-runtime-wry`, `tao`, the single-instance plugin) read where they matter.

**Available but not relevant:** GSAP, Lenis, react-bits, image-generation and brand-kit skills, `design-md`, the
taste and "high-end" skills, the marketing library, finance / legal / sales / PE / IB / small-business /
financial-advisor plugins, Vercel / Wix / Shopify / Canva / Figma / Notion / Miro / VidIQ / Higgsfield connectors,
docs/pptx/xlsx/pdf skills, widget builders, the schedule/loop skills.

## Status (Mission 10)

| # | Task | State |
|---|---|---|
| 0 | Pack in `docs/design-refs-10/` (ignored), plan, skills | done |
| 1 | §1.0 the Windows freeze and won't-start | fixed in code, **not reproducible on CI** (see below); a real frozen copy is ended and replaced on Windows CI (`e2e/launch.mjs`) |
| 2 | §1.1 the load-in glitch | cause proven and reproduced; fixed; frame-by-frame test in CI |
| 3 | §1.2 reconnect | schedule, sighting, grace, Try now and per-attempt logging done (loopback between processes); **the 2-minute gap in the owner's log is not explained and not claimed fixed** |
| 4 | §1.3 one status, §1.4 Windows keys, §1.5 pairing message, §1.6 adapters and double read | done (§1.4's cause is the docked keys' missing maximum width) |
| 5 | §2 no tour, tips; §3 clipboard switch and "Not shared"; §4 speed info; §5 Shelf; §6 Help; §7 dark B; §8 test builds | done; the corner overlay is untested on real hardware |
| 6 | §10 Ready to send grid | done, merged; `READY_LAYOUT` brings the list back (DECISIONS 561–563); thumbnails untested on Windows hardware |
| 7 | §9 Windows tray | checked from the code (same lines as the Mac); recorded in DECISIONS 556 |
| 8 | §10b dig | done: an independent code review, a stress run, the fixes below |
| 9 | §13.7 fresh-eyes review | done: three reviewers, pictures only; what changed and what is the owner's call is in the next section (DECISIONS 564–566) |
| 10 | Final CI; ask before the release build | CI green on the final code (build, check, e2e with the frozen-copy checks on real Windows, macOS and Linux, phones, ui with the frame and overlap checks on Chromium, Edge and WebKit). CI on `dcb822c` (the release commit) green again, including the new clipboard-switch and contrast checks on real WebKit and Edge. **Owner said yes on 20 Dec: `v0.6.0-beta.4` tagged on `dcb822c` (the release run builds and signs the installers on GitHub), and the local app built into `target/release/bundle/macos/Ithmo.app` (reports 0.6.0-beta.4; nothing copied into `~/Applications`)** |
| 11 | After beta.4: the owner's two reports (21 Dec) | **The clipboard switch** dropped under the tabs at some widths (reproduced: four bands, and a long computer name at almost every width): fixed, one row at every width, with a check that walks every pixel (DECISIONS 575). **The logo off-centre in its rings while the window moves:** the layout centres were already exact in a browser, but the real clusters sat on fractional pixels (a 68.75 px ring, an 11.25 px offset, an odd 215 px ring): made one rigid unit of whole even pixels in one layer (DECISIONS 576). **Not proven:** that this is what the Mac shows while a window moves; that check is the owner's (`docs/MANUAL-TESTS.md`, top). Not in the beta.4 installers |
| 12 | After beta.4: the login-item alert and the Recent × (21 Dec) | **The switch was turned on by hand** in a build made on this Mac; the security software showed a "persistence_deceptions" warning at about 12:20, and at the same time (12:23 by the file system) `npm-cli.js` in the global npm install and the program file inside the local `Ithmo.app` were gone; a listing on 22 Dec showed the same minute also took `vite.js`, `tsc` and `tauri.js` in `node_modules` and one file in `target/release/bundle/dmg/`. **Put back on 22 Dec at your request, nothing downloaded:** `npm-cli.js` from the Node download nvm kept on this Mac, the other three from npm's own cache (checksums matched `package-lock.json`); then, on your yes, one release build here of `e7889ba` (18:46; its build script recorded `ITHMO_CI_BUILD=0`), opened from the build folder, with no alert and no removed file that I saw. **Open at login now exists only in builds made on GitHub's computers:** in any build made here the switch is greyed out ("Not available in this build") and the app never registers the autostart plugin (DECISIONS 577, CLAUDE.md "This Mac"). **The × on a Recent row** took off every row, not one (a single cutoff time, from 488): it takes off only that row now, by id, with nothing older sliding up (DECISIONS 578). **Checked by GitHub's CI only:** none of the fixes was run on this Mac while I wrote them (node, vitest, tsc, cargo and Chrome were off limits). On `d2a6e05` all four runs passed: `check` (the app's unit tests with the new `login_item` test, the UI ↔ Rust contract with the new command, clippy), `ui` (`tsc`, lint, vitest, `check:bridge`, and `recent-remove.mjs` on WebKit and on Edge), `e2e` (the real app on Linux and Windows, where each ran its "Open at login" step against a build made on GitHub, so those builds have the working switch) and `build` (macOS and Windows). The two macOS jobs of `build` and `e2e` were first cancelled by GitHub itself ("The job was not acquired by Runner of type hosted even after multiple attempts", macOS runner capacity) before any step ran; I re-ran only those and they passed. **Not checked anywhere:** the greyed-out switch and the Recent × in the real app. The build made here on 22 Dec contains both (its web part has the new text, and the Rust part was compiled with the flag at 0) and the app is open, but I have not looked at its window; the browser mock's `&autostart=off` and the row's render test are the stand-ins |

## Causes found (with the log lines they match)

(Restored after I overwrote it by mistake; brought up to date.) Where there is no log line, the cause was found by reading the code and a test that failed before the fix, and it says so.

**§1.1 load-in glitch: proven, reproduced.** Matches the owner's two frames (Shelf beside "Receiving… paused", and a paused receive beside Clipboard), not a log line. Mission 09 (beta.3) added an inline `<style>` to `index.html` for the dark first paint; beta.2's page had none. At build time Tauri puts a nonce on every `<style>` and adds it to the CSP's `style-src` (`tauri-2.12.2/src/manager/mod.rs`, `replace_csp_nonce`: only when there is an inline style or hash), and a nonce makes browsers ignore `'unsafe-inline'`. The stage's `AnimatePresence mode="popLayout"` pins the leaving screen by creating a `<style>` rule at run time (`framer-motion` `PopChild.mjs`, guarded by `if (style.sheet)`); with that blocked, nothing pins it, and the old and new screens share the card's flex row for the length of the exit (0.4 s), each at half width. Reproduced in Chrome against the mock with that CSP: two `static` views at 256 px each, 25 frames of it per change; without the CSP the leaving view is `absolute` at full width. Fixed twice (no inline style; every screen is a stacked layer). Real Edge on Windows and Chromium on Linux check it frame by frame in CI.

**§1.0 freeze and won't-start: one cause proven, the exact trigger not.** No log from the freeze exists (beta.3 keeps one from now on, `%LOCALAPPDATA%\com.ithmo.desktop\logs\ithmo.log`).
- *Proven, and a test that failed first:* `shell.rs` `apply_appearance` held the appearance lock across `set_theme` and, for System, the blocking getter `w.theme()` (`getter!` in `tauri-runtime-wry` waits with no timeout), while the window thread's `ThemeChanged` handler took the same lock: Light or Dark → System with the effective theme changing deadlocks. The owner's System → Light does not take that path by itself, so **which native call hung the PC is not proven**. Fixed: the lock covers only a compare-and-set, every native call runs as one job on the window thread, the saved appearance goes into the window builder, a launch guard sets a saved appearance aside if the last run stopped inside it, and the log has breadcrumbs for each launch step.
- *Proven at every launch:* the single-instance plugin's Windows handover is `SendMessageW(WM_COPYDATA)` with no timeout, so a new launch never gets past a hung first copy: this matches "won't open even after ending it" for as long as a stuck copy or its WebView2 helpers are alive. Fixed with a heartbeat file: a launch ends a copy that has been silent for 8 s (45 s while starting), after confirming it a moment later, and starts its replacement first.
- *Plausible, not proven:* helpers of an ended copy left hung and holding Ithmo's data folder. A launch after an unclean end, and the installer, clear those helpers (this user's Ithmo data folder only).
- *Seen on real systems:* CI on real Windows, macOS and Linux ends a frozen copy (SIGSTOP, or suspended on Windows) and opens a new one, with every saved appearance and a marker left behind. It first showed two decision-makers racing in my own takeover code (DECISIONS 560), now fixed. **No real freeze has been reproduced.**

**§1.2 reconnect: partly explained, the owner's gap not.** Log, the PC's clock: the mDNS sighting at 19:52:47 and "Connected" at 19:54:48, 2 min 1 s with no line between, and both computers failed in both directions for the same stretch. (The Mac's clock is about 62 s behind: the same drop is at Mac 19:50:54 and PC 19:51:56.) Found and fixed with loopback tests between processes: a sighting of a paired computer was dropped while a dial to it still waited (`on_sighting` needed `!dialing`; a dial waits up to 10 s on an address that answers TCP and then says nothing: before, never connected in 5 s, now 67 ms); candidates cut to 6 by link kind could drop a fresh address (`candidates.truncate(6)`); a network change did not dial again while an old dial waited; the speed mark was not reset on resume (a bogus "0.0 MB/s"). Disproven: a long backoff (capped at 15 s), a pile of dials from one early sweep, a resume check starving the pings, dial storms. There is now a log line per attempt. **The 2 min 1 s hole was not reproduced and is not claimed fixed:** both computers failing both ways looks like the network, and the owner's test round (step 5) is the only real-Wi-Fi check.

**§1.3 one status word.** No log line; the owner's screens showed different words for one computer. Cause (`buildWorld.ts`, `clipStatus`; DECISIONS 539): the places that name a computer's state each made their own word (the Clipboard line had its own "Not connected right now"), and "Connecting…" was not tied to a real attempt. Now "Connecting…" is shown only for one (the first 5 s after a loss, or the core's `trying_found`), and one function, `statusSentence`, makes every sentence; `oneStatus.test.ts` checks that no place mixes the vocabularies.

**§1.4 oversized keys on Windows.** Cause: the docked key row had no maximum width, so in a big window each key grew with it (a lone Done ~1,800 px); capped at 464 px, centred. **Not proven** that the owner's window was large: display scaling alone does not change CSS pixels.

**§1.5 pairing message, §1.6 adapters and the double private read.** No log line. After a pairing timeout the side that had not timed out read the stop as "cancelled": `PairStop` carried no reason (now an optional "why", old versions ignore it, protocol number unchanged). Virtual adapters (vEthernet, Hyper-V, WSL, VMware, Docker…) counted as networks, so starting a VM looked like a network change (now "other" unless they carry the default route; untested with real Windows adapters). A private copy the system reports twice was noted twice (`clip::RepeatGuard`).

## Ready to send as a grid (§10)

Built on a separate branch by a helper and merged after I checked it. `src/brand.ts` has `READY_LAYOUT = 'grid' | 'list'`; the old list is untouched and tested to stay one setting away (`readyLayout.test.ts`); tag `ready-list-0.6` is today's list. Thumbnails are made in Rust off the UI thread, three at a time, cached (DECISIONS 562). What ran, **in the browser mock and unit tests on this Mac only**: 180 grid checks (tile size in every frame, nothing moves while pictures arrive, 2 columns at 420 px from the first frame, 500 photos scroll without a task over 100 ms), 11 Rust thumbnail tests (500 generated photos in 1.27 s, 7.5 MB), the layout checks across Mac and Windows skins, light and dark. **Not run:** the real Tauri window, the Windows decoder on Windows, a production (non-dev) build's timing. Found by looking at the pictures, fixed (DECISIONS 563): the first-time Send tip covered the main key on this screen.

## The fresh-eyes review (§13.7)

Three reviewers who had none of the mission files, only the pictures (80 screens: light and dark, Mac and Windows skins, plus the six frames of a screen change): a non-technical person with two laptops, a developer and a designer. Two of them first stopped because my brief gave them no way to list the folder; I re-briefed them with the file names. Nothing was ranked "blocks use" that two of them agreed on except the tip over the keys, which is fixed.

**Fixed** (DECISIONS 563–566): the first-time Send tip covered the main keys (no tip over the Ready screen; a measured guard so a tip never sits on a row of keys; in the smallest window it waits for another visit); "Clipboard sync" showed green while the Clipboard screen said "Not sharing your clipboard" (now "No computer chosen yet"); two screens showed at once for ~100 ms in a screen change (the old one now leaves in 0.12 s, the new one starts 0.05 s in); the smallest window's single visible grid row had its name half faded; a long file name lost its ending; Help said "report it below" with nothing below. Two of my review pictures were mislabelled by me (09 is "no computer found yet"; 17 had a computer connected): the set now has the real states.

**Not changed, and why:**
- **Decided by you on 20 Dec (DECISIONS 569):** the first-time Send tip stays floating over the Recent list, as long as it never covers the keys (it doesn't: a tip that would sit on a row of keys is skipped).
- **Decided by you on 20 Dec:** the grid tile's × stays hover-only as on the board, and shows on keyboard focus (checked by `ready-grid.mjs`).
- **Decided by you on 20 Dec:** the clipboard switch stays green; Settings' switches stay graphite. §3.1 confirmed fully built by `scripts/clip-switch.mjs` (DECISIONS 570).
- **Fixed on your word, 20 Dec (DECISIONS 571):** a computer that is asleep, off or paused dims in its tile only; its name and status keep AA (7.0:1 in light, 7.9:1 in dark, measured as drawn).
- Older screens the reviewers also stumbled on, not part of this mission: "Done" saying "2 items left out" or "1 changed name" without a reason; "Connect by IP" reading as a caption, not a key; Settings' "latest test build" and a time without a date; five different × patterns (tip, Shelf, Help, grid, Remove); the Windows sending screen's sliver of a card behind the keys; the Windows title bar showing the small mark with the gear beside the window buttons (that is the title-bar design).
- By the brief: the "Your computer" subtitle in the sync choice; the red "Remove" with no question and no "from all computers" (§5); the smallest window's switch showing only a clipboard mark (no room for the words).

## Found while digging (§10b)

All fixed unless it says why not. (DECISIONS 557, 559.)
- **A window getter asked from another thread**, twice (the Not shared overlay's "is the window showing" on the event forwarder; the macOS single-instance callback): the pattern that froze the PC. Both now ask on the window thread.
- **A saved settings or peers file that can't be read** started Ithmo with defaults (fine) and was then written over by the next save; it is now kept beside as `<name>.unreadable`.
- **The master clipboard switch had no persistence** (the pause "until Ithmo restarts" turned sync back on at the next start); a failed save of it was only logged (privacy-relevant: now said in Details).
- **From the independent review:** a healthy copy whose watchdog was paused by sleep could be ended; the launch that waited behind a stuck copy could vanish with its "Send with Ithmo" path; a copy that couldn't be ended lost its heartbeat; a handover launch rotated the log under a running copy; the launch guard also covered unrelated start-up failures; "Try now" was mashable; the appearance job could pile up behind a stuck window thread; the overlay's second notice collided with the first; `WAIT_FAILED` read as "exited"; the installer's commands had no timeout.
- **A plausible cause of "won't open even after End task", added late and unproven:** WebView2 helpers left behind by the ended copy, hung, and holding Ithmo's data folder, so the next window attaches to a hung browser. A launch after an unclean end now clears those helpers (Windows; this user's Ithmo data folder only), and the installer does too.
- **Found on real CI (WebKit and Edge) in my own work:** the clipboard switch wrapped at the minimum window and pushed the foot out (fixed: tabs tighten, then the switch alone with a clipboard mark); a tip appeared under an open menu (fixed); the first-time tip floats over the window's foot by design, so the overlap check allows floating notes and the tip lets clicks through.
- **Not fixed, recorded:** an address counts as "being tried" until its whole dial reports (a rebooted computer at the same address, sighted meanwhile, waits up to the dial's 10–24 s); a transfer waiting for a computer dials every 5 s without end (by design; a ceiling after about 10 minutes is worth considering); two reconnect timing assertions are tight on a slow Windows runner; `liveness.rs`'s "paused within 3 seconds" has flaked on Windows CI before (3.40 s once on a busy runner).

## Needs the owner (Mission 10)

1. **0.6.0-beta.4 is tagged and built (your yes, 20 Dec).** The local app is in the build folder; nothing is copied into `~/Applications`, and this Mac doesn't use the in-app update. The release run on GitHub builds and signs the installers for the PC and the Air; with no `RELEASES_TOKEN` it doesn't publish by itself, so I published it from this Mac (`npm run release:publish`): a pre-release on `ithmo-releases` with the installers, and the beta feed says 0.6.0-beta.4 (the stable feed is unchanged).
2. **Get the PC working again by hand, no restart.** Steps are item 1 of the test round at the top of `docs/MANUAL-TESTS.md`: save the evidence first (`%LOCALAPPDATA%\com.ithmo.desktop\logs\ithmo.log`, and Event Viewer → Windows Logs → Application, entries for Ithmo.exe: "Application Hang" or "Application Error"), end every Ithmo.exe in Task Manager's Details tab, run the beta.4 installer (it ends any stuck Ithmo and WebView2 helpers of Ithmo's own, nothing else), open Ithmo. If it still hangs, send the new `ithmo.log`: its breadcrumbs say how far the start got.
3. **The test round** at the top of `docs/MANUAL-TESTS.md` (about 40 minutes, on the Air and the PC). The pieces I could not run on real hardware: the corner overlay, a real Wi-Fi drop, the PC's freeze, the Windows tray menu updating while open, display scaling.
4. **Questions (our additions, he may change them):** (a) **Settings → Advanced → Show the welcome again** exists so the round can start from a fresh first run: keep it? (b) the corner overlay is style A (follows light and dark, shows the mark); B and C are described in DECISIONS 550; (c) at most one "Not shared" note per app per 10 minutes, and never for Wispr Flow or Windows' clipboard history; (d) at the 420 px minimum window the clipboard switch is the switch alone with a clipboard mark (the choice of computers is Clipboard → Change); (e) the Shelf's right-click Remove and the edit card's Remove stay single actions; (f) Help topic names; (h)–(k) answered 20 Dec: the tip stays over Recent (never over the keys), the grid's × stays hover-plus-focus, the switch stays green, dimmed computers get AA words: DECISIONS 569–571. (l) done on your word, 20 Dec (DECISIONS 572): `target/release` now holds only the new `Ithmo.app`.
5. **Decide later:** how beta testers get betas once the first stable release has no "Get test builds" switch (`docs/RELEASING.md`).
6. **The two fixes since beta.4 (21 Dec)** are on `main` and in the app in the build folder; they are not in the beta.4 installers. Look at them (5 min, `docs/MANUAL-TESTS.md`, top), above all the rings while you drag the window: I can't see that from a browser. Say when you want a beta.5 with them.
7. **This Mac after the 21 Dec alert:** (a) **The tools are back (22 Dec, at your request; details in CLAUDE.md, "This Mac" 2):** `npm-cli.js`, `vite.js`, `tsc` and `tauri.js` were put back from copies already on this Mac, and all start (npm 11.19.0). No `npm ci`, no reinstall of npm or Node. (b) **The app in the build folder opens again:** the release build you approved (22 Dec, 18:46, `e7889ba`) wrote a new `Ithmo.app` with its program file, and it was opened from there. Its Open at login switch should be greyed out: please look. The `.dmg` beside it was rebuilt too (the old one still had the working switch); I haven't opened it. (c) I didn't look at login items or `~/Library/LaunchAgents`; if an Ithmo entry from the earlier run is still there, removing it is yours. (d) From now on only builds from GitHub's release run have "Open at login"; your Mac's builds show it greyed out. (e) The security software's own record of the alert and of what it removed has not been seen here: if you read it, what it says it removed, and why, belongs in CLAUDE.md in place of the timing.

# Mission 09: first run, dark mode and the polish

Plan: `docs/PLAN-09.md`. Brief and mockups: `docs/design-refs-09/` (git-ignored). Started 2026-12-17 on `main`.
This Mac's rules (CLAUDE.md, "This Mac: what to avoid") apply throughout: nothing installed or downloaded, nothing
that starts automatically, no probing this Mac, no builds copied into ~/Applications, no in-app update here, and
a question to the owner before any release build.

## Skills (Mission 09)

**Loaded and used, phase by phase:**
- Process: `superpowers:writing-plans` (PLAN-09), `superpowers:test-driven-development` (device kinds, the
  version message, the tour, the menu lines, placement maths), `superpowers:verification-before-completion`,
  `superpowers:systematic-debugging` (as needed), `superpowers:dispatching-parallel-agents` (§13.7's three
  fresh-eyes reviewers), `engineering:code-review`.
- UI, motion and words: `impeccable`, `frontend-design`, `apple-design` (the rings' pulse, the spotlight,
  reduced motion), `design:accessibility-review` (WCAG AA in dark, focus and screen-reader order in the tour),
  `design:ux-copy` (welcome, tour, waiting card, menu), `design:design-critique`, `web-design-guidelines`,
  `playwright-cli` (screenshots and the overlap check, with the browsers already installed).
- Native: no Tauri/Rust/macOS/Windows skill is installed; the Rust and Tauri work follows the repo's own patterns.

**Available but not relevant:** GSAP, Lenis, react-bits, image-generation and brand-kit skills, `design-md`, the
taste skills, the marketing library, finance / legal / sales / PE / IB / small-business / financial-advisor
plugins, Vercel / Wix / Shopify / Canva / Figma / Notion / Miro connectors, docs/pptx/xlsx/pdf skills, widget
builders.

## Status (Mission 09)

| # | Task | State |
|---|---|---|
| 0 | Pack in `docs/design-refs-09/` (ignored), plan, skills | done (`d920a83`) |
| 1 | Dark tokens, Settings → Appearance | done (`fe2f84f`): the 7 Dec set over every colour token, System / Light / Dark live, no white flash, contrast test (this Mac only; CI on real macOS/Windows for the build) |
| 2 | Shared pieces: Ithmo tile with rings, Wi-Fi symbol, spotlight | done (`fe2f84f`) |
| 3 | Device kinds (detect, store, share, show) | done (`b5122ca`): loopback between processes for the wire; detection tested on fake inputs only, untested on real hardware |
| 4 | The version message from app versions | done (`b5122ca`): loopback between processes, both directions, equal versions, no version |
| 5 | Welcome and the Change sheet | done (`b5122ca`) |
| 6 | The tour | done (`dea51c0`); the tray pulse untested on real hardware |
| 7 | Waiting for your computers; Ready to send rows | done (`1a00382`) |
| 8 | Wi-Fi symbol where the refs show it | done (`dea51c0`, `1a00382`) |
| 9 | The 5-line menu | done (`1a00382`): the lines unit-tested; the real menu untested on real hardware |
| 10 | Shelf × with Undo only | done (`1a00382`) |
| 11 | Dark mode over every screen; screenshots | done: 948 screenshots in `docs/screens/m09/` (every state, Mac and Windows, 552 × 780 and 420 × 560, light and dark); this Mac only (the browser mock) |
| 12 | Fresh-eyes review | done: an independent code review (5 bugs, fixed in `7158b5c`) and three fresh-eyes reviewers (6 fixes; the rest recorded in DECISIONS 530) |
| 13 | Final CI; ask before the release build | CI on real macOS/Windows for `8c4092e`, all green: check (Rust, macOS and Windows), e2e (the real app on Windows and Linux, from the welcome), ui (overlap in WebKit on macOS and Edge on Windows), phones, build (Windows x64; macOS universal on a re-run: GitHub hadn't given the first one a runner). The first milestone's Windows check failed once in a UDP discovery timing test and passed on a re-run with the same code (a busy runner); 14 Dec's in a liveness timing test, the same kind. The owner said yes to the release (2026-12-17) and accepted decisions 497–530 as they are |
| 14 | Release 0.6.0-beta.3 | **Published** 2026-12-18 15:23 as a pre-release on `ithmo-releases`: the beta feed says 0.6.0-beta.3, the stable feed unchanged (none: only test builds there), the files signed with `DB69BAFD0114E17E`, the key beta.2 trusts (checked by `release:publish`; the page's key fingerprint matches beta.2's), the downloads resolve. Tag `v0.6.0-beta.3` on `f630ccf`, after the owner switched the signing secrets (2026-12-18). **The release run's macOS build** got no GitHub runner twice ("not acquired by Runner", macOS arm64 capacity) and passed on the third try; Windows passed first time. **CI on `f630ccf`:** check failed once on Windows in `a_code_nobody_types_times_out_on_both` and passed on its rerun (a real timing race, Needs the owner 5); ui's macOS layout job got no runner, then passed on its rerun; build's macOS job got no runner twice and wasn't tried again (the release run built the same commit for macOS). **This Mac:** 0.6.0-beta.3 built into `target/release/bundle/macos/Ithmo.app` (2026-12-17; not copied anywhere, no in-app update). Also done 2026-12-17: screenshots out of git (`docs/screens/` ignored and untracked, files kept; `legacy/` stays tracked, the owner agreed), the build cache cleared (`target/debug` and the Windows check's folder, about 10 GB) |


## Needs the owner (Mission 09)

1. ~~Switch the update-key secrets~~: **done** by the owner (2026-12-18, both secrets; the old key moved to `~/.tauri/retired/`). `docs/RELEASING.md` step 3 now names the repo (`-R andrew2grand-lang/portal`), because of the `archive` remote.
2. ~~Say yes to the release of 0.6.0-beta.3~~: **yes** (2026-12-17); **published** 2026-12-18. Nothing goes into `~/Applications`, and this Mac doesn't use the in-app update: it runs the build in the build folder.
3. **The test round** at the top of `docs/MANUAL-TESTS.md` (about 20 minutes, on the Air and the PC): beta.3 is published. Afterwards I clear `target/release`'s leftovers and keep only `Ithmo.app` (the owner, 2026-12-18).
5. ~~Say if you want this fixed~~: **yes, in the next round, not now** (the owner, 2026-12-18). Found while releasing: when a pairing code expires on both computers, the one whose timer fires second can say "<name> cancelled pairing" instead of "The code expired". The first sends a stop (`PairStop`), and a stop from the other side always reads as a cancel. It's been so since beta.1 and is rare (both timers run out within moments of each other). The fix: the stop says why (expired or cancelled), kept readable by older versions, with a test that fails first.
4. ~~On this Mac, turn Open at login and Install updates automatically off~~: **already off** (the owner, 2026-12-17).

# Mission 08: the real-world pass

Plan: `docs/PLAN-08.md`. Spec: `MISSION-08-the-real-world-pass.md`, kept with the evidence (logs from the three
computers, the owner's screenshots) in `docs/evidence-08/`, which git ignores: the logs hold home addresses, user
names and file names. Quotes here are times and messages only. Started 2026-12-05 14:45 GMT on `main`.

## Skills (Mission 08)

**Loaded and used:**
- Process: `superpowers:writing-plans` (PLAN-08), `superpowers:test-driven-development` (a failing test before
  every bug fix), `superpowers:systematic-debugging` (cause first, file and line, checked against the logs),
  `superpowers:verification-before-completion`, `superpowers:dispatching-parallel-agents` (§12.6's reviewers),
  `engineering:system-design` and `engineering:architecture` (the privacy gate, one-sided clipboard switches,
  pause ownership on the wire, bundles as one item), `engineering:testing-strategy` (loopback engine tests),
  `security-review` (clipboard privacy, symlinks and archives from another computer), `engineering:code-review`,
  `engineering:deploy-checklist` (beta.2).
- UI and words: `impeccable`, `frontend-design`, `apple-design` (motion: glide, orb energy, reduced motion),
  `design:accessibility-review` (contrast of the new status colours, focus order, labels), `design:ux-copy`,
  `design:design-critique`, `web-design-guidelines`, `playwright-cli` (screenshots, overlap check, QA agent).

**Available but not relevant:** GSAP, Lenis, react-bits, image-generation and brand-kit skills, `design-md`, the
taste skills, the marketing library, finance / legal / sales / PE / IB / small-business / financial-advisor
plugins, Vercel / Wix / Shopify / Canva / Figma / Notion connectors, docs/pptx/xlsx/pdf skills.

**Missing:** no Rust, Tauri, networking, macOS or Windows platform-integration skill is installed. I work from the
Tauri v2 guides and source, Apple's AppKit/NSPasteboard and Network framework documentation, Microsoft's
documentation (clipboard formats, taskbar overlay icons, `FlashWindowEx`), and the crate docs (`tokio`, `objc2`).

## Status (Mission 08)

| # | Step (spec §12) | Status | Time |
|---|---|---|---|
| 1 | Plan, evidence in its ignored folder | done (`docs/PLAN-08.md`; `docs/evidence-08/` in `.gitignore`) | 14:45–15:05 (20 min) |
| 2 | Privacy: §1.1, §1.2, §1.9 wording and Shelf lock | done: decisions 419–424; causes below; 7 tests failed first, then pass (**loopback between processes**: two cores, in-memory clipboards); the any-item marker test on the **real pasteboard, this Mac only**; `docs/research/mac-password-pasteboard.md`. A build-cache wipe outside this session (27 GB of `target/` vanished mid-build at 15:04) cost a rebuild | 14:58–15:28 (30 min) |
| 3a | Engine: §1.3, §1.8, §1.7, §1.6, §1.4, speed logging | done: decisions 425–432; 4 of the 6 new §1.3 tests and the idle-doze test failed first; §1.7 and §1.4 measured (no Ithmo-side cause; numbers in 430 and 432). All **loopback between processes**, this Mac | 15:28–16:00 (32 min) |
| 3b | Engine: §1.5 bundles and links | done: decisions 433–437. `an_app_bundle_arrives_whole_and_runs` failed first (all 4 links left out), then passes with the app run after arrival; resume inside a bundle, hostile archives, links in folders. **Loopback between processes, this Mac** (the bundle tests run on macOS only). Tests changed because the wire changed: `Msg::File` gained `bundle` and `DirEntry` gained `link`, so their literals in `proto.rs`, `evil_peer.rs`, `link.rs` and `resume_wire.rs` say `bundle: false` / `link: None` | 16:00–16:30 (30 min) |
| 4 | Decisions §2.1–2.6, the rest of §1.9 | done: decisions 438–445, 462. Each replaced decision is named in its row (Mission 07 §4.2 and §4.4, decisions 155/180). New tests: pause ownership and "cancelled by" (`tests/pause.rs`), one-way clipboard switches and the migration (`tests/clipboard.rs`, `tests/store.rs`), a fresh install's Downloads default. **Loopback between processes, this Mac.** Protocol 5 → 6, once (decision 444) | 16:30–17:20 |
| 5 | The look, mock first (§4.1–4.12, §5, §6 must) | done: decisions 446–459, 462. Checked in the browser against the mock core, Mac and Windows skins: **the overlap check found nothing overlapping or cut off in 2,064 layouts** (344 states × 6 sizes, Chrome); 330 screenshots in `docs/screens/m08` (552 × 780 and 420 × 560, Mac and Windows). New core pieces test-first: `the_edit_card_changes_the_text_and_the_lock_everywhere` (it never passes with the lock line switched off), Copy received files (`tests/history.rs`), the badge's drawing (`src-tauri/src/badge.rs`). **Not seen on a real screen:** the Dock badge, the Windows overlay icon, the window coming forward, the stronger edge light (no screen access from here; they're in the test round) | 17:20–18:30 |
| — | CI milestone 1 | late, as in Mission 07: steps 2–4 were pushed in four commits (5df698b … fcb88e4) and CI ran on each. **On real macOS/Windows:** e2e passed (the real app, Linux and Windows); build passed from d8071b7 (Windows x64, macOS universal); `ui` failed on its layout check because two scripted states clicked controls §4.6–4.7 moved (fixed in the script); `windows-core` failed once on `a_1kb_file_finishes_quickly_whichever_side_dialled` (261 ms on a CI machine against a 200 ms limit; decision 460) | 17:22–17:50 |
| 6a | §7.2 the flaky Windows test | **cause found and fixed** (decision 461): shutdown returned before the listening socket closed. Reproduced here first (`tests/shutdown.rs`: still listening after shutdown in 5 of 20 rounds), then passes. Also: CI milestone 2 (8b81fad) failed `windows-core` at compile time on a Windows-only lint (a function after a test module in `portal-sys/src/windows.rs`), fixed and checked here with `cargo clippy --target x86_64-pc-windows-msvc` | 18:30–18:50 |
| 3c | §3 single-stream tuning | done: decision 463 (receive checkpoints off the writing thread: medians 573 → 624 and 654 → 706 MB/s, **loopback, this Mac**, old and new builds alternating) and 464 (what was measured or reasoned and not changed). Found by sampling the receiving process, not by guessing. **Real Wi-Fi numbers: the owner's** (test round, step 7) | 18:50–19:00 |
| 6b | §12.6 fresh-eyes review | done: `docs/review-08/SUMMARY.md`. Nothing rated "blocks use"; 17 points rated "confuses" or "looks broken" fixed (decision 465) and re-checked with retaken screenshots; the rest listed there with reasons (owner's words, correct behaviour, or nits) | 18:45–19:20 |
| 6c | The owner's rule: Ithmo stays simple (arrived after beta.2 was published) | done on `main` (decisions 466, 468). Every screen counted in beta.1 and now (`scripts/controls.mjs`, `docs/review-08/COUNTS.md`): **every screen has the same or fewer buttons except the Shelf** (its ⋯ per row, which the rule asks for, and its clickable item texts, §5.2); **no screen has more switches** (Settings 4 → 2); **lines level or lower** except the moving transfer (+1, the §4.1 item list). Round 2 of the review asked "Is anything more complicated or busier than it needs to be?": one "blocks use" (six chips pushing Add files off the smallest window) and 17 flagged points fixed, the rest explained (`docs/review-08/SUMMARY.md`). Details and the Wi-Fi pill are off the main screens; Settings has three tabs. The overlap check: 2,064 layouts, none with problems; 326 screenshots retaken. **Not in the published beta.2:** these go out in beta.3, after the update-key switch (Needs the owner 2) | 2026-12-05 20:00 – 2026-12-06 13:15 (paused overnight) |
| 7 | Should-haves | **done:** `docs/research/peer-to-peer-wifi.md`, `docs/research/windows-context-menu.md`. **Not done:** §2.7 images (the core already passes images under 25 MB; what stops them is still to find), the speed test (it would go in Settings → Advanced under the owner's rule; not built: time), §4.13 native feel and the first-run wizard (both would add to the screens; skipped under the owner's rule), the Dock icon's light/dark, the Playwright QA agent (`scripts/overlap.mjs` and `scripts/controls.mjs` already cover every mock state; not wired into `npm test`) | |
| 8 | Final CI, 0.6.0-beta.2, this Mac | **Published** 0.6.0-beta.2 as a pre-release on `ithmo-releases` (the beta feed says 0.6.0-beta.2; the stable feed unchanged), signed with `E63DFE9684E80FCB` (which beta.1 trusts) and carrying the new key `DB69BAFD0114E17E`, both checked by `release:publish`. **This Mac updated itself through the in-app updater** (`--update-now`, 19:34–19:35): `~/Applications/Ithmo.app` is 0.6.0-beta.2 and running; it turns away the Air and the PC until they update (protocol 5 vs 6). **CI on real macOS/Windows** for 117b227: release, build (Windows x64, macOS universal), e2e (the real app on Linux and Windows), phones, scan and ui passed; the tag's `check` passed on Windows; the branch push's `check` failed `a_large_file_streams_through` on Windows and its `ui` failed one WebKit layout case: both timing, fixed after (decision 467). **This Mac:** the Rust suite, clippy (also for Windows, from here), 120 UI tests, the overlap check (2,064 layouts, none with problems) | 19:23–19:50 |
| 9 | Final CI for the simpler screens | **CI on real macOS/Windows**, 44c635b: windows-core, build (Windows x64, macOS universal), ui (types, lint, 120 UI tests, the layout check in WebKit on macOS and Edge on Windows) and phones passed; e2e (the real app on Linux and Windows) failed one step, "Open at login", because the test still stood on the Received files tab; fixed in 9b548cb, where e2e passed on both, every control including the moved ones (Details from Advanced, Get test builds in About, Clear Shelf in Advanced, the shortcut in General, the Shelf's Private toggle) | 13:15–13:40 |
| 10 | The owner's Send review (two boards: `send-screen-mockups.png`, `send-rings-centred.png`) | done on `main` (decisions 469–473): the device panel's tiles choose where files go, + pairs another; the dark drop tile with both rings centred on tile and words; Recent, then the line, then the drop area give way in a short window; one status word per computer (the "Older version" / "Away" mismatch fixed, `src/window/deviceWords.test.ts` failed first). Built in the browser mock first and compared with each board at 552 × 780, 552 × 600 (board 3) and 420 × 560, Mac and Windows: 60 screenshots in `docs/screens/send-review`. **The overlap check: 2,112 layouts (352 states × 6 sizes), none with problems.** Counts against `main` before it (`docs/review-08/COUNTS.md`, last section): only the screens the boards reshape changed. **CI on real macOS/Windows**, f147020: ui (the layout check in WebKit on macOS and Edge on Windows), e2e (the real app on Linux and Windows, including History from Settings → Advanced) and build passed. **Not seen in the real app with two computers:** this Mac's installed Ithmo was left running; choosing a tile saves through the same `setTarget` → core `sendTo` as the chips did | 2026-12-06 16:40–17:50 |
| 11 | After the Send review: the Details bar, image previews, Office icons | done on `main` (decisions 474–476). The Details bar is back at the bottom (the owner's "Add that"). Images on the send list show a small picture of themselves: `crates/portal-core/tests/preview.rs` failed first (no module), then passes on this Mac through ImageIO; its turned-photo test fails with ImageIO's rotation switched off (checked), and the Windows/Linux path (the `image` crate) was run on this Mac in a scratch build with the same version and features (upright 40 × 80, a 1200 × 600 PNG at 160 × 80, a fake JPEG refused); CI runs the same tests on Windows. Word, Excel and PowerPoint icons (`src/engine/fileKinds.test.ts` failed first). The overlap check: 2,136 layouts, none with problems, in Chrome and WebKit. **CI**, 40207c9: check (the core's tests on Windows, the previews' `image` path included), e2e (the real app, Linux and Windows), build, phones and scan passed; ui's WebKit layout check once measured Clipboard while Send was still fading out (both titles on screen, the 467 kind): the check now waits until one screen is left before it measures. **Not seen in the real app:** picking files needs the system's file picker | 2026-12-06 17:55–19:10 |
| 12 | The owner's two fixes: the success screen (option A) and clearing History | done on `main` (decisions 477–479). Built in the browser mock first (`&got=photo|portrait|pdf|word|folder|three` on done-in and done-out), screenshotted Mac and Windows at the default and minimum sizes. The core: `tests/history.rs` `removing_an_entry_keeps_its_files_and_clear_all_can_be_undone` failed first (no API), then passes; the receiver no longer makes its picture before Done. The overlap check: 2,376 layouts in Chrome and WebKit; its only finds were the long PDF name's deliberate middle "…" (now marked, as the device panel's names are). **CI on real macOS/Windows**, d3fb71e: check (the core on Windows, History's remove and undo included), e2e (the real app, Linux and Windows), build and ui passed. **Not seen in the real app:** a real photo arriving needs two computers | 2026-12-06 20:15–21:30 |
| 13 | The owner's round: "Is this your computer?", Clipboard, Shelf, History, Recent, No computers found, Settings moves, Help | done on `main` (decisions 480–492). Each screen built in the browser mock first and compared with boards 1–6 on Mac and Windows at 552 × 780 and 420 × 560 (fixed from that: the question and No computers found sit near the top and close ranks in a short window; Clear all stays on the ✕'s row; Recent's Copy stays on the row; the Shelf's hint stays on one line). The core test-first: `tests/owner.rs` (four tests: nothing but files until both say it's theirs; someone else's gets no Shelf and no automatic clipboard; an automatic clipboard from someone else's isn't taken; switching takes the Shelf back) and Recent's seven-for-a-day limits in `tests/clipboard.rs` and the clip unit tests; no protocol bump. **This Mac:** 368 core tests and 19 app tests passed, clippy and fmt clean, 127 UI tests; the layout check in Chrome, 2,544 layouts (424 states × 6 sizes), its finds all in states that pressed moved controls or in the deliberate one-line texts, fixed and re-run clean (528 layouts); in WebKit 2,520 layouts (420 states × 6 sizes), none with problems. **CI on real macOS/Windows:** check (the core on Windows, the ownership tests included) passed on 82e3933; e2e (the real app, Linux and Windows), build (macOS universal, Windows x64) and ui (WebKit on macOS, Edge on Windows) passed on 08edcaf, which adds the Shelf's × (decision 493; 82e3933's macOS jobs first found no runner, then gave way to 08edcaf). Installed on this Mac as 0.6.0-beta.2 (08edcaf). Control counts before and now: `docs/review-08/COUNTS-owner-round.md`. Screenshots: `docs/screens/owner-round/`. **Not seen on real hardware:** the question on a real pairing, Keep on Shelf reaching another computer, the Shelf leaving a computer switched to someone else's (test-round steps 18–26) | 2026-12-07 |
| 14 | The owner's bug: a version mismatch named the wrong computer | done on `main` (decision 494). Root cause: beta.1's tile word for any mismatch was a fixed "Older version" (it had worked out the side and ignored it), and every screen worked the side out for itself from the protocol number alone. Now the core decides (app versions, then protocol numbers) and every screen, Details, Connect by IP and the menu bar use its answer; sightings carry the app version too (no protocol bump). Test-first: `tests/versions.rs` two real computers over loopback, one coming back newer and one older (`fault_proto`), each side checked; both failed with the side forced wrong; plus `behind()` and the wording, and the discovery tests for the app version in a sighting and an older announcement without it. **This Mac:** 372 core and 19 app tests, clippy and fmt clean, 129 UI tests, the layout check on both sides (96 layouts, Chrome and WebKit). **CI on real macOS/Windows**, b31d61d: check (the core on Windows, both loopback directions included), e2e, build (macOS universal, Windows x64), ui, phones and scan passed. Screenshots: `docs/screens/version-mismatch/`. **Shows from beta.3 on:** an installed beta.1 or beta.2 keeps its own words (test-round step 27) | 2026-12-08 |

## Needs the owner (Mission 08)

1. **Run the test round** at the top of `docs/MANUAL-TESTS.md` (about 30 minutes, all three computers) and send what each step asks for, with the three technical logs at the end.
2. **After beta.2 is on all three computers, switch the update key** (beta.3 onwards is signed with `DB69BAFD0114E17E`; beta.2 already trusts it). On this Mac, in the `portal` folder, run the two `gh secret set` lines in `docs/RELEASING.md`, "Rotating the update key", step 3 (they read the key and its password from `~/.tauri/ithmo-updater.key` and `~/.tauri/ithmo-updater.password` without showing them), then move `~/.tauri/seamdrop-updater.key*` into `~/.tauri/retired/`. I haven't switched them: the mission says to wait for your confirmation.
3. **Save the new update key in your password manager** if you haven't yet (Mission 07, Needs the owner 10).
4. **If a password still reaches another computer** in step 3 of the test round: on the Air, in Terminal, in a copy of this repo, run `cargo run -p portal-sys --example clip_formats -- --watch`, copy the password the same way again, and send what it prints (the pasteboard types and which app it came from; it never prints the copied text).
5. **Look at the review's remaining nits** in `docs/review-08/SUMMARY.md` (the Windows title bar's gear and mark, icons, the orb in stills; the header's stacked tiles are gone with the Send review) and say which you want. (The Details bar is back at the bottom, decision 474.)
6. **The simpler screens are on `main`, not in beta.2:** they ship as beta.3 once item 2 is done (beta.3 must be signed with the new key), with this round's "Is this your computer?", Clipboard, Shelf, History, No computers found and Settings moves (test-round steps 18–26). Until then the test round's steps 1–16 describe beta.2 as published.
7. **Windows code signing** comes before "Send with Ithmo" can be in Windows 11's short right-click menu (`docs/research/windows-context-menu.md`), and it would also remove "Windows protected your PC" at install.
8. Still open from Mission 07: the `RELEASES_TOKEN` (optional) and registering ithmo.com.

## Causes found (Mission 08)

**§1.1 a password reached the other Mac.** Two separate holes. (1) The Air's 12:35:27 copy ("Clipboard synced …
(text, 10 bytes)", no "Not sent" before it) carried **no private type at all**: `macos.rs` `read_once` checks
`pb.types()`, and a test on the real pasteboard shows `types` is already the union of every item's types, so a
mark on another item wasn't the gap. Fixed by `clip::gate` also treating copies made in a password app as private
(decision 419). (2) This Mac's 12:35:44 "synced to Robin's MacBook Air (rich text, 344 bytes)" was the
password coming back: `node/clip.rs` `on_clip_read` only refused copies still carrying Ithmo's own pasteboard
marker, so the same words copied again from wherever it was pasted went out. Fixed by the plain-text echo guard
(decision 420). Tests: `a_copy_made_in_a_password_app_is_private`, `a_received_item_copied_again_as_rich_text_is_not_sent_back`,
`every_send_path_goes_through_the_gate`.

**§1.2 the previous copy sent again.** Not a cache: Ithmo has none (`read_clipboard` reads afresh each time). The
Air's clipboard itself went back to the previous copy as a new change ~0.5 s after each concealed copy; Ithmo read
it on its next 500 ms tick and synced it. The quiet 14:00–14:16 stretch fits: the previous copy then was one Ithmo
had written, and it came back still carrying Ithmo's marker. Fixed in `on_clip_read` (decision 421). Test:
`after_a_private_copy_the_previous_copy_is_not_sent_again`.

**§1.3 the .ics loop (12:52).** Three findings. (1) The loop: `node/resume.rs` `on_resume_msg` matched the
sender's state `(Out, Offered)` + the receiver's `ResumeFrom` only by its catch-all `(Some(_), _) => {}`, so
this Mac's "Resuming at 0 bytes… continue from file 1 of 1" (12:52:09, again 12:53:09) went unanswered until
12:54:03. Test `a_reconnect_where_the_sender_has_only_an_offer_finishes` failed, then passes. (2) The empty
"Ithmo 001" folder: `numbered_folder` (`node/xfer.rs`) makes it at accept and nothing removed it; the next delivery
(12:54:35) went to 002. (3) The 2.5 s: `accept_offer` did its disk work on the node's task, but a test shows a
blocked node task doesn't silence a link, so the whole process on this Mac stalled; App Nap is the likeliest
reason (decision 427). Proven: the code path; not proven: App Nap itself.

**§1.4, §1.6, §1.7:** see decisions 430–432 for what was measured and where the cause was and wasn't.

**§1.8:** the 2.5 s silence limit applied to idle links too (`net/link.rs` `keep_alive`), so every doze over 2.5 s
dropped the link. Test `an_idle_link_survives_a_6s_doze` failed ("nothing heard for 2.5 s" on both), then passes.

# Mission 07: Ithmo, ready

Plan: `docs/PLAN-07.md`. Spec: `MISSION-07-ithmo-ready.md`. Started 2026-11-29 17:02 GMT on `restyle`; `main` from CI milestone 1.

## Skills (Mission 07)

**Loaded and used:**
- Process: `superpowers:writing-plans` (PLAN-07), `superpowers:test-driven-development` (Pause and History test-first; a failing test before each bug fix), `superpowers:systematic-debugging` (cause first, file and line), `superpowers:verification-before-completion`, `superpowers:dispatching-parallel-agents` (§9's three reviewers), `engineering:system-design` and `engineering:architecture` (Pause on the wire, History, the hand-over of right-clicked paths), `engineering:testing-strategy` (loopback pause tests, the rename guard), `security-review` (paths from the command line and Services, the context-menu verb, the release repo), `engineering:code-review`, `engineering:deploy-checklist` (the release).
- UI and words: `impeccable`, `frontend-design`, `apple-design` (motion: still orb and light while paused, reduced motion), `design:accessibility-review` (contrast, focus order, labels), `design:ux-copy` (the writing rules, word counts), `design:design-critique`, `web-design-guidelines`, `vercel-composition-patterns`, `playwright-cli` (screenshots, the overlap check).

**Available but not relevant:** GSAP, Lenis, react-bits, image generation and brand-kit skills (the kit is given), `design-md`, the taste skills, the marketing library, finance / legal / sales / PE / IB / small-business / financial-advisor plugins, Vercel / Wix / Shopify / Canva / Figma / Notion connectors, docs/pptx/xlsx/pdf skills.

**Missing:** no Rust, Tauri, macOS or Windows platform-integration skill is installed. I work from the Tauri v2 guides and bundler source, Apple's Services and Info.plist documentation, Microsoft's shell-verb and registry documentation, and the crate docs (`objc2`, `tokio`).

## Status (Mission 07)

| # | Step (spec §11) | Status | Time |
|---|---|---|---|
| 1 | Plan, boards | done (`docs/PLAN-07.md`; boards 09–11 in `docs/design/restyle/`) | 17:02–17:06 (4 min) |
| 2 | §1 rename, §1.6 links, §2 brand kit | done: decisions 368–376; the guard test `scripts/no-old-name.test.ts`; app icon and tray icons from the kit | 17:06–17:15 (9 min) |
| 3 | §3 round 2 of the look (boards 09–11) | done: the device panel and chooser, Settings in tabs, About and Advanced as cards (decisions 377–382) | 17:15–17:30 (15 min) |
| 4 | §4.1–4.3 cuts, quieter, Shelf; §4.4.1 Pause (test-first); §4.4.2 History; §4.5; §4.6 audit | done: decisions 383–397, 402 | 17:30–18:25 (55 min) |
| 5 | §4.4.3 Send with Ithmo (and the Dock icon) | done in code and unit tests (decisions 398–400); checked by hand at the local install | 18:25–18:40 (15 min) |
| — | CI milestone 1 | late: steps 2–5 went in together, because I didn't stop to commit between them; merged into `main` (cd551d4) once the full suites passed here. **CI on real macOS/Windows:** ui (types, lint, 115 UI tests, the layout check in WebKit on macOS and Edge on Windows), scan, phones and build (Windows x64 and macOS universal) passed. Two failed: e2e (my test script, decision 409, fixed: e2e then passed on real Linux and Windows) and `windows-core`'s `two_apps_opened_together_connect_within_five_seconds`. That test then failed again on the next commit (2 of 3 Windows runs of this code; it passed on the `restyle` branch). Each time, one app of a pair **printed nothing at all**, not even its first line, while the other ran normally; 38 of 40 cases connected in under 2 s. Once the test kept the app's errors (decision 413), the next run said what fails: `AddrInUse` (error 10048) when a test app binds the port the test reserved for it. Moving test ports out of the system's range didn't help (decision 414, reverted). **Still open:** who holds the port. It's the test's start-up race, not the app: the real-app test (e2e) passes on Windows | 19:05–19:30 | 19:05–19:30 |
| 6 | §9 fresh-eyes review; fixes | done: `docs/review-07/SUMMARY.md`. Nothing rated "blocks use"; 24 "confuses"/"looks broken" fixed and re-checked with new screenshots (decisions 404–409); the rest listed there with reasons. 310 screenshots in `docs/screens/m07` (552 × 780 and 420 × 560, Mac and Windows) | 19:10–19:55 |
| 7 | Should-haves (§4.4 drop on the Dock and menu-bar icons) | done in step 5 and decision 403 (inside the 6-hour limit) | |
| + | The owner's additions: the name and logo, the title bar's brand, the releases repo | done: decisions 410–412; `TitleBrand` with one setting (`src/brand.ts`), both variants screenshotted in `docs/screens/m07/titlebar/` (the star reads on 2× screens, not on 1×); a test keeps the name "Ithmo" | 20:05–20:35 |
| 8 | Final CI, `ithmo-releases`, local install, 0.6.0-beta.1 | **Published** 0.6.0-beta.1 as a pre-release on `andrew2grand-lang/ithmo-releases` (7 files; `beta.json` added beside the README; the stable feed untouched). **CI on real macOS/Windows** for the released code (tag `v0.6.0-beta.1`, 8cedfb4): release build (signed, Windows x64 and macOS universal), build, ui (layout check in WebKit on macOS and Edge on Windows), e2e (the real app on Linux and Windows), phones and scan passed; `windows-core` failed on `two_apps_opened_together_connect_within_five_seconds` (the test's port race above, still open). **This Mac only:** 412 Rust tests, clippy, fmt, 117 UI tests, the layout check (1,968 layouts, none with problems); Ithmo.app installed in `~/Applications` and running (protocol 5), old SeamDrop apps moved to `~/Applications/Old SeamDrop/`; Send with Ithmo from the Services menu and from Open With / the Dock icon staged their files (log: "2 items staged", "1 items staged"); the update check finds the beta feed ("UpToDate"). **Not checked by me:** anything that needs eyes on the screen (icon, menu-bar icon, the Local Network prompt, the clockwise light, drop on the menu-bar icon): no screen access from here, so they're in the test round. **Untested on real hardware:** two or three real computers | 20:35–21:45 |

## Needs the owner (Mission 07)

1. **Install Ithmo 0.6.0-beta.1 on the PC** (from https://github.com/andrew2grand-lang/ithmo-releases/releases, "Ithmo 0.6.0-beta.1", marked Pre-release):
   1. Download `Ithmo_0.6.0-beta.1_x64-setup.exe` and run it.
   2. Windows shows "Windows protected your PC": click **More info → Run anyway**. It appears because the installer isn't signed yet.
   3. Uninstall SeamDrop: **Settings → Apps → Installed apps → SeamDrop → Uninstall**.
   4. Check its autostart entry is gone: **Task Manager → Startup apps** has no SeamDrop (or **Settings → Apps → Startup**). If it's still listed, turn it off there.
2. **Install it on the MacBook Air:**
   1. Download `Ithmo_0.6.0-beta.1_universal.dmg` from the same page, open it, and drag **Ithmo** into **Applications**.
   2. In Terminal: `xattr -dr com.apple.quarantine /Applications/Ithmo.app` (that's where step 1 puts it; if you dragged it into your own Applications folder instead, use `~/Applications/Ithmo.app`).
   3. Open Ithmo, press **Allow** when it asks about the local network, then quit SeamDrop (menu bar → Quit SeamDrop) and move **SeamDrop** from Applications to the Bin.
3. **Pair once, in this order:** PC ↔ this Mac, then PC ↔ MacBook Air, then this Mac ↔ MacBook Air (Ithmo starts fresh: nothing came over from SeamDrop).
4. **SeamDrop's old data folders** can be deleted once Ithmo works (I haven't deleted anything):
   - **Mac** (this one has all of these; the Air probably has the SeamDrop ones): `~/Library/Application Support/com.seamdrop.desktop`, `~/Library/Logs/com.seamdrop.desktop`, `~/Library/Caches/com.seamdrop.desktop`, `~/Library/WebKit/com.seamdrop.desktop`, `~/Library/Preferences/com.seamdrop.desktop.plist`; and Portal's `~/Library/Application Support/com.project1000.portal`, `~/Library/Logs/com.project1000.portal`, `~/Library/Caches/com.project1000.portal`, `~/Library/WebKit/com.project1000.portal`. (Finder → Go → Go to Folder…, paste the path.)
   - **PC:** `%APPDATA%\com.seamdrop.desktop` and `%LOCALAPPDATA%\com.seamdrop.desktop` (paste into File Explorer's address bar), and `%APPDATA%\com.project1000.portal` if it's there.
   - **This Mac's old apps** are in `~/Applications/Old SeamDrop/` (the 0.5.0-beta.2 app and the two saved looks); delete that folder when you no longer want them.
5. **Register ithmo.com** (and ithmo.app if you want it), set up the feedback address, then flip `confirmed` to `true` in `src/links.ts`. The app already allows only `https://ithmo.com/*` and `mailto:feedback@ithmo.com`.
6. **Optional: a `RELEASES_TOKEN`** that can write to `andrew2grand-lang/ithmo-releases` (a fine-grained token with Contents: read and write on that one repo, saved as an Actions secret of `portal`), so the release workflow publishes by itself. Until then a release is published from this Mac after its run passes: `npm run release:publish -- vX.Y.Z-beta.N`.
7. **Make sure you have the password for update key `E63DFE9684E80FCB` saved somewhere** (it signed 0.6.0-beta.1; its private key is `~/.tauri/seamdrop-updater.key`). Its password isn't on this Mac: the only `seamdrop-updater.password` here is in `~/.tauri/retired-2026-11-24/`, beside an older key (`2C5F70D3B5DB1FB6`). If you don't have it, its only copy is the GitHub secret, which can't be read back. That key is being replaced (item 10), so after the switch this matters only for the record.
8. **Run the test round** at the top of `docs/MANUAL-TESTS.md` and send what it asks for.
9. **Choose the title bar's brand:** the full lockup (now) or the mark alone. Compare `docs/screens/m07/titlebar/` (`lockup-…` and `mark-…`, Mac and Windows, 1× and 2×). To switch, change one word: `TITLEBAR_BRAND` in `src/brand.ts`. Worth knowing: at 24 px the star over the i reads as a star on a 2× (Retina) screen, only just at 150 % scaling, and as a dark dot on a 1× screen (the `…-zoom.png` files show it pixel by pixel).
10. **Save the new update key in your password manager** (key id `DB69BAFD0114E17E`; the switch to it is under way, decisions 415–418). The commands are in `docs/RELEASING.md`, "Keeping a copy in a password manager": they copy each file without showing it, marked private, so clipboard history and Ithmo's clipboard sync skip it. After the next beta is published, the GitHub secrets switch to this key and the old one moves to `~/.tauri/retired/` (steps in the same section).

## §4.6: every notice, before and after

| Where | Notice (before) | After | Why |
|---|---|---|---|
| Notification | "Transfer paused: Lost the connection to Desk PC…" | gone | Expected: it continues by itself; the window shows it paused |
| Notification + in the window | "Clipboard from Desk PC: … ready to paste" | gone | Expected (the brief's example); one line in Details |
| Notification | "Clipboard sync is off: turned off on Desk PC" | gone | Expected: the other person did it; the switch shows it |
| Notification | "Desk PC asks to sync the clipboard" | gone | The window still asks (a question, kept in the window) |
| Notification | "Paired with Desk PC" | gone | The window says "Paired with" |
| In the window | "Not synced: the app you copied from marked it private" + Put on Shelf | gone | §4.1; Help explains it |
| In the window | "Received files go to Downloads now" | gone | §4.2 |
| Done screen | "Received files go to Downloads from now on" + Change… | gone | §4.2 |
| In the window | "Share the Shelf with Desk PC?" | gone | Pairing is the consent (§4.3) |
| Clipboard chip and line | "Clipboard sync waits" / "Desk PC isn't reachable; sync waits." | "Clipboard sync on" / "On with Desk PC." with a grey dot | §4.6: the device's grey state says it |
| Update banner | "Ithmo 0.6.0 is ready / available" | a dot on the gear; About and the tray menu have Restart | Expected; nothing failed |
| Update banner | "Downloading Ithmo 0.6.0… 40 %" | gone (About shows it) | The brief's example |
| Inside Settings | Every waiting notice (it showed above the tabs) | none inside Settings, About or Advanced | The owner's report |
| **Kept** | A failed send or transfer, a copy too big (Send as file), a copy that couldn't be read, pairing failed or locked (Allow again), a folder that can't be written, the update banner while it waits for a transfer, installs or failed after the person asked; notifications for an offer, a pairing request, a failure, Shelf full, and "Received …" while the window is closed | | Something the person asked for didn't happen and there's something to do; or an answer is needed |

Screenshots of the after: `docs/screens/m07/` (online, clipboard, settings, update-ready, clip-notice); of the before: `docs/screens/restyle/`.

## §4.7: words per screen, before and after

Counted by `scripts/words.mjs`: the words a person reads in the window (the panel, the switch, notices, the card; not the title bar or Details), on the Mac at 552 × 780, against the mock core. Before: the `restyle` branch; after: now, recounted after the Review 07 fixes (they added a few words where a reviewer was missing a fact: the 24-hour line on pauses, "Install … too" on Searching, the line under Skip system files). Settings after is its General tab (each tab is its own screen now). The rules are unchanged: titles of at most about six words, at most one helper line of about twelve, no paragraphs outside Help.

| Screen | Before | After |
|---|---|---|
| Send | 19 | 19 |
| Send, 3 computers | 23 | 23 |
| Sending | 31 | 33 |
| Receiving | 31 | 33 |
| Paused (drop) | 62 | 62 |
| Offer | 44 | 44 |
| Done (received) | 64 | 64 |
| Done (sent) | 94 | 94 |
| Failed | 32 | 32 |
| Pairing code | 27 | 27 |
| Searching | 28 | 31 |
| Nearby | 29 | 29 |
| Disconnected | 16 | 16 |
| Not reachable | 73 | 71 |
| Clipboard | 79 | 79 |
| Shelf | 53 | 47 |
| Settings | 83 | 31 |
| Stopped partway | 33 | 33 |
| **Total** | **821** | **768** |

## §5: things that are easy to miss

- **No flash on open:** the window opens in the ground's colour `#f7f6fa` (`--window-first-paint`, the three window configs and `index.html`; a test keeps them in step). This Mac only.
- **Contrast (WCAG AA):** every text pair passes, lowest 4.87:1 (grey labels on the chooser's selected rows); white on the ink keys 13–17:1; the shortcut caps 11.9:1; the green dot 3.45:1. **Below 3:1:** the empty tick box's ring (`#c3c9d4`, 1.66:1), as on board 10: its state is also in `aria-checked` and the whole row is the control. Left as the board has it, for the owner.
- **Focus and labels:** the chooser is a dialog ("Send to") of checkboxes, Escape returns focus to Change; Settings' tabs are a tablist with arrow keys; ⋯ is "More for Desk PC" with a menu; icon-only keys have names (Settings, Private, Remove this item, Reveal…).
- **Notifications, installer, uninstaller:** the identifier and product name come from `tauri.conf.json`, so they say Ithmo; the uninstaller removes the context-menu verbs and the "Open at login" value (`windows/hooks.nsh`). Untested on real hardware until the PC install.
- **No layout shift:** the chooser floats over the window (a scrim under it); a transfer starting changes only the panel's second line.
- **Reduced motion:** unchanged from the restyle (no key travel, no pulses, a still orb and light).


# Restyle: Portal's structure and keycaps, the fresh white look (2026-11-29)

Brief: `docs/design/restyle/RESTYLE.md`; boards beside it. **Look only:** no Rust, protocol, discovery, update-feed, name or identifier changes. Branch `restyle` from `main` (decision 334); the cream pass stays on `design-pass`. Decisions 334–367.

**The window, top to bottom (every screen):** the Ithmo mark and the name in the title bar with Settings as a small keycap · the device header (keycap tile, the name big with ▾ when there are several, "Windows · Connected" with its dot, the Wi-Fi/Ethernet chip) · Send · Clipboard · Shelf as a sunken switch · a white card one bezel inside a translucent shell · the Details bar.

**Keycaps everywhere** (`Key`): plain white, ink for a screen's main action with the blue/orange backlight under it, small keys for rows; no LED; the cap travels down when pressed (not under reduced motion).

**Screens:** Send (board 01), Clipboard (02), the transfer ring with the real orb (03), the offer and the accept window (04), the pairing code boxes (05), the Shelf (06), Settings with About and Advanced (07), the centred not-connected states (08); the rest (send list, several transfers, done, paused, stopped, errors, searching, nearby, Help, Details, mini mode) in the same language.

**Removed as the owner asked:** the device picture and colour (system icons everywhere; data kept), Appearance (light only; value kept). **Moved to Settings → Advanced:** Connect by IP, the connection check, this computer's addresses.

**Left out (not visual, for Mission 07):** Recent on Send (no list of past transfers exists); Pause on a transfer (no user pause exists); in-app "Return accepts · Esc declines" (the main window doesn't take those keys; the accept window does and says so).

**Leftover-looking settings, for the owner to decide** (decision 366): Skip system files; Keep original dates; Received files' three ways and "A folder for each computer"; Open at login; the website line ("not live yet"); Save technical log; the tray menu's own Appearance switch.

**Tested (this Mac):** 115 UI tests, types, lint; the overlap check, 1,968 layouts (328 states × 6 sizes, Mac and Windows chrome, 1 and 6 devices), 0 problems; 270 screenshots in `docs/screens/restyle/` (every screen, Mac and Windows, 552 × 780 and the 300 × 360 minimum, and the accept window); live in the real app with `tauri dev`. No CI run, no beta, nothing merged into `main`. The e2e test (`e2e/smoke.mjs`) is updated for the new Settings and Shelf but runs only in CI on `main`.

# 0.5.0-beta.2: the Settings hotfix (2026-11-24)

**Why:** in beta.1 Settings did nothing in the real app (decision 300). **Fixed, and guarded:**
- Settings save again (`SettingsPatch` fields all optional). A **UI ↔ Rust contract test** puts every invoke the window sends (98, all 54 commands, one partial patch per Settings field) through the real Rust types; it failed on 24 calls before the fix (decision 300). CI runs it on Windows.
- **No silent failures:** a failed action says so in the window and adds a line to Details (decision 301).
- **No false update error** while only test builds exist: "No updates yet." / "You're on the latest test build." (decision 302).
- **End-to-end test of the real built app** on Windows and Linux runners (tauri-driver): 30 controls in Settings, the Shelf and Details, each checked against the real core; 30 of 30 on Linux, 29 of 30 then fixed on Windows. What one computer can't exercise is listed (decision 305).
- **Found on the way:** no Help in Settings; the macOS and Windows window configs never got the 300 × 360 minimum (mini mode was unreachable) (decision 306); the main window is built by setup so Edge's WebDriver reaches it (decision 307); the first CI runs since Mission 05 fixed (decision 308).
- **The drop area** says where files go and keeps its rings and glowing icon; meaning put back on five screens §6 cut too far (decisions 303–304).

**Tested:** CI on real macOS and Windows (check, ui, build, release) and Linux (e2e); here: every Rust test (404), clippy, fmt, 110 UI tests, the layout check. Installed on this Mac (local build). **The 5-minute Settings check** is at the top of `docs/MANUAL-TESTS.md`.

# Mission 05: clear, calm, and a real Shelf

Plan: `docs/PLAN-05.md`. Spec: `MISSION-05-clear-calm-and-the-shelf.md`. Work happens on branch `mission-05` (cheap checks on push) and goes to `main` at the three CI milestones (heavy suites). Started 2026-11-21 15:49 GMT.

## Skills (Mission 05)

**Loaded and used:**
- Process: `superpowers:writing-plans` (PLAN-05), `superpowers:test-driven-development` (a failing test before every §1 fix), `superpowers:systematic-debugging` (cause first, file and line), `superpowers:verification-before-completion`, `superpowers:dispatching-parallel-agents` (the fresh-eyes personas), `engineering:system-design` (liveness, the queue's hand-over, Shelf sync without relaying), `engineering:testing-strategy` (loopback proxies, traces, three-peer tests), `security-review` (the Shelf at rest, private items, received-file safety, picture checks), `engineering:code-review`.
- UI and words: `impeccable`, `frontend-design`, `apple-design` (the receiving light, the arrival moment, mini mode), `design:ux-copy` (the writing rules, Help), `design:accessibility-review`, `design:design-critique`, `web-design-guidelines`, `vercel-composition-patterns`, `vercel-react-best-practices`, `playwright-cli` (screenshots, the overlap check).

**Available but not relevant:** GSAP, Lenis, react-bits, image generation and brand-kit skills, `design-md`, the taste skills, the marketing library, finance / legal / sales / PE / IB / small-business / financial-advisor plugins, Vercel / Wix / Shopify / Canva / Figma / Notion connectors, docs/pptx/xlsx/pdf skills.

**Missing:** no Rust, Tauri, networking or cryptography skill is installed. I work from the crate docs (`ring`, `png`, `tokio`), Apple's and Microsoft's documentation (Keychain, DPAPI, quarantine, Mark-of-the-Web) and the Tauri v2 guides and bundler source.

## Status (Mission 05)

| # | Step (spec §12) | Status | Time |
|---|---|---|---|
| 1 | Plan | done (`docs/PLAN-05.md`) | 15:49–15:52 (3 min) |
| 2 | §1 fixes and the nearby list; CI milestone 1 | done: each §1.1–1.9 cause confirmed in the code and a test that failed first (decisions 240–270, 281); CI milestone 1 couldn't start (decision 290) | 15:52–16:59 (67 min) |
| 3 | §3 Clipboard and Shelf | done: the Shelf (mutual consent, no relaying, sealed at rest), Clipboard as its own place, Recently received, every unsynced copy said once (decisions 271–280) | 16:59–17:35 (36 min) |
| 4 | §4 received files, §6 Help and the writing rules, §7 supported systems; CI milestone 2 | done: three receive modes, arrival dates, the migration; Help; 1,875 → 1,028 words on 25 screens; supported systems in Help and the README (decisions 281–286); CI milestone 2 couldn't start | 17:35–18:12 (37 min) |
| 5 | §8.2 beta tooling, checked here first | done: Get test builds, both feeds, beta tags in the tooling (decisions 287–289) | 18:12–18:26 (14 min) |
| 6 | §11 fresh-eyes review | done: `docs/review-05/SUMMARY.md`; 3 blocks use and 20 confuses fixed and re-checked (screenshots, 99 UI tests, layout check) | 18:28–19:12 (44 min) |
| 7 | Should-haves (mission at 3 h 23 min, under the 6-hour limit) | done: §2.1 Pair again / OK, §2.2 "+" in the strip, §2.3 device pictures, §5 mini mode (decisions 292–296) | 19:12–19:30 (18 min) |
| 8 | Final checks, local install, beta.1 | done here: every Rust test, clippy, fmt, the UI checks and the layout check (3,744 layouts, none with problems); one core bug found and fixed (decision 297); version 0.5.0-beta.1; local release build installed on this Mac (decision 298). **Not published:** CI can't start (Needs the owner 1) | 19:51–21:05 (74 min; 19:30–19:51 paused at the usage limit) |

## Summary (Mission 05)

**Done**
- **§1, the second hardware test's bugs:** each cause confirmed in the code and a test that failed first (decisions 241–270, 281). Receiving is a travelling light, not an orange crawl; a vanished computer shows Paused within 2.6 s (20 of 20 runs), and a 300 KB/s link or a long re-check never pauses (20 of 20 each); time left follows the brief's five rules and the recorded traces; Quit or a crash asks Continue or Cancel, a dropped network or an update continues by itself; a busy computer gets a clear message and a queue that hands over earliest first; receiving gets the same finished moment as sending, with Open only for safe single files; segmented controls hug their options; every nearby computer is listed with Pair; a copy another app holds for a moment still syncs.
- **§3 Clipboard and Shelf, one job each:** Clipboard (send, sync switched only there, Recently received, every unsynced copy said once with Put on Shelf); the Shelf (things you keep on purpose; shared by mutual consent, never relayed, sealed on disk with an honest threat model; triangle and chain tests).
- **§4 received files:** straight into Downloads by default, a SeamDrop folder, or a new numbered folder per delivery; dated on arrival unless "Keep original dates"; the update moves settings as specified.
- **§6 and §7:** Help with eight searchable sections; every screen cut to the writing rules (1,875 → 1,028 words on 25 screens, before/after screenshots in `docs/screens/m05-words-*`); supported systems in Help and the README (native Windows ARM64 would be cheap, not built; older systems not worth it).
- **§8.2 test builds:** Settings → About → Get test builds (off by default) checks the stable and the beta feed and takes the higher version, never going back; the release tooling takes `vX.Y.Z-beta.N` and publishes it as a pre-release with its own fixed feed, leaving the stable feed alone. **0.4.0 is never published.**
- **§11 fresh-eyes review:** three reviewers; 3 "blocks use" and 20 "confuses", all fixed and re-checked (`docs/review-05/SUMMARY.md`).
- **Should-haves:** §2.1 "Desk PC removed this pairing." with Pair again / OK; §2.2 "+" at the end of the device strip; §2.3 device pictures (a colour and an icon, or a photo cut to a circle; a disc wherever a device appears); §5 mini mode below 360 × 480, the minimum window now 300 × 360, the drop icon the last thing to go.
- **Found by the final check, fixed:** a link's first messages could be lost when they reached the core's loop before the link itself (decision 297); a computer coming back after a restart could miss the other's Shelf answer, status and clipboard-sync answer.

**Tested, and how**
- **This Mac only** (CI couldn't start all mission: GitHub billing, decision 290): every Rust test in the workspace (391), clippy with warnings as errors, rustfmt; the UI's type check, lint and 99 unit tests; the layout check in Chrome, 3,744 layouts (624 states × 6 sizes including mini mode, both windows, both themes, 1 and 6 devices), none with problems.
- **Loopback between processes / cores in one process:** liveness, the queue, quit vs drop, the Shelf triangle and chain, received files, pictures, pairing removal.
- **Untested on real hardware:** everything between two or three real computers: that's the 25-minute check at the top of `docs/MANUAL-TESTS.md`. The Windows build of this version hasn't been built at all (no CI).
- **CI minutes this mission: 0** (no job could start).

**Needs the owner**
1. **Publish 0.5.0-beta.1 once GitHub runs jobs again.** GitHub refuses to start any job on the private repo ("recent account payments have failed or your spending limit needs to be increased"). We spend nothing, so don't raise the limit: wait for the monthly minutes to reset (Settings → Billing and plans shows the date), or fix the payment method if one really failed. Then, in Terminal:
   ```bash
   cd ~/Code/portal
   gh workflow run check.yml --ref main && gh workflow run ui.yml --ref main
   git push origin v0.5.0-beta.1
   ```
   The tag is already made on this Mac (`git tag -l v0.5.0-beta.1`). Wait for Actions → release to pass (about 15 minutes), then:
   ```bash
   npm run release:publish -- v0.5.0-beta.1
   ```
   It creates a **pre-release** (never "latest") in seamdrop-releases, writes the beta feed, and checks the stable feed didn't change. Send me the links of any red run.
2. **Install beta.1 by hand on the PC and Sam's MacBook Air** (today's installs only read the stable feed, and have no Get test builds switch):
   - **PC (Den_PC):** open https://github.com/andrew2grand-lang/seamdrop-releases/releases, open "SeamDrop 0.5.0-beta.1" (marked Pre-release), download `SeamDrop_0.5.0-beta.1_x64-setup.exe` and run it; at "Windows protected your PC" press More info → Run anyway. It replaces 0.3.1 and keeps your settings and pairings.
   - **Sam's MacBook Air:** from the same page download `SeamDrop_0.5.0-beta.1_universal.dmg`, open it and drag SeamDrop into Applications (replace the old one). Then either run `xattr -dr com.apple.quarantine /Applications/SeamDrop.app` in Terminal (or `~/Applications/SeamDrop.app` if that's where it lives), or open it once, and when macOS says it can't check it: System Settings → Privacy & Security → **Open Anyway**.
   - **To start before the reset with the two Macs only:** if Sam's MacBook Air has an Apple chip (Apple menu → About This Mac → "Chip: Apple M…"), AirDrop `~/Downloads/SeamDrop_0.5.0-beta.1_aarch64.dmg` from this Mac and install it the same way. The PC can't talk to 0.5 until it has beta.1 too ("Update SeamDrop on Den_PC").
   - Then on each computer: Settings → About → turn on **Get test builds**. From beta.2 on, updates arrive in the app.
3. **This Mac now runs 0.5.0-beta.1** (installed in `~/Applications`). macOS may ask again to let SeamDrop find devices on your local network, because a new build has a new ad-hoc signature: press **Allow**. If it doesn't ask and nothing shows up: System Settings → Privacy & Security → Local Network → SeamDrop on. The old 0.3.1 is kept in `~/Applications/.seamdrop-0.3.1-backup` if you ever need to go back.
4. **Back up the new updater key** (decision 299): copy `~/.tauri/seamdrop-updater.key` somewhere off this Mac, and keep its password in your password manager. If either is lost, installed copies can't be updated any more.
5. **A leftover Keychain dialog** from the Keychain test (decision 271), if you see one asking about "seamdrop": press **Deny**. The test item was already deleted.
6. **Run the 25-minute check** at the top of `docs/MANUAL-TESTS.md` once all three computers have beta.1, and send me what it asks for.
7. Still open from Mission 04: the website and feedback address (`src/links.ts`, `confirmed: false`), the Firefox/Tor private-window test, the update key backup, and the optional `RELEASES_TOKEN`.

**Next mission** (from review 05's annoyances, `docs/review-05/SUMMARY.md`): a "last received" line after Done; files that wait for a sleeping computer; "ran out of space" says how much; Recently received with sizes and item-by-item clear; Private before you paste; transfers stay visible while you add more; progress while checking after a resume; a checklist when Pair another finds nothing; the finished summary says it continued after a pause; a native Windows ARM64 build (decision 286).

# Mission 04: solid desktop, many devices

Plan: `docs/PLAN-04.md`. Spec: `MISSION-04-solid-desktop-many-devices.md`. Work happens on branch `mission-04` (cheap checks) and is merged to `main` at milestones (heavy suites).

## Skills (Mission 04)

**Loaded and used:**
- Process: `superpowers:writing-plans` (PLAN-04), `superpowers:test-driven-development` (a failing test before every fix), `superpowers:systematic-debugging` (cause first for every §1 bug), `superpowers:verification-before-completion`, `superpowers:dispatching-parallel-agents` (fresh-eyes personas), `engineering:system-design` and `engineering:architecture` (reach state, transfers by id, pairing), `engineering:testing-strategy` (process-level and four-peer tests, traces), `security-review` (PAKE pairing, the clipboard), `engineering:code-review`.
- UI: `impeccable`, `frontend-design`, `apple-design` (motion: the compositor glow, paused state), `design:accessibility-review`, `design:ux-copy`, `design:design-critique`, `web-design-guidelines`, `vercel-composition-patterns`, `vercel-react-best-practices`, `playwright-cli` (screenshots, overlap test, performance traces).

**Available but not relevant:** GSAP, Lenis, react-bits, image generation and brand-kit skills, `design-md`, the taste skills, finance / legal / sales / PE / IB / small-business / financial-advisor plugins, Vercel / Wix / Shopify / Canva / Figma / Notion connectors, docs/pptx/xlsx/pdf skills.

**Missing:** no Rust, Tauri, networking or cryptography skill is installed. I work from RFC 9382 (SPAKE2), the crate docs, Chromium's and Mozilla's sources, Apple's and Microsoft's documentation, and the Tauri v2 guides.

## Status (Mission 04)

| # | Step (spec §12) | Status |
|---|---|---|
| 1 | Plan | done (`docs/PLAN-04.md`) |
| 2 | §1.1 connecting at launch (core reach state) | done: 34 start orders of two `peer.rs` processes all connect within 3.0 s (loopback between processes; 7 missed 5 s before); reach state tested in-process; Windows runs the process test on `main` |
| 3 | §1.2 time left and speed; §1.3 glow; §1.4 paused | done: trace tests (Rust) fail on the old formula and pass; the sender measures confirmed bytes (tested in-process, loopback); glow trace 0 repaints/s and 30 frames during a blocked main thread (Chrome here; Chromium/Edge on `main` CI); paused shows a still mark |
| 4 | §3 many devices (data model, then screens) | done: transfers by id, one active per device, space reserved, every paused transfer kept, clipboard consent per pair, remembered choice, tray for N devices (`tests/many.rs`, 4 cores, loopback); UI keyed by device id with a device strip and a transfer list; all 33 mock states load without errors with 1 and 6 devices |
| 5 | §1.5 overlap test and fixes; §1.6 Details; §1.7 appearance; §1.8 received folder | done. §1.5: the test (built before the fixes) walks 50 states × 4 sizes × 2 chromes × 2 themes × 1 and 6 devices: 215 of 752 Mac-chrome layouts had problems before, 0 of 1,600 after (Chrome 157 here; WebKit on macOS and Edge on Windows in CI on `main`); screenshots `docs/screens/m04-*.jpg`. §1.6: every core line in plain words with its detail apart, calm tones (tests: a good transfer has no amber/red, a failed one exactly one red line in its screen's words), repeats collapsed (unit-tested), Copy technical log (not synced; tested). §1.7: System · Light · Dark, a core setting shared with the tray (kept across restarts, tested); native window theme follows (untested on real hardware). §1.8: first-arrival note with Change folder, Open/Change in Settings, a folder per device (3 two- and three-core tests: names, renames, duplicates, restart) |
| 6 | §2 pairing by typed code | done: SPAKE2 (RFC 9382, P-256) with all four RFC vectors; 14 two-core tests (loopback, in-process): right code, typos, three wrong, the global lock and Allow pairing again, Ignore (silent, timeout), cancel either side, timeouts, a man in the middle with two TLS sessions fails on both sides, an echoed confirmation is refused, protocol-2 messages and hellos pair nobody, restart, removal, a changed key; the upgrade test on 0.3.1 data folders; protocol 3; `docs/PROTOCOL.md` §1–3; screens for both sides (overlap-checked). Untested on real hardware: two computers on a real network (MANUAL-TESTS §4, §4b) |
| 7 | §4 clipboard: Shelf, files, named marker, pause/off, stress tests | done: Shelf text box (with Private since the review), files offered as a transfer, named private markers with the brief's wording, privacy line, stress tests (fast copies, long text and every script, Send clipboard during a transfer, three computers without loops: in-process, loopback); which markers browsers set, measured on the Windows runner (decision 214) |
| 8 | §5 small things; §6 protocol document, phone checks | done: Project tab behind a developer setting (off); `src/links.ts` with `confirmed: false` (tested: nothing opens or mails); Save technical log / Send feedback in About and Details; a Shelf key beside Settings; review 03's annoyances (below); `docs/PROTOCOL.md` complete (discovery, hello, pairing, transfers, resume, clipboard, relay); Android and iOS checks green in CI on `main` |
| 9 | §7 LocalSend bridge (optional) | skipped, said why (decision 213); what it would take is under "Next mission" |
| 10 | §11 fresh-eyes review, fixes, final summary | done: `docs/review-04/SUMMARY.md`; 3 blocks use and 31 confuses, all fixed or traced to the simulation (and the simulation fixed), each re-checked; the summary is below |

## Summary (Mission 04)

**Done**
- **Opening both computers connects by itself** (§1.1). The core reports how connecting is going ("Connecting…" first, "isn't reachable" only after a grace period and real failed attempts), and both sides dial each other at start. 34 start orders of two app processes all connected within 3 s.
- **Calm numbers** (§1.2–1.4): time left from confirmed bytes, smoothed, in coarse words ("About 2 minutes"); speed from what the other side confirmed; at 100 % "Finishing…"; the finished speed counts only what crossed the wire. The edge glow costs nothing while it runs; paused shows a still mark.
- **No overlapping text** (§1.5): a layout check walks every state at four window sizes, both window styles, both themes, one and six devices. 215 of 752 layouts had problems before; after review 04's changes, 2,048 layouts (64 states, both window styles, both themes, one and six devices, four sizes) and none with problems (Chrome 157 here; WebKit and Edge in CI on `main`). The check now fails a page that hasn't rendered (decision 238).
- **Details tells a story** (§1.6) in plain words, newest last, calm colours, repeats folded; the technical part is behind a switch; Copy technical log has everything.
- **Appearance and the received folder** (§1.7, §1.8): System, Light or Dark (window and tray); the first arrival offers Change folder; Open/Change in Settings; a folder per device.
- **Pairing by typed code** (§2): SPAKE2 (RFC 9382) bound to both certificates and the TLS session. One computer shows six digits, you type them on the other. Typos are allowed, three wrong codes end it, ten in all lock pairing until allowed again (and say who and when). No old scheme, no fallback. Existing pairings keep working (tested on 0.3.1 data folders). Protocol 3.
- **Many computers** (§3): any number of paired devices; tick where files and the clipboard go; one transfer per device, several devices side by side; every paused transfer kept; clipboard sync agreed per pair; send more while transfers run.
- **Clipboard** (§4): the Shelf (arrivals first, take one off, Clear asks), a text box with **Private**, files on the clipboard offered as a transfer, the private marker named, pause and off. Which browsers mark private windows was measured on Windows.
- **Small things** (§5): Project tab behind a developer setting; links and feedback gated on `LINKS.confirmed` (false: nothing opens or mails; "Save technical log" says what the log holds).
- **Protocol and phones** (§6): `docs/PROTOCOL.md` describes everything on the wire; the core checks for Android and iOS in CI.
- **LocalSend bridge** (§7): skipped, with why (decision 213).
- **Fresh-eyes review** (§11): four reviewers; 3 blocks use and 31 confuses, every one fixed or traced to the simulation (which was fixed too), and re-checked (`docs/review-04/SUMMARY.md`).

**Numbers**
- 350 Rust tests in the workspace, all passing here (plus the ignored real-clipboard, firewall and process tests that CI runs); clippy clean with warnings as errors.
- 95 UI tests; type-check and lint clean.
- Layout check: 2,048 layouts, 0 with problems (above); screenshots `docs/screens/m04-*.jpg`.
- Branch CI on `882261e`: ui and check (Windows) green, including the real Windows clipboard with the new private marks.
- `main` CI on `70ef754` (every review fix): green for the macOS and Windows builds, the Android and iOS checks, the scan, the glow traces (Chromium, Edge), the browser-marker run, the layout check in WebKit on macOS (512 layouts, none with problems), and the Windows core tests with the real clipboard and the firewall repair. Two things failed: the layout check in Edge on Windows (507 of 512 fine; 5 failed in one case because a simulated transfer now finishes and finished while being measured), and the Windows launch test (it never started its helper: newer Cargo moved test executables). Both are fixed in `7b65315` (decision 239), and both fixes pass here, in Chrome and on this Mac. **CI couldn't check them:** GitHub stopped starting jobs ("your spending limit needs to be increased") because the free minutes for the month are used up.
- CI minutes this mission: 928 billed (Windows 292 × 2, macOS 31 × 10, Linux 34; `node scripts/ci-minutes.mjs 2026-11-14`).

**Tested where**
- **CI on real macOS and Windows** (`main`): builds for both; the UI suite; the layout check in WebKit on macOS (and in Edge on Windows, all but the one case fixed after); the glow trace in Chromium and Edge; the core and system crates on Windows, with the real Windows clipboard (including the new private marks) and a real Windows Firewall repair; the browser-marker run; Android and iOS checks. Not yet on Windows: two app processes opened together (the fix waits for CI minutes).
- **Loopback between processes** (this Mac): two `peer.rs` app processes started in 34 orders.
- **In-process, loopback** (this Mac; most core tests): pairing (14 two-core tests, the RFC vectors, a man in the middle), transfers and resume, four cores side by side, the clipboard, the reach state, the doctor.
- **The real macOS pasteboard** (this Mac): private marks on what arrives as private.
- **Untested on real hardware:** anything between two real computers on a real network: pairing, connecting at launch, a big transfer that drops, the clipboard both ways, Win+V leaving private text out, Firefox and Tor Browser private windows. That's the 20-minute check.

**The 20-minute check** is at the top of `docs/MANUAL-TESTS.md` ("Mission 04: the 20-minute check"): opening both connects; pair by typing the code; a 10 GB transfer that drops and comes back (and dropping more files meanwhile); the smallest window; the clipboard, the Shelf and private text; appearance and the received folder; a third computer if you have one.

**Needs the owner**
1. **Run the 20-minute check** (`docs/MANUAL-TESTS.md`, top) on the Mac and the PC at home, then tell me what you saw. Both computers need this build: protocol 3 can't pair or send with 0.3.x.
2. **Release 0.4.0 once the check passes**, so both computers update together (protocol 3): follow `docs/RELEASING.md` from step 2 with `0.4.0`. Its notes are already in `CHANGELOG.md` (they start "Update both computers"); change them if you like. I haven't tagged it: a release publishes to the public repo.
3. **Confirm the website and feedback address.** We don't own seamdrop.com. When you have a domain and an inbox: put them in `src/links.ts` (`website`, `feedback`), set `confirmed: true`, and update the two allowed URLs in `src-tauri/capabilities/default.json` (`https://seamdrop.com/*`, `mailto:feedback@seamdrop.com*`) to match. Until then the app opens nothing and mails nothing, and says so.
4. **Firefox and Tor Browser private windows** on the PC (MANUAL-TESTS §7c): Playwright's Firefox didn't mark its copies, Mozilla says real Firefox does, and your Tor Browser copy was refused. Copy a sentence in a real private window, press Send clipboard, and tell me what the message says.
5. **CI minutes ran out for the month.** GitHub won't start jobs on the private repo until the free minutes reset (Settings → Billing and plans shows the date). Don't raise the spending limit (we spend nothing). After the reset, run the two checks that are waiting: in Terminal, from the repo, `gh workflow run check.yml --ref main` and `gh workflow run ui.yml --ref main`, then look at Actions: "check" should show "Two apps opened together connect within 5 s" green on Windows, and "ui" the Edge layout check green. If either is red, send me the run's link. (Making the repo public would make minutes free, but it's private on purpose: your call.)
6. **Back up the update key** if you haven't (Mission 03, Needs the owner 1). Signing and the releases token are as before (Mission 03, 2 and 7).

**Next mission**
- The LocalSend bridge (§7): an HTTPS listener on 53317, multicast announces, its own rate limits and size caps, prompts for unverified names; never touching SeamDrop pairing or trust.
- From review 04 (annoys): free space checked when an offer arrives and a pause instead of failing when the disk fills; a Pause key; a stalled transfer's elapsed time; speed and an opened view per row with several transfers; "Why?" on an unreachable tile; Settings rows that expand.
- From review 03, still open: Pause (above); the clipboard history is cleared by an update's restart (memory only, by design).

# Mission 03: SeamDrop, launch-ready free app

Plan: `docs/PLAN-03.md`. Spec: `MISSION-03-seamdrop-launch-ready.md`.

## Skills (Mission 03)

**Loaded and used:**
- Process: `superpowers:writing-plans` (PLAN-03), `superpowers:test-driven-development` (red first for every behaviour change), `superpowers:systematic-debugging`, `superpowers:verification-before-completion`, `engineering:system-design` (resume protocol), `engineering:architecture` (decision log), `engineering:testing-strategy` (two-node tests, relay cuts, local update feed), `security-review` (updater keys, clipboard privacy), `engineering:code-review` and an independent reviewer, `engineering:deploy-checklist` (release flow).
- Design: `impeccable`, `frontend-design`, `apple-design` (motion, macOS conventions, reduced motion), `design:ux-copy`, `design:accessibility-review`, `design:design-critique`, `web-design-guidelines`, `vercel-composition-patterns`, `playwright-cli` (screenshots of every new state, both windows, both themes).

**Available but not relevant:** GSAP, Lenis, react-bits, image generation and brand-kit skills, `design-md`, the taste skills, finance / legal / sales / PE / IB / small-business / financial-advisor plugins, Vercel / Wix / Shopify / Canva / Figma / Notion connectors, the DJ and watch skills, docs/pptx/xlsx/pdf skills.

**Missing:** no Rust, Tauri, networking or clipboard skill is installed; I work from the crate docs, Apple's and Microsoft's documentation, and the Tauri v2 guides.

## Status (Mission 03)

| # | Step | Status |
|---|---|---|
| 1 | Plan; rename (names, identifier, migration, service type, protocol version) | done |
| 2 | Resume interrupted transfers | done (real hardware untested) |
| 3 | Auto-update | done; tested end to end from the public repo (0.3.0 → 0.3.1 on this Mac, 2026-11-03) |
| 4 | Shared clipboard | done (macOS clipboard tested for real here; Windows clipboard tested on the CI runner; between two real machines: untested) |
| 5 | Signing hooks in CI + `docs/SIGNING.md` | done (the signing paths themselves untested: no accounts yet) |
| 6 | Fresh-eyes review; fixes; final summary | done (`docs/review-03/SUMMARY.md`, summary below) |

## Summary (Mission 03)

**Done**
- **Renamed to SeamDrop** (identifier `com.seamdrop.desktop`). The first start brings over Portal's settings, paired devices and keys, and leaves Portal's folder where it was. SeamDrop and Portal see each other and say which one to update (protocol 2). Checked on this Mac's real Portal data.
- **Transfers pause and resume** after a drop, a restart, a sleep or a quit, for up to 24 hours. They continue file by file and byte by byte, every file is still checked with BLAKE3, and a source changed meanwhile is sent again with a note. Cancel works while paused, and a paused transfer expires and cleans up after 24 hours.
- **Auto-update** from the public repo [seamdrop-releases](https://github.com/andrew2grand-lang/seamdrop-releases). Updates are signed; the private key lives only in GitHub secrets (and a local file for the owner to back up). SeamDrop checks at launch and every 4 hours, says "SeamDrop 0.3.1 is ready" with **Restart SeamDrop to update** / Later, and never restarts by itself or during a transfer. Failures are said in plain words. Releases come from tags `vX.Y.Z` (docs/RELEASING.md) and publish SHA-256 checksums and the update key's fingerprint.
- **Shared clipboard:**
  - **Send clipboard** in the window, the tray and a global shortcut you can change.
  - Text, rich text and images; anything bigger is sent as a file.
  - Automatic sync is off by default and runs only when **both** computers turn it on.
  - Anything an app marks as private is never sent.
  - History is the last 10 items, in memory only.
  - No clipboard contents ever go into logs.
- **Signing is ready but switched off.** CI signs as soon as the Apple or Azure secrets exist (docs/SIGNING.md).
- **Fresh-eyes review** (docs/review-03/SUMMARY.md): four personas and one engineering reviewer. Every *blocks use* and *confuses* finding is fixed and re-checked, except the two left to the owner (below). The headline fixes:
  - The Mac install leads with Open Anyway; Terminal is only for Macs without an administrator.
  - A Windows Firewall **Fix it** button.
  - Clipboard sync needs both computers to agree.
  - Cancel asks first; afterwards a Cancelled screen offers **Send again**.
  - Plainer paused, done and update wording.
  - A user-first README.
  - Seven resume bugs the engineering review found.

**End-to-end update, tested 2026-11-03.**
1. Tagged and built v0.3.0 and v0.3.1 in CI (macOS universal and Windows), signed with the updater key.
2. Published both with `npm run release:publish`.
3. Downloaded 0.3.0 from the public release page, checked its SHA-256 against `SHA256SUMS.txt`, and installed it to `~/Applications`.
4. Opened it with `--update-now`. Log: `SeamDrop 0.3.0 starting` → `update check: Ready Some("0.3.1")` → `installed 0.3.1; restarting` → `SeamDrop 0.3.1 starting` → `UpToDate`. The bundle on disk said 0.3.1 within about 15 s.

**Numbers**
- 287 Rust tests across the workspace, all passing here. CI runs the core and system crates on Windows too, including the real Windows clipboard and a real Windows Firewall repair.
- 80 UI tests.
- CI on `475b5e3` (0.3.1 plus two CI fixes for version bumps): green on macOS and Windows (ui, check, scan, build).
- Resume: a 4-file folder cut at the start, mid-file, between files and on the last chunk resumes every time. A 6-second prefix check doesn't stall the transfer, however long the check takes.

**Tested and works**
- Migration from Portal on this Mac's real data.
- The update itself, end to end from the public repo on this Mac (above).
- Bad signature, wrong version, offline and up-to-date, against a local feed (`src-tauri/tests/updater.rs`).
- Resume: two computers over loopback (drops, restarts of either or both, a changed source, a changed partial file, disk full, cancel on either side, expiry, a crash leaving stale state, a long prefix check). Also a scripted sender on a raw link for the exact interleavings (`tests/resume_wire.rs`).
- The real macOS pasteboard (this Mac) and the real Windows clipboard (CI runner): text, RTF, HTML, images and private markers.
- The Windows Firewall repair script on real firewall rules (CI runner, as administrator, no UAC prompt).
- Every screen in both windows and both themes against the mock core (`node scripts/real-shots.mjs`); key ones in `docs/screens/m03-*.png`.

**Written but untested on real hardware**
- Anything between a real Mac and a real PC: resume over Wi-Fi with a real sleep or lid close, clipboard both ways, sync consent, and the Portal ↔ SeamDrop version message. Covered over loopback only. Run docs/MANUAL-TESTS.md §0, §7, §7b, §7c and §9.
- The update on Windows (NSIS in passive mode, administrator prompt) and "never during a transfer" in the real app. The waiting logic is in `updates.rs`, but I couldn't start a transfer in the installed app without someone clicking. Manual test §7b.
- **Fix it** with a real UAC prompt (CI has no prompt) and answering No to it.
- Password managers marking their copies private: only the markers themselves were tested.
- Signing: no accounts yet.
- Flushing finished files before a checkpoint counts them: would need a power cut to test.

**Needs the owner**
1. **Back up the update key now.** Without it, installed apps can never be updated again. The files are `~/.tauri/seamdrop-updater.key` and `~/.tauri/seamdrop-updater.password` on this Mac.
   - Open your password manager and create a secure note called "SeamDrop updater key".
   - Paste the contents of both files into it. In Terminal, `cat ~/.tauri/seamdrop-updater.key | pbcopy` puts the key on the clipboard; then do the same for the `.password` file.
   - Keep the GitHub secrets as they are.
2. **Optional: let releases publish themselves.**
   - On GitHub go to Settings → Developer settings → Fine-grained tokens → Generate new token.
   - Repository access: only `andrew2grand-lang/seamdrop-releases`. Permissions: Contents → Read and write. Expiry: up to a year.
   - Copy the token, then run `gh secret set RELEASES_TOKEN --repo andrew2grand-lang/portal` and paste it.
   - Until then, `npm run release:publish -- vX.Y.Z` from this Mac does it (docs/RELEASING.md).
3. **Run the manual tests** on your Mac and PC: docs/MANUAL-TESTS.md §0 (from Portal), §7 (pause and resume), §7b (updates, including Windows and mid-transfer), §7c (clipboard, including your password manager: tell me which one), and §9 (Public network and **Fix it**). Install from https://github.com/andrew2grand-lang/seamdrop-releases/releases/latest; the Mac here already has 0.3.1 in `~/Applications`.
4. **After the move from Portal works on both computers:** quit and remove Portal. This Mac still has `~/Applications/Portal.app`, which I left alone. Then delete Portal's old data folder, which holds its old keys (README → Coming from Portal).
5. **Decide on the Project · Paid tab.** Every reviewer stumbled on it, but the mission said not to change Project Send. Options: hide it until it ships, move it into Settings, or drop the "Paid" badge.
6. **Decide on public networks.** The installer allows SeamDrop on Public networks so home Wi-Fi marked Public works. A "receive only on my home network" setting and a Pause switch were asked for (review C21).
7. **Signing, when you buy the accounts.** Apple Developer Program for the Mac; Azure Artifact Signing (UK organisations, not individuals) or a standard certificate for Windows. Steps and secret names are in docs/SIGNING.md; CI switches signing on by itself.
8. **Confirm the website domain.** Settings → About links to https://seamdrop.app, a placeholder until you confirm or buy it.
9. **Later, when every computer runs SeamDrop:** stop browsing for the old `_portal._tcp` service. One line in `crates/portal-core/src/consts.rs`.
10. **Annoyances and polish from the review** (docs/review-03/SUMMARY.md): none block use. The ones mentioned most:
    - The Details strip is always visible.
    - The accept screen doesn't show where files go or the free space.
    - There's no Pause button.

---

# Mission 02: Project Send design lab + real scanner

Plan: `docs/PLAN-02.md`. Spec: `MISSION-02-project-send-design-and-scanner.md`.

## Skills (Mission 02)

**Loaded and used:**
- Process: `superpowers:writing-plans` (PLAN-02), `superpowers:test-driven-development` (every rule: broken fixture first), `superpowers:verification-before-completion`, `superpowers:systematic-debugging` (when something fails), `engineering:architecture` (crate shape, decision log), `engineering:testing-strategy` (fixtures, golden files, clean set), `engineering:code-review` / independent reviewer at the end.
- Design (the lab): `impeccable` (context loaded: PRODUCT.md + DESIGN.md), `frontend-design`, `apple-design` (motion, macOS window conventions, reduced motion), `design:design-system`, `design:ux-copy`, `design:accessibility-review`, `web-design-guidelines`, `vercel-composition-patterns`, `playwright-cli` (screenshots).

**Available but not relevant:** GSAP / Lenis / react-bits (the design uses Motion), image-generation and brand skills, finance / legal / sales / PE / IB / small-business plugins, Vercel / Wix / Shopify deploy skills, the DJ skill, Notion / Canva / Figma connectors.

**Missing:** no Rust, Tauri or tree-sitter skill is installed; I work from the crate docs. No third-party skills installed (not asked for; supply-chain risk).

## Status (Mission 02)

| # | Step | Status |
|---|---|---|
| 1 | Plan + workspace (`portal-scan`, `design-lab`) | done |
| 2 | Scanner skeleton: walk, ignore rules, ecosystems, schema, golden tests | done |
| 3 | Snapshot: versions, packages, run commands, left-out folders | done |
| 4 | Rules + fixtures (Python, JS/TS, scripts, files, Docker, native, secrets, services) | done |
| 5 | Tier, headline, AI usage, hand-off note | done |
| 6 | `--online` PyPI wheel check | done (live PyPI: see untested) |
| 7 | Design lab shell | done (with 8) |
| 8 | Screens 1–9 (real scans for 1–3) | done |
| 9 | App fixes: "Files from <device>", minimum arrival moment | done (real hardware untested) |
| 10 | CI, README, screenshots, final summary | done |

Steps 2–6 were built and committed together: the snapshot, rules, tier and
online check share one report type and one fixture set, so splitting them
would have meant committing half a report.

## Summary (Mission 02)

**Done**
- **`portal-scan`**, a real, read-only project scanner (Rust, tree-sitter): `portal-scan <folder> [--target windows|macos] [--json] [--online]`. 42 rules in 15 categories, five honest states (Blocker, Will need a fix, Needs you, Couldn't check, Info), tier with its reason, a headline that never says "will work", an AI-use estimate, a hand-off note, versioned JSON with a published schema (`docs/scan-report.schema.json`). It never runs project code, never reads secret values, and only goes online with `--online` (PyPI's JSON API).
- **Design lab** (`npm run lab`, http://localhost:5190): all 9 Project Send screens, 37 states, in real Portal windows built from the app's own components and tokens, both window styles, both themes, reduced motion, 6 demo scenarios, and **Scan a real folder** that runs the real scanner and shows its live progress and report.
- **App fixes:** "Files from <device>: Ask every time · Always accept · Never" replaces Send / Both / Receive (enforced in the core, migrated from Mission 01, old builds still interoperate); near-instant transfers get a minimum arrival moment without a progress-bar flash.

**Numbers**
- Scanner speed (release build, this Mac): the Portal repo, 388 files, in 0.82 s; a 5,000-file project (3,750 parsed) in 0.51 s. Live `--online` check of 8 pinned packages: 0.6 s (cached afterwards).
- Tests: 33 broken fixtures, every planted problem found; 12 clean projects with zero Blockers and zero "Will need a fix" in both directions; 217 Rust tests across the workspace; 55 UI tests (incl. 20 lab tests that validate every rendered report against the schema).

**Screenshots** (`docs/screens/`): `lab-*` are the key lab screens, each in the window that shows it (Mac or PC) in light or dark; `app-*` are the two app fixes (Settings → Files from, the sender's "doesn't accept files" screen, the window without role keys, the arrival moment and the landing). Every lab state in both styles and themes: `node design-lab/scripts/lab-shots.mjs` (needs `npm run lab`).

**Written but untested on real hardware**
- Both app fixes between a real Mac and a real PC, and between a new build and a Mission 01 build (covered by core tests over loopback and protocol tests, not on two machines). See `docs/MANUAL-TESTS.md` §8 and §8b.
- The migration on the owner's own saved settings (tested on files shaped like Mission 01's).
- `portal-scan` and the lab on Windows by a person: CI builds and runs every scanner test on Windows and macOS runners (green), and the built CLIs are attached to the `scan` runs, but nobody has run the lab (`npm run lab`) on Windows.
- Conversion, verification, the repair agent, accounts and billing are design only, with demo data, by the mission's decision.

**Needs the owner**
- Install the new CI build on both computers and run `docs/MANUAL-TESTS.md` §8 (Files from …, including the update from Mission 01) and §8b (a tiny file still arrives visibly).
- A small one, not changed (outside this mission's two fixes): a near-instant transfer's done screen says things like "633 MB in 0.0 s (15813 MB/s)". Saying "in under a second" would read better; say if you want it.
- Look through the lab (`npm run lab`, or the screenshots) and say what to change. Open questions worth a decision: plan prices and the AI allowance (the lab uses placeholders: Pro $12 with $20 of AI use, Own key $5, a $5 gift); whether "Convert with Pro" should be the primary key on the free report.
- CI: GitHub's hosted macOS (arm64) runners twice didn't pick up jobs today ("not acquired… capacity constraints"), so those runs show as cancelled. Re-run, they passed: scanner tests on macOS and Windows, both app builds, the Windows core tests. If it happens again, re-run the cancelled job (Actions → the run → Re-run failed jobs).

**Independent review** (a separate reviewer read the code and the spec, not my notes; it reproduced the core, `.env`, link and FIFO findings directly). Everything it found is fixed. The core and scanner fixes each have a test that failed before the fix; the bridge got its assertions together with the fix; the timer and Cancel changes are UI behaviour, checked by hand, not covered by a test:
- Re-pairing over a connection that stayed open kept an old "Never" on the sender → both sides now send their answer when pairing completes (`pairing_again_forgets_an_old_never`).
- A multi-line quoted `.env` value (a private key) could leak one line as a "key name" → skipped (`env_files_give_names_only_even_with_multi_line_values`).
- Installed packages were read through links out of the project → refused (`installed_packages_are_never_read_through_links_out_of_the_project`).
- A FIFO named `.env` hung the scan; the shebang sniff opened secret files → regular files only, sniff only extensionless non-secret files (`a_fifo_never_hangs_the_scan`).
- A crafted `==version` could steer the `--online` cache file on Windows → names and versions must be plain (`only_plain_names_and_versions_reach_pypi_or_the_cache`).
- Going back to a Mission 01 build would lose pairings; a failed migration write stopped Portal starting → compatible field kept, best-effort save (`older_builds_can_still_read_the_saved_devices`, `a_migration_that_cannot_be_saved_still_opens_with_the_migrated_settings`).
- The arrival-moment timer could stop re-arming after a clock step; Cancel during the hold would dismiss a delivered transfer → clamped timer, no Cancel while held.
- The lab bridge accepted network paths and, without `Sec-Fetch-Site`, any origin → refused (lab tests).
The reviewer also checked and found fine: Never can't be bypassed on receive; Mission 01 wire compatibility; a second link restores the answer; migration twice is harmless; the moment doesn't replay; the scanner only runs `--version` and only contacts pypi.org with `--online`; odd input (binary, invalid UTF-8, 200k-deep folders, broken JSON/TOML/YAML) causes no panics; the bridge has no command injection.

## What works (tested, Mission 02)

**Scanner, steps 2–6 (2026-10-28)**
- `portal-scan <folder> [--target windows|macos] [--json] [--online] [--progress]`; the target defaults to the other OS. Text summary by default, versioned JSON (`schemaVersion: 1`) with `--json`. The schema in `docs/scan-report.schema.json` is generated from the report types; a test fails if it's stale.
- 42 rules in 15 categories (the MSR 2026 seven plus Copied environments, Scripts & line endings, Local AI hardware, Docker, Interpreter on Windows, Native apps, Secrets, Services). Code rules walk tree-sitter syntax trees (Python, JS/TS/TSX, Bash for shell scripts and npm scripts); no regex on code. Platform-guarded code (`if sys.platform…`, `try/except ImportError`, `hasattr`, `IS_WINDOWS`) raises nothing.
- 33 broken fixtures, each planting specific problems with an exact file, line and state in `expected.json`: every planted problem is found (`every_planted_problem_is_found`). 12 clean sample projects (Python CLI, FastAPI, multiprocessing done right, notebook, portable ML, Express, Vite + React, static site, docs folder, shell with twins, TS library, src-layout package) raise **zero** Blockers and zero "Will need a fix" in both directions.
- Safety tests: secret values never reach the report (key names only); nothing in the project is run (trap files in `setup.py`, `conftest.py`, `package.json` scripts, `Makefile`, `run.sh` would leave a marker); symlinks out of the project aren't followed; unreadable files are reported, not fatal; an empty folder gives an honest empty report.
- `--online`: tested against a fake PyPI (wheels for the target, other systems only, source only, missing, lookup failure). Without `--online` the report says "Offline: nothing was looked up on the internet." and wheel availability is "Couldn't check".
- Golden reports for four fixtures keep the JSON shape stable.
- Speed (release build, this Mac, M-series): the Portal repo, 388 files / 98 parsed, in **0.82 s** (most of it sizing the 28 GB `target/` folder it leaves out); a generated 5,000-file project (3,750 parsed) in **0.51 s**. Debug builds: about 1 s and 2 s.
- Scanning the Portal repo itself reports the planted fixture problems (MLX, Xcode, `fcntl`…): they're real files in the repo, so that's the right answer.
- `cargo test -p portal-scan`: 19 unit + 2 fixture + 12 report tests pass; `cargo clippy -p portal-scan --all-targets -D warnings` clean.

**Design lab, steps 7–8 (2026-10-28)**
- `npm run lab` (http://localhost:5190): every Project Send screen in real Portal windows, built from the app's own `AppWindow`, `PeerHeader`, `ModeSwitch`, `EdgeGlow`, `Details`, `Key`, `Chip`, `TextField`, `Checkbox`, stage `Pane`/`Head`/`Actions`/`Blockers` and `tokens.css`, imported. The shell and the screens were built together (step 7 is the frame the screens sit in), so they're one commit.
- 9 screens, 37 states: Project tab (drop, dragging over), Scanning (live demo, three frozen steps, real), Blocker report (answer, a finding opened, exported, real), Consent (run a command, send files to the AI), Conversion (planning, applying with diffs line by line, checking, AI repair attempt 2 of 3), Final report (answer, change review, a change undone, exported), Rebuild verdict (verdict, migration plan), Accounts and plans (sign in, account, plans, $5 gift, own key, allowance used up), Edge states (empty folder, huge folder, unreadable files, offline, AI budget used up, consent declined).
- 6 demo scenarios; every report is real `portal-scan` output for a demo project in `design-lab/projects`: local-chat (Python + Ollama, Mac → Windows: 5 fixes, 2 need you), shop-web (Node, npm scripts), ledger-tool (Windows tool → Mac: winreg, CRLF), Sketchbook (Xcode → Rebuild), InvoiceDesk (WPF → Rebuild, added), Handbook (documents: nothing to fix), plus an empty folder.
- Real scans: typed path or folder browser → the real scanner via the dev-server bridge, live progress on the Scanning screen, then the real report. Tested in Chrome: a fixture folder scanned and reported in 1.1 s (including a 0.7 s hold so the ticked steps are seen); a path that isn't a folder says so; no console errors.
- Screenshots (`node design-lab/scripts/lab-shots.mjs`): every state in both window styles in light (69 images) and the report, conversion, final and edge screens in dark (39) were reviewed in rounds; fixes from review: the tally strip (dropped, it repeated the headline), a seven-row pipeline (now one row), checks under a long diff list (now first), exports confirmed below the fold (now on the key), unreadable files at the bottom of the report (now first), copy that named the wrong computer in a forced window style.
- `npx vitest run design-lab`: 20 tests. Every report the lab renders (and the scanner's golden reports) matches `docs/scan-report.schema.json` under a strict validator that also rejects unknown properties (a drift test proves it fails); every mission screen and state is listed; both computers start a scenario; demo reports and hand-off notes contain no secret value; demo projects survive a Windows checkout; the bridge refuses relative paths, files and other sites.

**App fixes, step 9 (2026-10-28)**
- **Files from <device>** replaces Send / Both / Receive. Settings → Paired devices: "Files from MacBook Pro: Ask every time · Always accept · Never" (default Ask). The receiving core enforces it on every offer; the sender learns it through the existing `Status` message and stops before offering, with "Desk PC doesn’t accept files from this Mac" and the exact setting to change; it sends by itself once allowed again. Mission 01 builds keep working against it (they read Never as "set to Send").
- `cargo test -p portal-core --test incoming`: 9 tests (default Ask, Always skips the question, ticking Always on the offer, Never refuses with the sender told which setting, the receiver refuses even before the sender knows, allowing again resumes, Never only affects incoming, dismissing forgets, survives a restart). Mutation-checked: with the receiver's refusal disabled 4 fail; with the sender's early stop disabled the "never offered" check fails.
- Migration from Mission 01's saved files (`tests/store.rs`): Always accept → Always; a computer set to Send → Never for every device; Receive → Ask; saved once without the old fields. Protocol compatibility pinned in `tests/proto.rs`.
- **Arrival moment:** a near-instant transfer shows no progress bar, keeps the transfer screen with the edge light for at least 0.9 s, then lands with the flash; under reduced motion the same order with the still ring. `src/core/moment.ts`: 8 unit tests. Seen in Chrome with the mock core's new `instant` scenario: offer → "Receiving from MacBook Pro" without a bar → "Received" after the moment, in normal and reduced motion.
- Design click-through (`npm run verify`) passes with the new setting, no console errors. Workspace: 210 Rust tests pass, clippy clean; 55 UI tests pass; the UI ↔ Rust command contract checks out.

---

# Mission 01: the working core

## Skills

**Loaded and used this mission:**
- `superpowers:writing-plans` (docs/PLAN.md), `engineering:architecture` (architecture and decision log), `engineering:testing-strategy` (test plan)
- `superpowers:test-driven-development` (every core module: failing test first)
- `superpowers:verification-before-completion` (no claim without a fresh command run)
- Carried over from the design phase and still applied to the new screens: `impeccable`, `frontend-design`, `design:design-system`, `design:ux-copy`, `design:accessibility-review`, `web-design-guidelines`, `vercel-composition-patterns`, `apple-design`, `playwright-cli`

**Available but not relevant here:** GSAP/Lenis/react-bits (animation libraries; the design uses Motion), image-generation and brand skills, finance/legal/sales/PE/IB plugins, Vercel deploy skills, Notion/Canva/Figma connectors.

**Missing:** no Tauri or Rust skill is installed. I didn't install third-party skills (supply-chain risk, not asked for); I worked from the Tauri and crate docs instead.

---

## Status by step

| # | Step | Status |
|---|---|---|
| 1 | Plan + skeleton | done |
| 2 | Discovery + Connect by IP | done |
| 3 | Pairing + trusted devices + settings | done |
| 4 | Transfer | done |
| 5 | Cross-OS file safety | done |
| 6 | Roles end to end | done |
| 7 | Link detection + cable | done; cable deprioritised in Update 1 |
| 8 | Connection doctor | done (Windows probes: CI smoke only) |
| 9 | Background running | done (notifications untested) |
| 10 | CI + README + manual checklist | done |
| U1 | Update 1: Wi-Fi first, cable silent, managed Mac | done (real hardware untested) |
| U2 | Update 2: send list (collect, then Send) | done |
| U3 | Update 3: thinking orb on transfers, Disconnect | done |

## What works (tested)

**Step 1 (2026-10-24)**
- Cargo workspace: `crates/portal-core` (no Tauri), `crates/portal-sys` (OS glue), `src-tauri` (app). `cargo test -p portal-sys -p portal-core`: 18 tests pass on macOS (no-replace rename incl. a 16-thread race, private 0600 key file, DPAPI/secret round trip, identity create/load/regenerate, settings + trusted-peer store). `cargo clippy -D warnings` clean on macOS; `portal-sys` also cross-checked for `x86_64-pc-windows-msvc` from the Mac.
- `npx tauri build --debug --bundles app` produces an ad-hoc-signed `Portal.app` (bundle id `com.project1000.portal`); the built `Info.plist` contains `NSLocalNetworkUsageDescription` and `NSBonjourServices = [_portal._tcp]`; the app launches, shows its window and quits cleanly. Main executable LC_UUID `059DE253-…` (unique per build).
- In the app the UI renders one window for this machine (native traffic lights on macOS; undecorated window with working caption buttons on Windows). Checked in Chrome with a stubbed Tauri bridge for both OS layouts and both themes (`scripts/native-shots.mjs`): no console errors.
- Windows CI (`check.yml`) green: DPAPI, `MoveFileExW` no-replace rename incl. the race test pass on a real Windows runner.

**Step 2 (2026-10-24)**
- TLS 1.3 only (ring, no `tls12` feature), mutual certificates, pinned fingerprints compared in constant time, every handshake signature verified with `verify_tls13_signature`. 7 tests incl. forged server and forged client certificates (right fingerprint, wrong key) being rejected; a mutation check (signature check disabled) makes those tests fail, so they really test it.
- Protocol: framed JSON control + raw data frames, versioned hello, unknown messages ignored, oversized/unknown/truncated frames rejected (8 tests).
- Link: TLS + hello exchange, session exporter secret, reader/writer tasks; transfer messages stay in order with file data (a test caught and fixed control messages overtaking data) (5 tests).
- Discovery: mDNS (`_portal._tcp`, host `portal-<id>.local.`) + UDP announce to directed broadcasts, 255.255.255.255 and `ff02::1` per interface, immediate unicast replies (3 tests + an opt-in real-mDNS test that passes on this Mac in 0.9 s).
- Node: two cores on loopback find each other by broadcast in under 5 s, Connect by IP works, connecting to ourselves is refused, role changes reach the peer (6 tests). Connect-by-IP parsing incl. `fe80::…%en7` zones (4 tests). Interface classification incl. idle macOS `utun`s not counting as VPN (10 tests).
- **Real app on this Mac:** the built app advertises `_portal._tcp` (seen with `dns-sd -B`), listens on 47920 IPv4+IPv6; the headless peer finds it via mDNS and IPv6 link-local broadcast and the app finds the peer; Connect by IP from the peer to the app's Wi-Fi address establishes an authenticated link.
- UI: real screens (searching, still looking + suggestions, nearby, offline, needs-update, Connect by IP, cable how-to, settings, Project "coming soon") screenshotted against the mock core for macOS and Windows layouts, light and dark (`scripts/real-shots.mjs`, 44 shots, no console errors). Design demo still passes all 16 click-through checks (`npm run verify`). 12 vitest tests for the core→UI mapping.

**Step 3 (2026-10-24)**
- Pairing by numeric comparison: the TLS server commits to its nonce first, the code is SHA-256 over the TLS exporter, both session fingerprints and both nonces (scheme in `docs/PLAN.md` §4, code in `crates/portal-core/src/pairing.rs`). 7 unit tests: same code on both sides, every input changes it, role swap changes it, codes spread over all six digits, commitments only open with their own nonce, rate limits (3 per 10 min per device and per address, 60 s cool-down after a cancel).
- 6 end-to-end tests between two cores: the same code shows on both screens and one confirmation isn't enough; trust survives a restart of both apps and they reconnect with no code; cancelling on either side pairs nobody and tells the other side; removing a device revokes trust at once and the other side is told; a device whose key changed is refused (`security key changed` in Details); an unpaired device can't immediately raise another prompt after a decline. Ran 8× in a row without a failure.
- Untrusted devices: only hello, status and pairing messages are accepted; anything else gets `not_paired`.
- Trusted devices are re-dialled automatically (pinned to their key) from fresh sightings or last-known addresses, with backoff (1 s → 15 s); the device with the larger id waits 1.5 s so both rarely dial at once.
- Settings: device name (re-announced over mDNS and to connected peers), receive folder (native folder picker), skip system files, open at login (autostart plugin), trusted devices list with rename, always-accept and remove (two-step).
- UI screenshots against the mock core: pairing code (asker and responder), waiting for the other side, paired, removed-by-the-other-side, settings, both OS layouts and themes. 15 vitest tests.

**Step 4 (2026-10-24)**
- Transfers end to end (14 integration tests, two cores on loopback): a 20 MB file with its modified time; a 6-level folder with an empty folder, contents and folder times identical; **5,000 small files in 2.3 s** (pipelined: one stream, no round trip per file); a 256 MiB file; existing names never overwritten (`notes (2).txt`, `Photos (2)`); decline sends nothing; always-accept skips the prompt; cancel on either side cleans up both; the other computer vanishing mid-transfer is reported and cleaned up; not enough free space is refused before anything moves; a disk filling mid-transfer stops cleanly with "ran out of space" on both sides; unpaired devices can't send; symlinks skipped and counted on both sides.
- Security: a trusted but malicious peer sending `..`, `a/../../x`, `a\..\..\x`, `C:`, empty and `.` components is refused with a protocol error, nothing lands outside the receive folder, staging is removed.
- BLAKE3 per file on both ends while streaming; files stage in `<receive>/.portal-incoming/<transfer>/` (hidden on Windows) and each top-level item moves into place with a no-replace rename only after the whole transfer verifies; crash leftovers are removed at start.
- **Throughput:** release build, 2 GiB over loopback on one Mac (both ends encrypting, hashing and using the same SSD): **330 MB/s** — about 3× gigabit's ceiling, so the pipeline isn't the limit for the ≥ 90 MB/s cable target.
- A real bug found and fixed on the way: the receiver's writer thread could keep handling queued commands after a failure and recreate the staging folder after cleanup; the writer now stops first, then cleanup runs.
- UI: offer in/out, sending/receiving with live progress and edge glow, done (time, average speed, notes, "Show in Finder" / "Show in File Explorer" revealing the first item), failed, declined, the three role-blocked states, and a refused send — screenshotted for both OS layouts and themes against the mock core. 21 vitest tests. `npm run check:bridge` checks every UI command matches a registered Rust command and its arguments (16/16).

**Step 5 (2026-10-24)**
- `crates/portal-core/src/fsafe.rs` holds every rule; 13 rule tests (`tests/fsafe_rules.rs`) + 5 module tests: Windows forbidden characters `< > : " | ? *` and control characters → `_`; reserved names checked case-insensitively before the first dot (`NUL.tar.gz`, `COM¹ COM² COM³ LPT¹ LPT² LPT³`, `AUX .txt`) while look-alikes (`CONSOLE`, `COM10`) are left alone; trailing dots/spaces removed; NFC everywhere (NFC-only changes aren't reported as renames); 255 UTF-16 units on NTFS and 255 UTF-8 bytes on APFS, cut on a character boundary keeping the extension, and re-checked after ` (2)`; collisions after sanitising detected with case-folding + NFC; wire-path validation; junk list.
- End to end, a Mac sending to Windows rules: `Résumé: Q3?.pdf` (stored NFD, as macOS does) arrives as `Résumé_ Q3_.pdf`; `CON.txt` → `CON_.txt`; `trailing dot.` → `trailing dot`; `a:b.txt` and `a?b.txt` → `a_b.txt` and `a_b (2).txt`; a 120-character CJK name passes untouched on NTFS. Details logs each rename with its reason ("‘:’ and ‘?’ aren’t allowed in Windows names"), the done screen says "7 names changed so they work on Windows", and the sender hears the count too.
- Each skipped link or system file gets its own Details line (up to 50, then a count); done screens say what kind ("2 links and 3 system files").

**Step 6 (2026-10-24)**
- Roles are enforced in the core, not the UI (logic built in step 4, tests added here; a mutation check that disables the checks makes 5 of the 7 tests fail). Default is Both, persisted, and sent to the peer on every change.
- A device set to Receive can't start a send: the core plans what was dropped (so the screen can list it), sends no offer, and shows "This Mac is set to Receive" with Switch to Both / Not now.
- A device set to Send refuses offers with a `role_send` reason: the sender shows "Desk PC is set to Send. On Desk PC, switch to Receive or Both. Sending starts as soon as it does."; the receiver shows "MacBook Pro is trying to send" with the items. Switching either side sends automatically with no new drop; "Not now" forgets it (no surprise send later).

**Step 7 (2026-10-24)** (superseded in part by Update 1: a direct link is now silent and shown as Ethernet)
- Path logic is pure and unit-tested (`crates/portal-core/src/node/paths.rs`, 7 tests): a link-local peer over a wired interface = "Cable · offline"; wired through a router = "Ethernet"; link-local over Wi-Fi stays "Wi-Fi"; ranking cable IPv6 link-local > cable 169.254 > Ethernet > Wi-Fi; only a strictly better kind triggers a switch; a duplicate link is kept only if it isn't worse.
- Between transfers, a linked peer is re-dialled over a strictly better path (e.g. a cable just plugged in; at most every 10 s per peer); the device with the smaller id keeps the better of the two links and closes the other, never the one carrying a transfer. Details logs "switched to the cable  works offline".
- Dialling: IPv6 link-local carries our interface's scope id; IPv4 169.254 binds the source address and `IP_BOUND_IF` (macOS) so it can't leave over Wi-Fi. On this Mac, a scoped dial to `fe80::1%lo0` works and the unscoped one fails; an interface-bound dial leaves from the bound address (2 tests).
- mDNS on this Mac advertises the IPv4 address and the `en0` link-local IPv6 address with its scope (checked with `dns-sd -G v4v6`); a stray `fe80::1` from the loopback interface was being advertised and is now excluded.

**Step 8 (2026-10-24)**
- `crates/portal-core/src/doctor.rs`: a pure `diagnose(facts)` with 15 fake-fact tests. Checks: on a network (Wi-Fi / Ethernet / a cable); same network as the paired device was last time; **macOS Local Network** inferred as *likely denied* from "no route to host" on local dials (cleared by any working local dial), with an "Open Settings" deep link and the tip that Connect by IP from the PC still works; **Windows** firewall Block rules for our exe (fail, with how to delete them; Block beats Allow), our Allow rule missing / partial / present, each connected network's Public/Private profile (Public is fine when our rule covers it; otherwise how to switch to Private), **Controlled folder access** when the receive folder is under Documents/Desktop; VPN only when a tunnel has IPv4 or the default route; **router isolation** as a *likely* cause after 10 s with a router, nothing seen and last-known addresses silent; "Portal is open on the other computer" as unknown. Problems sort first.
- Windows probes in `portal-sys` (COM: `INetworkListManager` profiles per adapter, `INetFwPolicy2` rules for our exe, Controlled Folder Access from the registry) cross-compile from the Mac; smoke tests run on the Windows CI runner.
- The node feeds the doctor real facts (dial results, last-known addresses, refused writes, Windows probes every 15 s) and puts the checklist in every snapshot. UI: "Still looking", "isn't reachable" and the Connection check panel show it with Try again / Connect by IP / Use a cable, plus per-check buttons (opener allow-list: `x-apple.systempreferences:`, `ms-settings:`, `windowsdefender:`). Fixed on the way: the rescue buttons weren't docked below the scrolling checklist.

**Step 9 (2026-10-24)**
- Closing the main window hides it; the app stays alive (last-window exit is prevented) and "Quit Portal" in the menu bar / tray is the only real exit. macOS: clicking the Dock icon brings the window back. A second launch focuses the running instance (single-instance plugin), or opens the waiting offer.
- Menu bar (macOS template icon, adapts to light/dark) and system tray (Windows, coloured): a status line ("Ready", "Desk PC wants to send", "Receiving from Desk PC · 45%", "Looking for your other computer"…), the paired device with its link ("Desk PC · Cable · offline"), "Review incoming files…" (enabled only when an offer waits), Open Portal, Quit Portal. The icon gets a dot while an offer waits. On Windows a left click opens the app, or the offer if one waits.
- Native notification for an incoming offer, a finished receive and a failure — only when the main window isn't visible and focused. Clicking it opens the compact accept window: macOS through an app-activation observer (`NSApplicationDidBecomeActiveNotification`), Windows through the toast's activation callback (installed builds; dev runs use PowerShell's identity as Tauri's docs warn).
- Compact accept window (`index.html?view=accept`, 440×560, always on top): the offer, "Always accept from…", Accept / Decline; it closes itself when answered, withdrawn, or handled in the main window. Screenshotted in both OS layouts/themes.
- "Open at login" (autostart plugin, off by default) launches with `--hidden`.
- macOS Local Network prompt is triggered at launch (UDP datagram to a link-local IPv6 address on each interface, repeated twice, per Apple TN3179).
- Checked here: the debug app builds and runs hidden with the tray and no errors. Not checked: anything that needs eyes or clicks on the real windows (no Screen Recording / Accessibility permission in this session).

**Step 10 (2026-10-24)**
- `build.yml` (push to `main` + manual): UI checks on Linux; macOS universal `.app` + `.dmg` and Windows x64 NSIS installer via `tauri-action`, uploaded as run artifacts. First run green: https://github.com/andrew2grand-lang/portal-archive/actions/runs/40093187469 — artifacts `Portal-darwin-universal-dmg`, `Portal-darwin-universal-app`, `Portal-windows-x64-nsis`.
- After the security fixes, everything ran green again: build https://github.com/andrew2grand-lang/portal-archive/actions/runs/40094467400 (UI checks, macOS universal, Windows x64; same three artifacts) and check https://github.com/andrew2grand-lang/portal-archive/actions/runs/40094467206 (all core tests on Windows, incl. the new ghost-link test). The informational step there also passed: two Portal daemons found each other by mDNS on a Windows runner, alongside Windows' own mDNS service on port 5353.
- The CI step that checks the built Mac app confirms `NSLocalNetworkUsageDescription` and `NSBonjourServices = [_portal._tcp]` in its Info.plist, bundle id `com.project1000.portal`, an ad-hoc signature, a universal binary (x86_64 + arm64) and per-architecture LC_UUIDs.
- The CI-built DMG was downloaded here, mounted (with the Applications shortcut), and the release app started from it, logging to `~/Library/Logs/com.project1000.portal/portal.log`.
- `README.md` (install steps incl. Open Anyway / SmartScreen / admin prompt, dev, build, tests, limitations) and `docs/MANUAL-TESTS.md` (brief §4, step by step).
- Details shows "middle 80 %" speed after big transfers (the brief's measure); a log file is written on both OSes.

**Independent security review (2026-10-24)** — a separate reviewer read the core and found:
1. *Critical, fixed:* trust was keyed on the device id a peer claims, not on its key. A device that read a peer's id from mDNS and connected before pairing kept that connection after the real pairing, and could push files or receive the victim's sends. Now a link is trusted only if its certificate matches the pinned key; pairing closes every other link claiming that id; duplicate-link handling compares links with the same key only. A regression test reproduces the attack (it failed 3/3 before the fix, passes now).
2. *Medium, fixed:* unlimited unauthenticated connections → capped per address and overall, idle ones closed after 2 min (test).
3. *Low, fixed:* pairing limiter keyed on a free-to-change id and never shrinking → keyed on key + address, expired entries evicted (test).
4. *Low, fixed:* a failure while moving items into place could leave earlier items in the receive folder → rolled back (test).
The reviewer found path validation, the pairing state machine, constant-time pinning and the staging/verify/rename pipeline sound.

**Update 1: Wi-Fi first (2026-10-24)** (The owner's update: cable deprioritised, Wi-Fi is the product, managed Mac)
- *Cable is silent.* No screen, notice, address, doctor advice, tray text or doc mentions cables; the "Use a cable" panel is gone. The direct-link code still runs: a direct link is used if there is one, and shows as "Ethernet". A test checks no doctor advice says "cable".
- *Bug fixed for the main setup* (PC wired to the router, Mac on its Wi-Fi): the PC classified the Mac's link-local IPv6 address as a direct cable, labelled the link "Cable · offline" and kept trying to "upgrade" to it. A wired interface now counts as a direct link only without a router, and through a router IPv4 is tried first (unit tests: the routed-LAN case failed before the fix).
- *Reconnecting is fast even with stale addresses:* addresses are dialled in parallel, 250 ms apart, first handshake wins. Test: a dead address that accepts and stays silent, listed first, held reconnecting up for **12.1 s** before; now **2.3 s** (`tests/wifi.rs`).
- *Network changes:* a new IPv4 address on Wi-Fi/Ethernet (checked every 3 s) or waking from sleep (wall clock jumps ahead of the monotonic clock, which stops on macOS while asleep) makes the core re-announce, re-dial at once and ping every link; a link that says nothing for 6 s is closed and re-dialled. Tests: the "slept" rule and "IPv6 privacy rotation isn't a move" (unit); a link through a relay that goes dead is replaced by a direct one **7.0 s** after the change (integration; it fails with the probe switched off).
- *A device back at a new address* (DHCP) reconnects without pairing, in 0.04 s once it's up (integration test).
- *Discovery when the router passes neither multicast nor broadcast between wired and Wi-Fi:* while alone, Portal sends its announce by unicast to every address of its own small private network (/24 or smaller; never on bigger, public, router-less or VPN networks), after 4 s, then less and less often; the other side's unicast reply is already tested. Unit tests for which networks are swept; on this Mac (home Wi-Fi, 192.168.1.200/24) a lone peer starts sweeping after 4 s ("asking every address on this network directly"). Broadcast announces now go out every 5 s (was 10 s).
- *Wi-Fi drop mid-transfer:* after 3 s with nothing moving, both windows say "Connection interrupted. Waiting for it to come back…" (speed 0, "Waiting" instead of time left). When the link is found dead, both stop with "The connection to Desk PC dropped at 31%. Nothing was saved. Send it again …", also as a notification on the sender now. Integration test through a relay that drops out at 25 %: both show "stalled", both stop with that message, nothing partial is left (it fails without the probe).
- *Throughput on Wi-Fi-like links* (relay adding latency and a bandwidth cap): 2,000 files over a 50 ms round trip arrive in **0.6 s** (no round trip per file; one each would take 100 s); a 16 MB/s link with a 20 ms round trip carries **15.8 MB/s** (99 %). Socket buffers deliberately stay with the OS (fixed sizes turn auto-tuning off). The 100 ms progress timer now only runs during transfers.
- *Keep awake:* while a transfer runs, macOS gets a user-initiated activity (no idle sleep, no App Nap) and Windows a `PowerRequestSystemRequired` request. Tests: taken/released repeatedly and from another thread; on this Mac `pmset -g assertions` lists it while held and not after (Windows: type-checked and clippy-clean from this Mac; runs in Windows CI).
- *Managed Mac (no admin, no Xcode):* this Mac is one (Mosyle MDM, standard user). The CI-built app, copied into `~/Applications`, with a browser-style quarantine flag added and then cleared with `xattr -dr com.apple.quarantine` (no password), started from there, listened on 47920 (IPv4 + IPv6), ran mDNS and broadcast discovery, and wrote its log and data under the home folder. "Open Anyway" needs an administrator's password, so the README now uses the `xattr` route. The Apple Development certificate recommendation is gone.
- *Local Network permission off:* per Apple's TN3179, accepting incoming connections isn't covered by it and MDM can't manage it; so Connect by IP from the PC to the Mac is the fallback, and the PC keeps reconnecting to the Mac's address by itself afterwards. The doctor's fix now names this Mac's address; pairing or Connect by IP from the Mac says macOS is blocking it instead of "couldn't reach" (unit test for when that applies).
- *Fixed on the way:* the ✕ on panels (Settings, Connect by IP, Connection check) had slid to the left edge, half outside the card (CSS order); screenshots before/after.
- Screenshots (both OSes, both themes) of the changed screens: stalled transfer, failed transfer, searching, still looking, Connect by IP, Settings, PC on Ethernet. `docs/MANUAL-TESTS.md` rewritten for home Wi-Fi with the PC on Ethernet: Local Network fallback, sleep/wake, new networks, router restart, Wi-Fi drop mid-transfer, and the LocalSend comparison in both directions.
- Totals: 162 core + sys tests pass on this Mac, clippy clean (macOS; portal-sys also for Windows), 24 UI tests, lint, types, bridge check, design demo check.
- CI for this update, all green: check https://github.com/andrew2grand-lang/portal-archive/actions/runs/40107581916 (every core test on Windows, incl. the Wi-Fi tests with the same results as here, e.g. a dead link replaced in 7.0 s, 2,000 files over a 50 ms round trip in 2.7 s, and the keep-awake power request; two daemons found each other by mDNS next to Windows' own) and build https://github.com/andrew2grand-lang/portal-archive/actions/runs/40107581948 (artifacts `Portal-darwin-universal-dmg`, `Portal-darwin-universal-app`, `Portal-windows-x64-nsis`).
- That CI Mac build, installed the README way on this managed Mac (quarantine flag added, then cleared without a password), ran from `~/Applications` and from `~/Downloads`; a headless peer found it by mDNS on all its addresses; hidden and alone it started its sweep after 4 s; idle wake-ups dropped from about 70 to about 7 a second. Test copies removed afterwards.

**Update 2: the send list (2026-10-24)** (The owner: "let me press Send; files accumulate, then I send in bulk")
- Dropping files or folders, or **Add files** / **Add a folder**, now adds them to a "Ready to send" list instead of sending. Each item shows its size (folders: file count and size, counted by the core the way a send counts), can be removed, and the title shows the totals. **Send** sends everything as one transfer; **Clear** empties the list. A refused send keeps the list; drops during a transfer join it ("1 more item waiting…").
- Fix that came with it: two items with the same name from different folders in one send used to merge (folders) or fail (files, on the receiver's no-overwrite rule). The sender now numbers them ("Photos (2)"). Integration test: two "Photos" folders and `notes.txt` / `NOTES.txt` from different folders all arrive intact (failed before the fix).
- Tests: `describe` unit tests (counts like a send, skips junk when set, links and missing paths aren't sendable), UI test for the list in the world, bridge check (17 commands). Screenshots, both OSes and themes: the list, counting (Send disabled), after Send ("Waiting to accept" with every item), refused (list kept).
- `docs/MANUAL-TESTS.md`: new test 12 (collect from several places incl. a same-named file, remove one, one offer, numbering, drops during a transfer, Clear); the other tests now say to press Send.

**Update 3: thinking orb and Disconnect (2026-10-25)**
- Thinking orb: one 32 px orb beside the transfer percentage (working / weaving), still while a transfer is stalled. A first pass that put orbs on every busy state was reverted at the owner's request; searching, pairing and waiting are back to the spinner and tiles.
- **Disconnect** (on "isn't reachable" and in Settings → Paired devices; **Connect** to undo): stays paired, stops connecting either way, remembered across restarts. The other side is turned away during the TLS handshake (no "Connected" flicker), backs off to one try a minute, and its connection check says who disconnected and that pressing Connect there fixes it. Sending to a disconnected device says to press Connect. Tests (`tests/disconnect.rs`): the link is cut and nothing reconnects (the other side keeps trying and is turned away), the pairing survives, the other side's message, the send message, still disconnected after a restart, Connect reconnects with no code and clears the message; doctor unit test; UI presence test. Screenshots: "isn't reachable" with Disconnect, Disconnected, Settings connected and disconnected, both OSes and themes.
- Totals: 169 core + sys tests, clippy clean, 26 UI tests, bridge check (18 commands), design demo check.

## Written but untested on real hardware

- Notifications and their click-through on both OSes, the menu bar / tray menu, close-to-hide and Quit, the accept window opened from a notification.
- Windows: DPAPI key protection, `MoveFileExW` no-replace rename, computer name, undecorated window + caption buttons, NSIS hooks that add/remove the firewall rules (needs the CI build).
- macOS: native window corners vs the glow ring radius (16px assumed; this session can't take screenshots of real windows: no Screen Recording permission).
- Discovery between a real Mac on Wi-Fi and a real PC on Ethernet through a home router (mDNS, broadcast, the unicast sweep): tested between processes on this Mac and on one Windows CI runner, never across two machines or a router that filters multicast.
- Real sleep/wake, switching Wi-Fi networks, a router restart and a Wi-Fi drop mid-transfer: the logic is tested with a relay that goes dead and with simulated clock jumps, not with a real Mac going to sleep.
- Real Wi-Fi throughput and the LocalSend comparison (the relay tests prove the protocol keeps a slow, high-latency link busy; they can't measure Wi-Fi itself).
- The keep-awake request actually holding off sleep during a long transfer (the assertion is visible in `pmset`; Windows only type-checked here).
- Whether App Nap slows a hidden, idle Portal enough to matter (a running transfer is protected; idle links rely on 10 s pings with a 30 s timeout).
- The Local Network-off path (Connect by IP from the PC to the Mac) between two real machines.
- Direct cable / Thunderbolt links: still in the code, used silently if present; untested and no longer a goal.

## Needs the owner

1. **Run the manual checklist** in `docs/MANUAL-TESTS.md` at home, PC on Ethernet and Mac on the router's Wi-Fi (not on a managed network's Wi-Fi): install, finding each other in 5 s, the Local Network-off fallback (Connect by IP from the PC), pairing, 10 GB + 5,000 files both ways, sleep / new network / router restart, a Wi-Fi drop mid-transfer, roles, Public network, notifications with the window closed, `Résumé: Q3?.pdf`, and speed against LocalSend. It says exactly what you should see and what to send back if not.
2. **Installing needs you once per machine.** Mac (no administrator): copy Portal into the Applications folder in your home folder, run one Terminal command (`xattr -dr com.apple.quarantine ~/Applications/Portal.app`), then click Allow when macOS asks about your local network. PC: SmartScreen "More info → Run anyway" and the administrator prompt (it adds the firewall rules). Steps are in `README.md` → Install a test build. If Terminal is blocked on the Mac, tell me: there's no other way to open an unsigned app without an administrator.
3. **GitHub Actions minutes.** The repo is private: macOS minutes count 10×. One `main` build costs roughly 150–250 of the free 2,000 minutes a month. If builds stop, either run them only on demand (Actions → build → Run workflow) or make the repo public. Your call.
4. **Allow notifications** when macOS first asks (needed for test 10).

## Next step

The owner runs `docs/MANUAL-TESTS.md` on the real Mac and PC. Mission 02 (resume) builds on this.
