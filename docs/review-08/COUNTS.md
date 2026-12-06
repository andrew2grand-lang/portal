# Review 08: what each screen shows, beta.1 and now

**In short:** every screen has the same or fewer buttons than in beta.1 except the Shelf (the ⋯ per row the owner's rule asks for, and its item texts, which open the edit card); no screen has more switches (Settings went from 4 to 2); lines of text are level or lower everywhere except the moving transfer (one line: the item list §4.1 asks for). Four screens show one more line only because the counter splits a wrapped line; their screenshots are identical to beta.1's.

Counted by `scripts/controls.mjs` in every mock state, the Mac window at 552 × 780, nothing scrolled: **buttons** (keys, tabs, chips, links, the ⋯), **switches**, and **lines of text** outside controls (text side by side on one line counts once). beta.1 is the `v0.6.0-beta.1` tag served beside today's `main`. "Why" is filled in wherever a number went up.

| Screen | beta.1 (buttons / switches / lines) | now | Why it went up |
|---|---|---|---|
| searching | 5 / 0 / 5 | 3 / 0 / 6 | same screen (screenshots identical); the counter split one wrapped line in beta.1 |
| searching-long | 8 / 0 / 15 | 6 / 0 / 15 |  |
| nearby | 7 / 0 / 6 | 5 / 0 / 6 |  |
| revoked | 7 / 0 / 4 | 5 / 0 / 4 |  |
| pairing-incoming | 7 / 0 / 6 | 5 / 0 / 6 |  |
| pairing-show | 6 / 0 / 6 | 4 / 0 / 6 |  |
| pairing-wrong-there | 6 / 0 / 6 | 4 / 0 / 7 | same screen; the counter split one wrapped line |
| pairing-type | 7 / 0 / 5 | 5 / 0 / 5 |  |
| pairing-wrong-here | 7 / 0 / 7 | 5 / 0 / 7 |  |
| pairing-paired | 6 / 0 / 4 | 4 / 0 / 5 | same screen; the counter split one wrapped line |
| pairing-locked | 8 / 0 / 10 | 6 / 0 / 10 |  |
| online | 10 / 0 / 7 | 8 / 0 / 6 |  |
| online-ethernet | 10 / 0 / 7 | 8 / 0 / 6 |  |
| connecting | 6 / 0 / 5 | 4 / 0 / 5 |  |
| offline | 9 / 0 / 12 | 6 / 0 / 4 |  |
| disconnected | 7 / 0 / 4 | 5 / 0 / 4 |  |
| incompatible | 7 / 0 / 5 | 5 / 0 / 5 |  |
| incompatible-self | 8 / 0 / 5 | 6 / 0 / 5 |  |
| offer-in | 8 / 1 / 8 | 6 / 1 / 8 |  |
| instant | 8 / 1 / 8 | 6 / 1 / 8 |  |
| offer-out | 7 / 0 / 8 | 5 / 0 / 8 |  |
| sending | 8 / 0 / 8 | 6 / 0 / 9 | §4.1: the old layout (one stats line, the item list) replaced the ring and stats strip |
| next | 8 / 0 / 8 | 6 / 0 / 9 | §4.1, as sending |
| receiving | 8 / 0 / 8 | 6 / 0 / 9 | §4.1, as sending |
| stalled | 8 / 0 / 9 | 6 / 0 / 9 |  |
| paused-out | 7 / 0 / 10 | 5 / 0 / 8 |  |
| paused-in | 7 / 0 / 9 | 5 / 0 / 7 |  |
| stopped-out | 8 / 0 / 6 | 6 / 0 / 6 |  |
| stopped-in | 8 / 0 / 6 | 6 / 0 / 7 | same lines: the big “44” and its “%” count as two rows |
| waiting-there | 7 / 0 / 9 | 5 / 0 / 6 |  |
| paused-here | 8 / 0 / 5 | 6 / 0 / 5 |  |
| paused-there | 8 / 0 / 5 | 5 / 0 / 5 |  |
| paused-both | new | 6 / 0 / 5 | a new state (Mission 08) |
| resuming | 7 / 0 / 9 | 5 / 0 / 6 |  |
| done-in | 8 / 0 / 10 | 7 / 0 / 5 |  |
| done-out | 7 / 0 / 11 | 5 / 0 / 6 |  |
| failed | 8 / 0 / 5 | 6 / 0 / 5 |  |
| cancelled | 8 / 0 / 5 | 6 / 0 / 5 |  |
| cancelled-in | 7 / 0 / 4 | 5 / 0 / 4 |  |
| cancelled-there | new | 5 / 0 / 4 | a new state (Mission 08) |
| blocked-peer | 7 / 0 / 9 | 5 / 0 / 9 |  |
| declined | 7 / 0 / 4 | 5 / 0 / 4 |  |
| refused | 10 / 0 / 7 | 8 / 0 / 6 |  |
| many-sending | 11 / 0 / 10 | 8 / 0 / 10 |  |
| many-mixed | 13 / 0 / 15 | 9 / 0 / 14 |  |
| many-offers | 13 / 0 / 10 | 10 / 0 / 10 |  |
| add-device | 11 / 0 / 7 | 10 / 0 / 6 |  |
| home-two | 11 / 0 / 7 | 10 / 0 / 6 |  |
| home-three | 11 / 0 / 7 | 11 / 0 / 6 |  |
| clipboard | 15 / 1 / 17 | 12 / 1 / 14 |  |
| clipboard-sync | 16 / 1 / 15 | 12 / 1 / 14 |  |
| clipboard-paused | 15 / 1 / 15 | 12 / 1 / 15 |  |
| shelf | 14 / 0 / 11 | 18 / 0 / 8 | §5.1 and the owner's rule: Edit and Remove in a ⋯ per row (3); §5.2: a click on an item's text opens it (3, counted as buttons, drawn as text); 3 lines fewer |
| shelf-empty | 10 / 0 / 5 | 8 / 0 / 5 |  |
| settings | 12 / 4 / 8 | 9 / 2 / 6 |  |
| details | 9 / 1 / 7 | 7 / 1 / 7 |  |

## The owner's Send review (2026-12-06): `main` before it, and now

The owner's rule for this round: no more controls or text than the boards show. Counted the same way (`scripts/controls.mjs`, Mac 552 × 780, `main` at 5e2dbaf served beside the new code). Only the screens below changed; every other state is identical.

| Screen | before | now | Why |
|---|---|---|---|
| online, online-ethernet, refused (Send, one paired) | 8 / 0 / 6 | 8 / 0 / 8 | board 5: "Drop files or folders anywhere in this window." under the headline, and "Drop files here" under the tile |
| home-two, home-three, send-one-chosen, add-device (two or three paired) | 10–11 / 0 / 6 | 11–12 / 0 / 6 | board 1: the chips became the panel's tiles (one each, as before), plus + |
| send-none (nothing can receive) | 10 / 0 / 7 | 11 / 0 / 6 | board 4: + ; one line fewer |
| home-six | 12 / 0 / 8 | 12 / 0 / 6 | the tiles that fit, and + |
| many-sending, many-mixed, many-offers (several transfers) | 8–10 / 0 / 10–14 | 12–14 / 0 / 8–12 | the panel is the same row of tiles on every screen (it was one "N computers" heading during transfers); two lines fewer |

On board 1 itself: the gear, two tiles, +, the three places, the drop area, Add files, Add folder and See all: 11, as on the board.

Then the owner asked for the Details bar back (decision 474): every main screen has one more button and one more line, the bar at the bottom, as on the boards. The send list's image previews and Office icons (475, 476) replace an icon with a picture or another icon: no count changes.
