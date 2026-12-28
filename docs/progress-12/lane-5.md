# Lane 5: The window

Branch `mission-12-window`. Brief and plan: see `docs/PLAN-12.md`.

## Items

| Item | State | Cause (file and line) | Proof (test, run, what it was tried on) |
|---|---|---|---|
| 27 what's typed survives any end | done | `engine/shelfNote.ts`: the text was only in the page's memory; `QuitAsk.tsx` could ask, Task Manager can't be asked | `draft.rs` writes it sealed, 250 ms after the last key. `tests/shelf.rs`: `ended_by_force_in_the_middle_of_writing…` (24 real processes killed while they write: the old text or the new one, never half), `once_its_kept_or_emptied_a_draft_never_comes_back`, `nothing_private_that_was_typed_is_written_anywhere`, `a_draft_that_cant_be_written_says_so`, `…cant_be_opened_is_let_go_of`: 6 fail when it's kept only in memory, 15 of 15 pass (this Mac, own build folder, 27 Dec 18:40; CI on Linux and Windows, run 52143110484). `shelf-note.mjs` "ended by force…" (Edge, WebKit on GitHub). **The real app ended by force while something is typed** (CI on real Windows and on Linux, run 52151561752): "it's in the box, line breaks and all", "Kept on the Shelf, and ended by force: … not in the box again", "A private note that's typed: no file of Ithmo's holds a word of it" |
| 26 the arrows in, nothing asked | done | `stage/ShelfPage.tsx` had Cancel and the main key, and asked on the way out | `shelf-note.mjs`: big and small five times over, by key and by Esc, text, cursor and place in a long text kept; a kept item unchanged, changed, undone, saved; private dots: all 100 cases (WebKit, run 52154494997; Edge green too). The walk's nine checks of the page in the real app (Windows and Linux, run 52151561752) |
| 6 a wide window | done | `Stage.module.css` one column of 720 px in a full-width card, title left, + Add right, keys at the foot | `readyLogic.test.ts`; `ready-grid.mjs` sections 6 to 9; `overlap.mjs` `wide-1` … `wide-548` at the five wide sizes; green in Edge and WebKit (run 52154494997). Pictures beside refs 01 to 03 at all five sizes, dark and light, with 1, 2, 6, 14 and 60 items and 1, 2, 3 and 5 computers |
| 1 always three rings, no purple | done | `stage/WaitingCard.tsx`: three rings only from 232 px of height, one from 148, none below. Then, found by the common run: after a big jump of the window the card kept its old form for one painted frame, with the large rings cut off (the size observer's answer is drawn a frame later); the form chosen was right at every size | `WaitingCard.test.tsx`; `tokens.neutral.test.ts` covers this card's rings now; `tile-rings.mjs` also looks at each painted frame (red in Chrome before: 9 of 9 jumps). Every width from 420 to 1300, up and down between 900 and 560 px of height, on both skins: 3526 new sizes, none cut (WebKit, this Mac) |
| 10 a finished delivery shows from every page | done (the pop-up's side is lane 4's) | `engine/views.ts` `viewFor`: an open panel always won | `views.test.ts`; `received.mjs` "it comes over …", "it waits …": 22 of 22 in Chrome and WebKit; the real app: "A delivery is done while Settings is open: … Done leads back to the same tab" (Windows and Linux, run 52151561752) |
| 34 Skip means no tips | done | `Welcome.tsx`: both keys sent the same `endWelcome` | `tips.test.ts`; `window-note.mjs` "the welcome's Get started", "the welcome's Skip" (Chrome, WebKit; Skip failed before). `walk/settings.mjs` finds no tip after Skip in the real app (Windows, Linux, run 52175890148; Mac, run 52173232748) |
| 40 tips when asked for | done | `Help.tsx` had the key under one question; `tips.ts` `tipsMay` wanted no session at all; `Tip.tsx` looked for an open page only before a tip came, so one that was up stayed over the page | `tips.test.ts`, `help.test.ts`; `window-note.mjs` "Show tips again on Help's first page", "none while a delivery is under way", "none over a page somebody writes on" (Chrome, WebKit; all three failed before); `walk/help.mjs` in the real app (Windows and Linux) |
| 33 one place for every message | done | not `freeSpot.ts` alone, as the brief has it: good news ("Copied", "Kept on the Shelf") was a line in the foot's own row (`Details.tsx` `GoodNews`) and became a note only where it didn't fit, in a small window | `overlap.mjs` measures every kind of note at every size: over the card, in the middle, in the lower half, never in the foot's row, on no key (five new cases never came before); green in Edge and WebKit (run 52154494997); `window-note.mjs` 49 of 49 (WebKit); `notes.test.ts` |
| 41 Clear all asks, no Undo | done | `History.tsx`, `historyUndo` | `double-press.mjs` "History's Clear all" (Chrome, WebKit): one press, a double click, Esc, elsewhere and 3 s keep everything, the second press empties it; `tests/history.rs` `…clear_all_is_for_good`; `key-names.test.ts`: no key has a question mark; `old-parts.test.ts`; `walk/history.mjs` in the real app (Windows and Linux, run 52151561752) |
| 9 one red | done | `Transfer.tsx` `useCancel` drew a plain key; the red itself was too light (white on it 3.5 to 4.4 : 1) | `key-names.test.ts` has the list: Quit anyway, Restart anyway, Clear history, Remove (a computer), Clear Shelf, Remove (Shelf), Stop sending, Stop receiving, Stop, Clear all. `tokens.test.ts`: 4.5 : 1 or better in both themes, never lighter under the pointer |
| 30 the arrows reach Add more | done | `stage/readyLogic.ts` `moveFocus` counted the files only | `readyLogic.test.ts`; `ready-grid.mjs` with 1, 5, 6 and 60 items (Edge, WebKit, Chromium, run 52154494997) |

"This Mac" is the browser preview in Chrome and WebKit here. **On GitHub's Mac** (first Mac walk, run 52173232748, state faf027da) these passed: both ends by force, "Typed first, and locked then", "no file of Ithmo's holds a word of it", Quit with a private note, Skip without tips, Clear all, the Shelf's pages, Received over Settings. What failed there is points 7 and 8 below; it waits for the second Mac run. Nothing of this lane was tried on a real PC or a second Mac by hand.

## The independent review (27 Dec, evening): what became of each point

| Point | Verified | Repair | Proof |
|---|---|---|---|
| 1 a delivery that ends while another transfer goes on is shown nowhere | right: `views.ts` `shownSessions` dropped it. A third way to nowhere: files on the send list | from a page Received comes, and only it, until it's put away. On the Send page a note says "… arrived" with Show, which brings Received up; the same over a send list. While somebody asks something it waits until that's answered (the walk had shown the note over a question) | `views.test.ts` (12 were red), `received.mjs` "it comes over Settings while a send goes on", "on the Send page, with another transfer there", "it waits for a question that's on the screen" (red before; Chrome, WebKit); `walk/several.mjs` |
| 2 a text that's locked on another computer stays on the drive, and shows | right, both | `shelfNote.ts` `itemsAre` hears each item's lock and closes it at once; the core knows what its own Shelf has locked and takes it out of the draft (`draft.rs` `shelf_is`) | `tests/shelf.rs` `a_text_that_is_locked_on_another_computer_leaves_the_draft`, `shelfNote.test.ts`, `shelf-note.mjs` "…locked on another computer meanwhile: it's dots from its first frame on" |
| 3 Add, then an end by force, can lose the text | right: "the note is gone" with a drive that takes 1.5 s | what goes to the Shelf stays in the draft until the Shelf's file is on the drive (`desk.rs` `write_then`); ended in between, it isn't there twice after the start | `tests/shelf.rs` `what_went_to_the_shelf_stays_in_the_draft…`, `what_is_on_the_shelf_already_is_not_in_the_box_again`; the walk ends it at once |
| 4 a pasted password is written down | right | at a paste the core is asked whether it's a private copy (`portal_is_private_copy`); nothing is handed over until it has answered, and one is locked | `shelfNote.test.ts`, `shelf-note.mjs` "a password that's pasted…", `tests/clipboard.rs` |
| 5 an old Received jumps over Settings | right (as the list "2 done · 2 stopped") | an id is known as long as its delivery is there, on screen or not | `views.test.ts`, `received.mjs` "one that was there already…" (red before) |
| 6 a failed write, or a key that can't be read for a moment, costs the draft | right, both | the last good file stays unless something was taken out; the file is tried for a second, and let go of only when it can't be opened for good | `tests/shelf.rs` `a_write_that_fails_leaves_the_last_good_one`, `a_key_that_cant_be_read_for_a_moment_costs_nothing` |
| 7 the large picture is soft on Retina; a tall screenshot is a drawn page | right, both | the frame counts in the screen's own points; a picture that's far higher than wide (or the other way round) comes larger, up to 6000 px on its longer side | `readyLogic.test.ts`, `thumbs.rs` |
| 8 five computers scroll from 900 to 999 px | right | five fit from 900 on; their pictures are smaller there, so that the names can be read | `ready-grid.mjs`: 2, 3 and 5 at 900, 951, 1000 and 1274, no name cut |
| 9 nothing hints at a third row | right | where the grid scrolls, a tile of the next row is always cut by its edge (18 px of it or more); the space round it gives way | `readyLogic.test.ts` (every height from 200 to 900), `ready-grid.mjs` (60 sizes) |
| 10 the keyboard is nowhere | right, all three | Received's title, then what had it before (nothing: the page's title); the note, at its end; History's title | `received.mjs`, `shelf-note.mjs`, `double-press.mjs` |
| Proofs | right | three rings on the welcome too, and it's measured; `ready-grid.mjs` in dark in Edge (`ui.yml`); an item that's only read doesn't hold Received back; the walk types first and locks then | `tile-rings.mjs`, `walk/window.mjs` |

