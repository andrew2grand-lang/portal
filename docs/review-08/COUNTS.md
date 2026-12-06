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
