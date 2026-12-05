# Review 08: what each screen shows, beta.1 and now

Counted by `scripts/controls.mjs` in every mock state, the Mac window at 552 × 780, nothing scrolled: **buttons** (keys, tabs, chips, links, the ⋯), **switches**, and **lines of text** outside controls (text side by side on one line counts once). beta.1 is the `v0.6.0-beta.1` tag served beside today's `main`. "Why" is filled in wherever a number went up.

| Screen | beta.1 (buttons / switches / lines) | now | Why it went up |
|---|---|---|---|
| searching | 5 / 0 / 5 | 5 / 0 / 6 | same screen (screenshots identical); the counter split one wrapped line in beta.1 |
| searching-long | 8 / 0 / 15 | 8 / 0 / 15 |  |
| nearby | 7 / 0 / 6 | 7 / 0 / 6 |  |
| revoked | 7 / 0 / 4 | 7 / 0 / 4 |  |
| pairing-incoming | 7 / 0 / 6 | 7 / 0 / 6 |  |
| pairing-show | 6 / 0 / 6 | 6 / 0 / 6 |  |
| pairing-wrong-there | 6 / 0 / 6 | 6 / 0 / 7 | same screen; the counter split one wrapped line |
| pairing-type | 7 / 0 / 5 | 7 / 0 / 5 |  |
| pairing-wrong-here | 7 / 0 / 7 | 7 / 0 / 7 |  |
| pairing-paired | 6 / 0 / 4 | 6 / 0 / 5 | same screen; the counter split one wrapped line |
| pairing-locked | 8 / 0 / 10 | 8 / 0 / 10 |  |
| online | 10 / 0 / 7 | 10 / 0 / 7 |  |
| online-ethernet | 10 / 0 / 7 | 10 / 0 / 7 |  |
| connecting | 6 / 0 / 5 | 6 / 0 / 5 |  |
| offline | 9 / 0 / 12 | 10 / 0 / 4 | §4.9 replaced the checks with Try again, Check connection, Connect by IP, Disconnect; 8 lines fewer |
| disconnected | 7 / 0 / 4 | 7 / 0 / 4 |  |
| incompatible | 7 / 0 / 5 | 7 / 0 / 5 |  |
| incompatible-self | 8 / 0 / 5 | 8 / 0 / 5 |  |
| offer-in | 8 / 1 / 8 | 8 / 1 / 8 |  |
| instant | 8 / 1 / 8 | 8 / 1 / 8 |  |
| offer-out | 7 / 0 / 8 | 7 / 0 / 8 |  |
| sending | 8 / 0 / 8 | 8 / 0 / 9 | §4.1: the old layout (one stats line, the item list) replaced the ring and stats strip |
| next | 8 / 0 / 8 | 8 / 0 / 9 | §4.1, as sending |
| receiving | 8 / 0 / 8 | 8 / 0 / 9 | §4.1, as sending |
| stalled | 8 / 0 / 9 | 8 / 0 / 9 |  |
| paused-out | 7 / 0 / 10 | 7 / 0 / 8 |  |
| paused-in | 7 / 0 / 9 | 7 / 0 / 7 |  |
| stopped-out | 8 / 0 / 6 | 8 / 0 / 7 | same lines: the big “44” and its “%” count as two rows |
| stopped-in | 8 / 0 / 6 | 8 / 0 / 7 | as stopped-out |
| waiting-there | 7 / 0 / 9 | 7 / 0 / 6 |  |
| paused-here | 8 / 0 / 5 | 8 / 0 / 5 |  |
| paused-there | 8 / 0 / 5 | 8 / 0 / 5 |  |
| paused-both | new | 8 / 0 / 5 | a new state (Mission 08) |
| resuming | 7 / 0 / 9 | 7 / 0 / 6 |  |
| done-in | 8 / 0 / 10 | 9 / 0 / 6 | §6.1: Copy (received files on the clipboard); 4 lines fewer |
| done-out | 7 / 0 / 11 | 7 / 0 / 10 |  |
| failed | 8 / 0 / 5 | 8 / 0 / 5 |  |
| cancelled | 8 / 0 / 5 | 8 / 0 / 5 |  |
| cancelled-in | 7 / 0 / 4 | 7 / 0 / 4 |  |
| cancelled-there | new | 7 / 0 / 4 | a new state (Mission 08) |
| blocked-peer | 7 / 0 / 9 | 7 / 0 / 9 |  |
| declined | 7 / 0 / 4 | 7 / 0 / 4 |  |
| refused | 10 / 0 / 7 | 10 / 0 / 7 |  |
| many-sending | 11 / 0 / 10 | 10 / 0 / 10 |  |
| many-mixed | 13 / 0 / 15 | 11 / 0 / 13 |  |
| many-offers | 13 / 0 / 10 | 12 / 0 / 10 |  |
| add-device | 11 / 0 / 7 | 12 / 0 / 8 | §4.6: the Send to chips replace Change ▾; the “Send to” label |
| home-two | 11 / 0 / 7 | 12 / 0 / 8 | §4.6, as add-device |
| home-three | 11 / 0 / 7 | 13 / 0 / 8 | §4.6, as add-device |
| clipboard | 15 / 1 / 17 | 14 / 1 / 16 |  |
| clipboard-sync | 16 / 1 / 15 | 14 / 1 / 16 | §4.7: one status line replaces the chip and the sync rows; 2 buttons fewer |
| clipboard-paused | 15 / 1 / 15 | 14 / 1 / 16 | §4.7, as clipboard-sync |
| shelf | 14 / 0 / 11 | 20 / 0 / 8 | §5.1 and the owner's rule: Edit and Remove in a ⋯ per row (3); §5.2: a click on an item's text opens it (3, counted as buttons, drawn as text); 3 lines fewer |
| shelf-empty | 10 / 0 / 5 | 10 / 0 / 5 |  |
| settings | 12 / 4 / 8 | 12 / 6 / 11 | the two new switches (window comes forward, edge light), in Settings as the owner's rule says |
| details | 9 / 1 / 7 | 9 / 1 / 7 |  |
