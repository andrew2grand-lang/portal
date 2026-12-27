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
| 34 Skip means no tips | done | `Welcome.tsx`: both keys sent the same `endWelcome` | `tips.test.ts`; `window-note.mjs` "the welcome's Get started", "the welcome's Skip" (Chrome, WebKit; Skip failed before). `walk/settings.mjs` looks for no tip after Skip in the real app: written, not run yet |
| 40 tips when asked for | done | `Help.tsx` had the key under one question; `tips.ts` `tipsMay` wanted no session at all; `Tip.tsx` looked for an open page only before a tip came, so one that was up stayed over the page | `tips.test.ts`, `help.test.ts`; `window-note.mjs` "Show tips again on Help's first page", "none while a delivery is under way", "none over a page somebody writes on" (Chrome, WebKit; all three failed before); `walk/help.mjs` in the real app (Windows and Linux) |
| 33 one place for every message | done | not `freeSpot.ts` alone, as the brief has it: good news ("Copied", "Kept on the Shelf") was a line in the foot's own row (`Details.tsx` `GoodNews`) and became a note only where it didn't fit, in a small window | `overlap.mjs` measures every kind of note at every size: over the card, in the middle, in the lower half, never in the foot's row, on no key (five new cases never came before); green in Edge and WebKit (run 52154494997); `window-note.mjs` 49 of 49 (WebKit); `notes.test.ts` |
| 41 Clear all asks, no Undo | done | `History.tsx`, `historyUndo` | `double-press.mjs` "History's Clear all" (Chrome, WebKit): one press, a double click, Esc, elsewhere and 3 s keep everything, the second press empties it; `tests/history.rs` `…clear_all_is_for_good`; `key-names.test.ts`: no key has a question mark; `old-parts.test.ts`; `walk/history.mjs` in the real app (Windows and Linux, run 52151561752) |
| 9 one red | done | `Transfer.tsx` `useCancel` drew a plain key; the red itself was too light (white on it 3.5 to 4.4 : 1) | `key-names.test.ts` has the list: Quit anyway, Restart anyway, Clear history, Remove (a computer), Clear Shelf, Remove (Shelf), Stop sending, Stop receiving, Stop, Clear all. `tokens.test.ts`: 4.5 : 1 or better in both themes, never lighter under the pointer |
| 30 the arrows reach Add more | done | `stage/readyLogic.ts` `moveFocus` counted the files only | `readyLogic.test.ts`; `ready-grid.mjs` with 1, 5, 6 and 60 items (Edge, WebKit, Chromium, run 52154494997) |

"This Mac" is the browser preview in Chrome and WebKit here. **Not proved:** the walk on a Mac (GitHub's Macs are asked once, before the release); nothing of this lane was tried on a real PC or a second Mac by hand.

## Decisions (the main session numbers them in DECISIONS.md)

- **27: private text is never written to the drive, so it can still be lost.** Only then does Quit or Restart ask, in one sentence ("That loses the private note you typed on the Shelf.").
- **27: the draft has a key of its own** (`draft.key`), sealed as the Shelf is; a draft that can't be opened is let go of, and the log says so without quoting it.
- **26: a change to an item that was removed on another computer goes into the Shelf's box.** Somebody typed it; it isn't thrown away.
- **26: Copy is grey while an item is changed.** It would copy what's kept, not what's on the screen.
- **6: the one large picture is a call of its own** (`portal_picture`, 1600 px on its longer side): the grid's thumbnails stay small.
- **1: one grey is 190 186 190, not 190 185 190:** the greys test allows 4 between the parts.
- **10: a finished delivery waits** for somebody who types, for an open card or menu, and for a key that's held; then it comes. The page under it stays as it was.
- **33: good news is a note like the others, for 6 seconds, and holds nothing up:** anything else takes its place at once. News that nobody pressed for waits behind a question, and isn't told late.
- **33: "on no key" wins over "the lower part":** in a short window, where a key under it leaves no room, the note stands right over that key.
- **40: the question about the tips has no key of its own any more;** it names the one at the end of the page, which also shows when somebody searches for it.
- **9: the answer that ends or deletes is solid red; the key that only asks keeps its red words.** So "the one red" is the same one the Shelf's second press has.
- **30: End goes to Add more,** the last tile.

## Where a drawing and the app differ

- Ref 04 shows Copy lit while an item is changed; it's grey, as in beta.5 (see above).
- Ref 01 has "They'll arrive together in one folder." under the title: that sentence is item 15's (lane 3). The line is there and carries lane 3's other sentences.

## Needs the owner

- **"Everybody asleep" in a wide window** keeps today's layout: it isn't in the drawings. Safest, since nothing there was complained about.
- **The network hint on "Looking for your computers" has a purple sign.** The brief takes purple out of the waiting card and the rings only, so it stays.

## For the next one who carries on

- A walk of only some parts (`-f only=`) needs their forerunners: `history` wants `sending`, `several` wants `meeting`. Without them five checks fail for that alone (run 52151561752).
- A new message: `say(…)` in `CoreProvider.tsx`; it stands where all of them do.
- A new key that ends something after a question: `variant="remove"`, and a line in `scripts/key-names.test.ts`.
