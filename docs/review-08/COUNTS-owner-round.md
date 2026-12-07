# The owner's round (Clipboard, Shelf, History, "Is this your computer?"): what each screen shows, before and now

**In short:** every screen has one more button, the blue **History** link beside Details that the brief's item 8 adds (Send's Recent, and with it See all, can now disappear). Beyond that, buttons went **down** on Clipboard (14 → 13; with two computers 17 → 16), the Shelf (20 → 19; 23 → 22), History (17 → 9: Send again, Show in Finder and Copy left the rows) and Advanced (8 → 6). Switches went down on Clipboard (1–2 → 0: they're in Change's card). Lines of text went down on Clipboard (14 → 11), the long search (15 → 8) and the empty Shelf (5 → 4).

What went up besides the History link, all moves or screens the brief asked for:

- **The Shelf, after this table was counted** (decision 493): one more key per row, the × beside Copy the owner asked for after board 4 (the mock's four rows: Shelf 19 → 23, with two computers 22 → 26).

- **Settings → General** (2 → 3 switches, 6 → 10 lines): the version, Check for updates and Get test builds moved here from About (item 7); About's key is gone.
- **Advanced** (1 → 4 switches, 10 → 16 lines): the Files section (Leave out hidden system files, Keep each file's original dates, with one line each saying what they mean) and Install updates automatically moved here (item 7); History and What happened left it.
- **Pair another computer finding nothing** (5 → 9 lines): No computers found (board 6) in place of an empty list.
- **owner-existing**: the new "Is this your computer?" (board 1); before, this was the plain Send screen.
- **online, home-two, home-three, add-device, send-one-chosen, send-none, home-six, refused** (one more line): the counter splits Recent's rows differently now that the age sits on its own on the right; the screenshots show the same text.

Counted by `scripts/controls.mjs` in every mock state, the Mac window at 552 × 780, nothing scrolled: **buttons** (keys, tabs, chips, links, the ⋯), **switches**, and **lines of text** outside controls (text side by side on one line counts once). "Before" is 83cb905 (the last commit before this round) served beside today's `main`.

| Screen | before: buttons / switches / lines | now: buttons / switches / lines |
|---|---|---|
| searching | 5 / 0 / 6 | 6 / 0 / 6 |
| searching-long | 8 / 0 / 15 | 9 / 0 / 8 |
| nearby | 7 / 0 / 6 | 8 / 0 / 6 |
| revoked | 7 / 0 / 4 | 8 / 0 / 4 |
| pairing-incoming | 7 / 0 / 6 | 6 / 0 / 6 |
| pairing-show | 6 / 0 / 6 | 5 / 0 / 6 |
| pairing-wrong-there | 6 / 0 / 7 | 5 / 0 / 7 |
| pairing-type | 7 / 0 / 5 | 6 / 0 / 5 |
| pairing-wrong-here | 7 / 0 / 7 | 6 / 0 / 7 |
| pairing-paired | 6 / 0 / 5 | 7 / 0 / 5 |
| pairing-locked | 8 / 0 / 10 | 9 / 0 / 10 |
| online | 10 / 0 / 8 | 11 / 0 / 9 |
| online-ethernet | 10 / 0 / 8 | 11 / 0 / 9 |
| connecting | 6 / 0 / 5 | 7 / 0 / 5 |
| offline | 8 / 0 / 4 | 9 / 0 / 4 |
| disconnected | 7 / 0 / 4 | 8 / 0 / 4 |
| incompatible | 7 / 0 / 5 | 8 / 0 / 5 |
| incompatible-self | 8 / 0 / 5 | 6 / 0 / 2 |
| offer-in | 8 / 1 / 8 | 9 / 1 / 8 |
| instant | 8 / 1 / 8 | 9 / 1 / 8 |
| offer-out | 7 / 0 / 8 | 8 / 0 / 8 |
| sending | 8 / 0 / 9 | 9 / 0 / 9 |
| next | 8 / 0 / 9 | 9 / 0 / 9 |
| receiving | 8 / 0 / 9 | 9 / 0 / 9 |
| stalled | 8 / 0 / 9 | 9 / 0 / 9 |
| paused-out | 7 / 0 / 8 | 8 / 0 / 8 |
| paused-in | 7 / 0 / 7 | 8 / 0 / 7 |
| stopped-out | 8 / 0 / 6 | 9 / 0 / 6 |
| stopped-in | 8 / 0 / 7 | 9 / 0 / 7 |
| waiting-there | 7 / 0 / 6 | 8 / 0 / 6 |
| paused-here | 8 / 0 / 5 | 9 / 0 / 5 |
| paused-there | 7 / 0 / 5 | 8 / 0 / 5 |
| paused-both | 8 / 0 / 5 | 9 / 0 / 5 |
| resuming | 7 / 0 / 6 | 8 / 0 / 6 |
| done-in | 9 / 0 / 6 | 10 / 0 / 6 |
| done-out | 7 / 0 / 7 | 8 / 0 / 7 |
| failed | 8 / 0 / 5 | 9 / 0 / 5 |
| cancelled | 8 / 0 / 5 | 9 / 0 / 5 |
| cancelled-in | 7 / 0 / 4 | 8 / 0 / 4 |
| cancelled-there | 7 / 0 / 4 | 8 / 0 / 4 |
| blocked-peer | 7 / 0 / 9 | 8 / 0 / 9 |
| declined | 7 / 0 / 4 | 8 / 0 / 4 |
| refused | 10 / 0 / 8 | 11 / 0 / 9 |
| many-sending | 14 / 0 / 8 | 15 / 0 / 8 |
| many-mixed | 15 / 0 / 12 | 16 / 0 / 12 |
| many-offers | 16 / 0 / 8 | 17 / 0 / 8 |
| add-device | 13 / 0 / 6 | 14 / 0 / 7 |
| home-two | 13 / 0 / 6 | 14 / 0 / 7 |
| home-three | 14 / 0 / 6 | 15 / 0 / 7 |
| clipboard | 14 / 1 / 14 | 13 / 0 / 11 |
| clipboard-sync | 14 / 1 / 14 | 13 / 0 / 11 |
| clipboard-paused | 14 / 1 / 15 | 13 / 0 / 11 |
| shelf | 20 / 0 / 8 | 19 / 0 / 8 |
| shelf-empty | 10 / 0 / 5 | 10 / 0 / 4 |
| settings | 11 / 2 / 6 | 12 / 3 / 10 |
| send-one-chosen | 13 / 0 / 6 | 14 / 0 / 7 |
| send-none | 13 / 0 / 6 | 14 / 0 / 7 |
| home-six | 14 / 0 / 6 | 15 / 0 / 7 |
| history | 17 / 0 / 11 | 9 / 0 / 11 |
| advanced | 8 / 1 / 10 | 6 / 4 / 16 |
| clipboard-two | 17 / 2 / 13 | 16 / 0 / 9 |
| shelf-two | 23 / 0 / 6 | 22 / 0 / 6 |
| owner-existing | 10 / 0 / 8 | 11 / 0 / 9 |
| pair-another-none | 8 / 0 / 5 | 8 / 0 / 9 |
| details | 9 / 1 / 7 | 10 / 1 / 7 |
