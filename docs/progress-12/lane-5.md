# Lane 5: The window

Branch `mission-12-window`. Brief and plan: see `docs/PLAN-12.md`.

## Items

| Item | State | Cause (file and line) | Proof (test, run, what it was tried on) |
|---|---|---|---|
| 27 what's typed survives any end | built | `engine/shelfNote.ts`: the text was only in the page's memory; `QuitAsk.tsx` could ask, Task Manager can't be asked | `draft.rs` writes it sealed, 250 ms after the last key. `tests/shelf.rs`: `ended_by_force_in_the_middle_of_writing…` (24 real processes killed while they write: the old text or the new one, never half), `once_its_kept_or_emptied_a_draft_never_comes_back`, `nothing_private_that_was_typed_is_written_anywhere`, `a_draft_that_cant_be_written_says_so`, `…cant_be_opened_is_let_go_of`: 6 fail when it's kept only in memory, 15 of 15 pass (this Mac, own build folder, 27 Dec 18:40; CI on Linux and Windows, run 52143110484). `shelf-note.mjs` "ended by force…" (Chrome, WebKit). The real app ended by force: `walk/window.mjs`, `walk/shelf.mjs` (GitHub, see below) |
| 26 the arrows in, nothing asked | built | `stage/ShelfPage.tsx` had Cancel and the main key, and asked on the way out | `shelf-note.mjs`: big and small five times over, by key and by Esc, text, cursor and place in a long text kept; a kept item unchanged, changed, undone, saved; private dots |
| 6 a wide window | built | `Stage.module.css` one column of 720 px in a full-width card, title left, + Add right, keys at the foot | `readyLogic.test.ts`; `ready-grid.mjs` sections 6 to 9; `overlap.mjs` `wide-1` … `wide-548` at the five wide sizes; pictures beside refs 01 to 04 |
| 1 always three rings, no purple | built | `stage/WaitingCard.tsx`: three rings only from 232 px of height, one from 148, none below | `WaitingCard.test.tsx`; `tile-rings.mjs` at every size; `tokens.neutral.test.ts` covers this card's rings now |
| 10 a finished delivery shows from every page | built (the pop-up's side is lane 4's) | `engine/views.ts` `viewFor`: an open panel always won | `views.test.ts`; `received.mjs` "it comes over …", "it waits …": 22 of 22 in Chrome and WebKit (this Mac); `walk/receiving.mjs` |
| 34 Skip means no tips | built | `Welcome.tsx`: both keys sent the same `endWelcome` | `tips.test.ts`; `window-note.mjs` "the welcome's Get started", "the welcome's Skip" (Chrome, WebKit; Skip failed before) |
| 40 tips when asked for | built | `Help.tsx` had the key under one question; `tips.ts` `tipsMay` wanted no session at all; `Tip.tsx` looked for an open page only before a tip came, so one that was up stayed over the page | `tips.test.ts`, `help.test.ts`; `window-note.mjs` "Show tips again on Help's first page", "none while a delivery is under way", "none over a page somebody writes on" (Chrome, WebKit; all three failed before); `walk/help.mjs` |
| 33 one place for every message | built | not `freeSpot.ts` alone, as the brief has it: good news ("Copied", "Kept on the Shelf") was a line in the foot's own row (`Details.tsx` `GoodNews`) and became a note only where it didn't fit, in a small window | `overlap.mjs` measures every kind of note at every size: over the card, in the middle, in the lower half, never in the foot's row, on no key (five new cases never came before); `window-note.mjs` 49 of 49 (WebKit); `notes.test.ts` |
| 41 Clear all asks, no Undo | built | `History.tsx`, `historyUndo` | `double-press.mjs` "History's Clear all" (Chrome, WebKit): one press, a double click, Esc, elsewhere and 3 s keep everything, the second press empties it; `tests/history.rs` `…clear_all_is_for_good`; `key-names.test.ts`: no key has a question mark; `old-parts.test.ts`; `walk/history.mjs` |
| 9 one red | built | `Transfer.tsx` `useCancel` drew a plain key; the red itself was too light (white on it 3.5 to 4.4 : 1) | `key-names.test.ts` has the list: Quit anyway, Restart anyway, Clear history, Remove (a computer), Clear Shelf, Remove (Shelf), Stop sending, Stop receiving, Stop, Clear all. `tokens.test.ts`: 4.5 : 1 or better in both themes, never lighter under the pointer |
| 30 the arrows reach Add more | built | `stage/readyLogic.ts` `moveFocus` counted the files only | `readyLogic.test.ts`; `ready-grid.mjs` with 1, 5, 6 and 60 items |

"This Mac" is the browser preview in Chrome and WebKit here. Nothing of this lane was tried on a real PC or a second Mac.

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

## Needs the owner

- **"Everybody asleep" in a wide window** keeps today's layout: it isn't in the drawings. Safest, since nothing there was complained about.

## For the next one who carries on

- A new message: `say(…)` in `CoreProvider.tsx`; it stands where all of them do.
- A new key that ends something after a question: `variant="remove"`, and a line in `scripts/key-names.test.ts`.