### The second look at these repairs (27 Dec, night)

| Point | Verified | Repair | Proof |
|---|---|---|---|
| 1 a delivery is shown nowhere while an unanswered offer waits behind an open page | right: `useArrivals.ts` waited for every question, also one nobody sees | it waits only for a question that's on the screen. Over a page Received comes; who asked before that waits where it was (`World.asked`), who asks meanwhile comes first | `received.mjs` "it comes over Settings / History / Help while a question waits on the Send page" (red before), `views.test.ts` |
| 2 Received takes somebody away while they type | right, both cases | typing is also a field with the keyboard in which something was typed in the last 5 seconds, whatever is in it now | `received.mjs` "it waits on the Shelf while somebody types: the box is emptied…", "…it has just been kept…" (red before) |
| 3 the note lies over Pause and × | right (d-note-420.png) | the keys in the rows of transfers count (`freeSpot.ts` `row`): beside them where there's room; where there's none the note stays low and the list can be scrolled out from under it | `freeSpot.test.ts`; `overlap.mjs` `note-arrived-beside-2` and `-5` at every size (red before); all notes, 130 runs (WebKit) |
| 4 a key that Windows can't unlock for a moment costs the text | right: `shelf.rs` called every such error no good | ten tries in a second, as for a file that can't be read; after that a key that can't be unlocked goes, a file that can't be read stays | `draft.rs` `what_cant_be_read_is_tried_for_a_second_and_only_what_is_no_good_goes`, `tests/shelf.rs`; `shelf`, `lib`, `report` on Linux (run 52179875959) and Windows (run 52179878752) |
| 5 Received wasn't there after 3.2 s | **it never came at all for whoever used the keyboard** (0 of 12 tries; by mouse 0.03 to 0.48 s). The animation library makes up a `pointerdown` when Return is pressed on a key, and its end only if that key is still there; the gear goes away with the page it opens, so it looked like a press that never ends | only a real pointer counts, and one that isn't held any more never | `received.mjs` "it comes over Settings that was opened by the keyboard" (red before); every "it comes over …" allows 2.2 s now |
| 6 the proofs that were missing | right | (none) | full walk 52175890148 (state 1b575871, before `f9c4ac66`), green on Linux and Windows: "Kept on the Shelf, and ended by force at that moment", "Ended by force while something is typed"; on Windows, too: "Typed first, and locked then", "no file of Ithmo's holds a word of it", the three about Quit. The note with Show: see 10. `answers.rs` on a Mac: its run (52173232748) was cancelled before it got there |
| 7 (first Mac walk) "beside it.txt" is left of the cancelled send | the check's fault, as the coordinator read it | `walk/several.mjs` counts from after that delivery on | waits for the second Mac run |
| 8 (first Mac walk) Help isn't up; the tip on Send; the next delivery doesn't ask | all three the walk's. (a) `tidy` gives up silently while the page before still lies over the key: Help was never pressed (in WebKit here Help came up 40 of 40 times, 0 to 570 ms after Open Settings). (b) `roomy` makes the Mac's window fill the screen, over 900 px wide, and there the send list says "Ready to send" and "5 items ready to send" (item 6), which the walk took for something else; the four Recent and list failures before it have the same cause, and "Nobody's there" too. (c) the walk asked for the old answer "Arrivals"; since item 16 the question offers "Loose", "Ithmo folder", "New folder each time". So it was red on Linux and Windows, too (52175890148): the question itself was on the screen | `help.mjs` uses `press` and asks for "Loose"; `inpage.mjs` gives the send list one name, in a wide window too | `inpage.test.mjs`; waits for the second Mac run |
| 9 (WebKit on Linux) the strip; the keyboard on "Settings"; the box says "Milk" | the strip: the check looked before a slow computer had drawn the new size (the values are those of up to three sizes before). The keyboard: **Ithmo's**: a second look came before the window had drawn what the first one led to, and noted the wrong place. "Milk": my new case left an item locked for the next one, which has the same page | the check waits until it stands still; `useArrivals.ts` shows once; the case unlocks it again | `ready-grid.mjs` (60 sizes) and all 104 cases of `shelf-note.mjs` in one run (WebKit here); `received.mjs` "it comes over …" (WebKit here); on Linux: waits for the next common run |
| 10 (full walk 52175890148) "beside it.txt" is red on all three systems | the check's fault, the same as 7: `nothingKept` compared with a moment before the delivery that's meant to stay. It's the check's last step: the note, its Show, Received, and Done back to the running send were pressed and seen before it, on Linux, Windows and the Mac | it's set anew right before Stop sending | waits for the next walk |
| 11 (Windows) nobody pressed Add more, Clear, Send to, Remove on "Ready to send" | not a hole: `walk/window.mjs` hands a file over with "Send with Ithmo" and then presses Maximise. Only Windows has that key in its title bar (Linux wears the Mac's clothes, without it). Filling the screen, the list is the wide one and is called "Ready to send" instead of "1 item", so its keys counted as other ones | the same name for both (`inpage.mjs`); under it all of them are pressed, on both systems | `inpage.test.mjs`; waits for the next walk |

**Found by the Windows run of point 4:** when the draft's key wasn't there for an instant, a new one was made only to read with it, and the text
was lost. A key is never made for reading now (`tests/shelf.rs` `a_key_that_cant_be_read_for_a_moment_costs_nothing`, second half).

**An offer that comes in while a page is open and Ithmo is in front** (looked at only, nothing built): on Clipboard, Shelf, History, Help and
Details there's a red 1 on Send and "Wants to send" under the computer's name. **On Settings, About and Advanced the window says nothing at
all:** they have neither the places nor the computer, and Rust sends no note because "the window shows it by itself" (`popup/mod.rs`
`place_for`, `Where::There`). Only the red number on the icon in the Dock or the taskbar tells. It was so in beta.5: the same `There`, the same
header, an open page wins there, too (`views.ts`). With "Bring Ithmo forward when something arrives" the window comes to the front, and the page stays.

### Proofs of the first review

The core's part of 2, 3, 4 and 6: the five new tests were red on `5bc39119` (run 52164934484) and are green with the repair (run 52165397410: `shelf`, `clipboard`, `lib`, `report`, CI on Linux). The reviewer's own script (`review-5/b.mjs`), run on the repaired state, says the right thing at every step.

Found on the way: `src-tauri/tests/answers.rs` (it runs on a Mac only) didn't know the draft's commands and would have failed there; they're in its list now. **That test has to run on a Mac once.** From the walk: End goes to the last file, as before item 30 (`readyLogic.test.ts`, `ready-grid.mjs`).

## Decisions (the main session numbers them in DECISIONS.md)

- **27: private text is never written to the drive, so it can still be lost.** Only then does Quit or Restart ask, in one sentence ("That loses the private note you typed on the Shelf.").
- **27: the draft has a key of its own** (`draft.key`), sealed as the Shelf is; a draft that can't be opened is let go of, and the log says so without quoting it.
- **26: a change to an item that was removed on another computer goes into the Shelf's box.** Somebody typed it; it isn't thrown away.
- **26: Copy is grey while an item is changed.** It would copy what's kept, not what's on the screen.
- **6: the one large picture is a call of its own** (`portal_picture`, 1600 px on its longer side, more for a very tall or wide one): the grid's thumbnails stay small.
- **1: one grey is 190 186 190, not 190 185 190:** the greys test allows 4 between the parts.
- **10: a finished delivery waits** for somebody who types, for an open card or menu, and for a key that's held; then it comes. The page under it stays as it was.
- **33: good news is a note like the others, for 6 seconds, and holds nothing up:** anything else takes its place at once. News that nobody pressed for waits behind a question, and isn't told late.
- **33: "on no key" wins over "the lower part":** in a short window, where a key under it leaves no room, the note stands right over that key.
- **40: the question about the tips has no key of its own any more;** it names the one at the end of the page, which also shows when somebody searches for it.
- **9: the answer that ends or deletes is solid red; the key that only asks keeps its red words.** So "the one red" is the same one the Shelf's second press has.
- **30: End goes to the last file,** as before; Add more is one step on with the arrow.
- **27: a text may be in the draft and on the Shelf for a moment, never in neither;** at the start the Shelf counts.
- **27: a private text that goes to the Shelf isn't held in the draft.** Ended by force within the second before the Shelf's file is there it's lost, as it was before Mission 12: it's never written down unsealed or beside the Shelf.

## Where a drawing and the app differ

- Ref 04 shows Copy lit while an item is changed; it's grey, as in beta.5 (see above).
- Ref 01 has "They'll arrive together in one folder." under the title: that sentence is item 15's (lane 3). The line is there and carries lane 3's other sentences.

## Needs the owner

- **"Everybody asleep" in a wide window** keeps today's layout: it isn't in the drawings. Safest, since nothing there was complained about.
- **Should Settings, About and Advanced say something when somebody wants to send?** With Ithmo in front they say nothing at all, only the icon's red number does (see above, "An offer that comes in while a page is open"). It was so in beta.5; left as it is.
- **The network hint on "Looking for your computers" has a purple sign.** The brief takes purple out of the waiting card and the rings only, so it stays.

## For the next one who carries on

- **Everything of this lane is on `mission-12-window`;** nothing is half done.
- **Not proved yet:** the walk's step with the note and its Show (`walk/several.mjs` "A delivery is done while something goes to the other computer…") was reached in the full walk 52175890148 on both systems and is red there only for its last line, the check's own fault (point 10). It waits for the next walk.
- A partial walk that needs the second computer: `guessing` has to be in it, too ("the tenth wrong code in all" counts its codes), or better the whole walk.
- `check.yml -f only=` takes `lib` once: "lib:draft lib:thumbs" fails before it begins.
- A walk of only some parts (`-f only=`) needs their forerunners: `history` wants `sending`, `several` wants `meeting`, `knocking` and `stranger` (that one pairs the second computer). Without them they fail for that alone (runs 52151561752, 52172970346).
- A new message: `say(…)` in `CoreProvider.tsx`; it stands where all of them do.
- A new key that ends something after a question: `variant="remove"`, and a line in `scripts/key-names.test.ts`.
