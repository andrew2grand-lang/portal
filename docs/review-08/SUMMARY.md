# Review 08: fresh eyes on Ithmo 0.6.0-beta.2

Three reviewers (subagents) saw only the 330 screenshots in `docs/screens/m08`
(the mock core, Mac and Windows, 552 × 780 and 420 × 560), the Help text, and
one line: "Ithmo moves files and your clipboard between your computers, and
keeps a shared Shelf of text you want on all of them." They did not see the
mission, the plan or the decisions.

- **N**: a non-technical person with two laptops.
- **Dev**: a developer moving snippets, keys and files between a Mac and a PC.
- **Des**: a designer checking that every screen looks like one calm app.

**Nobody rated anything "blocks use".** Every point rated "confuses" or "looks
broken" is either fixed below (screenshots retaken after the fix) or explained
under "Not changed".

## Fixed

| # | What the reviewers saw | Who | Fix |
|---|---|---|---|
| 1 | The offer's "Always accept from Desk PC" switch was already on | N, Dev | Demo data: the demo computer was still on Mission 07's Always. A computer set to Always never gets an offer screen; demo pairings now Ask (§2.1) |
| 2 | Away or connecting computers ticked under Send to and counted ("Send to 4 computers"), against Help | N, Dev, Des | A chip is ticked only when that computer will get the files; the title counts only those; a ticked computer that's away keeps its place, greyed, and the line says "Old Laptop isn't connected and won't get them". An away chip can't be clicked |
| 3 | Help says Downloads; the screens said Downloads/Ithmo, with "Straight in" selected | N, Dev | Demo data: a fresh install receives straight into Downloads (decision 443); the demo now does too |
| 4 | At the smallest window the pairing question's Yes / Not now and the pairing-locked banner were cut, the card over them | N, Dev, Des | A question or warning above the card shows whole, up to 40 % of the window; at short heights the card may go down to 150 px, its content scrolling inside it |
| 5 | "Doesn't accept files": "Nothing was sent" over a half-hidden "Waiting for MacBook Pro…" | N | One line: "Nothing has been sent yet. They go as soon as MacBook Pro allows files from Desk PC (Settings → Devices there)." The waiting line is gone |
| 6 | Clipboard paused: orange "Paused until 19:04" with the switch still on; Resume only in the ⋯ | Dev, Des | "Resume" on the status line, and the switches dimmed while paused |
| 7 | Several computers: a grey dot with 3 of 4 connected, a hollow dot while two transfers move | Dev, Des | The dot shows the best state (blue while anything moves, green while any is connected), and the line says "3 of 4 connected · …" when not all are |
| 8 | The Shelf's lock key was an icon with no word and no clear on/off | Dev, N | It says "Private", with an open lock when off and a filled one, dark, when on |
| 9 | The Received / Sent moment's summary line under the keys at the smallest window | Des | At short heights the moment drops its tile, as the other centred screens do |
| 10 | The send list's line repeated the computers the chips show, pushing the list down | Dev, N, Des | With chips, the line says only what ("213 files · 630 MB") |
| 11 | Details' "What happened, newest last." and History's rows squeezed one word per line at 420 px | Des | The heading's switch, and a History row's keys, take their own line at the narrowest width |
| 12 | About: "0.5.0-beta.1 … 0.5.0-beta.2 is ready" with Get test builds off | N | Demo data: 0.6.0-beta.2, test builds on (a test build's default) |
| 13 | A private copy listed under Recently received, against "never sent" | Dev | Demo data: nothing in the app sends private text, and the gate refuses marked copies, so it can't arrive; removed from the demo |
| 14 | "2 items left out: 1 link and 1 system file" | Des | Demo data: system files are left out silently now (decision 435); the demo's two are a link and a file that couldn't be read |
| 15 | The pairing question: "Change it in Clipboard" read as Settings → Clipboard | N | "You can change it on the Clipboard tab." |
| 16 | Help left out Never | Dev | Help: "one set to Never can't send you files, and it says so" |
| 17 | The edit card said "Saved here…" before Save | N | "Saves here and on Desk PC" |
| 18 | Progress drawn two ways: big % and bar while moving, a pink-to-purple ring when paused, waiting or stopped | Des | One style everywhere: the big percentage and the bar, with the pause sign where the orb goes when nothing moves |

## Not changed

| What | Who | Why |
|---|---|---|
| "Send your copies to Desk PC?" sounds like files | N | The owner's words (§2.6); its second line now says it's what you copy |
| "Not reachable" in the header, "Away" on the chips; Disconnect among that screen's keys | N, Dev | The owner's words and keys for that screen (§4.9); a chip has room for one short word |
| The Mac's "online-ethernet" shows Wi-Fi, the PC's Ethernet | N | Correct: each window shows its own computer's connection (the demo Mac is on Wi-Fi, the PC on Ethernet) |
| No record of where a clipboard copy went | Dev | With one paired computer it's that one; with several, Clipboard says "To …" before you send. History keeps files only, by design (privacy) |
| A dropped connection shows "Paused" in the header | Dev | The transfer is paused (it continues by itself); the card says why |
| The send list and nearby list still scroll at 420 × 560 with a notice or several computers | N, Dev, Des | The smallest window; they scroll, with the fade showing there's more |
| Nits: icons (→ vs ↗), white vs dark row keys, the orb as dust in stills, Windows title-bar spacing, two red Clear buttons in Settings, "Résumé_ Q3_.pdf" in the demo, "newest first" vs "newest last" | Des, N | Listed for the owner; none changes what a person can do |
