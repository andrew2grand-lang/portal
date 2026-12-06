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

# Round 2: the owner's rule, "Is anything more complicated or busier than it needs to be?"

The owner's rule arrived after beta.2 was published: Ithmo stays simple, no screen busier than 0.6.0-beta.1 unless the brief replaced one thing with another, and whatever reviewers flag as busier than it needs to be is fixed. Three new reviewers (the same three kinds, nothing else to go on) saw the screenshots after the first cuts and were asked that question too. One problem was rated **blocks use**: with six computers at the smallest window, the Send to chips wrapped onto three rows and pushed Add files off the screen.

## Fixed in round 2

| What they flagged | Who | Now |
|---|---|---|
| Six chips push Add files off the smallest window (**blocks use**) | Des, N | The chips are one row that scrolls sideways, fading at its edge |
| "Not reachable" has four keys | N, Dev, Des | Try again, and a ⋯ with Check connection, Connect by IP and "Disconnect (stays paired)": the owner's rule puts connection checks behind a ⋯ |
| Clipboard: a status line that repeats the switch, a dark band of shortcut keycaps, two keys on each received row | N, Dev, Des | The status line shows only while paused or with several computers; the shortcut is a small grey hint beside Send clipboard; each row has Copy and a ⋯ (Put on Shelf or Save as file) |
| "Send my copies to …" in two places | N, Dev, Des | Only on the Clipboard place |
| Settings: a tab for one row; rarely used switches and two red Clear keys on General | N, Dev, Des | Three tabs. General: name, open at login, bring forward, the shortcut. Received files gains Keep original dates and Skip system files; About gains Get test builds; Advanced gains Details, the edge light and the Clear keys |
| The Details bar on every screen | N, Dev, Des | Gone from the main screens; Settings → Advanced → Details. The bottom row keeps the short clipboard messages |
| The Wi-Fi pill on every screen | N, Dev, Des | Gone from the header; Details and the connection check say how it's connected |
| Done: "2 items left out" three times, "every file checked", "Continued after the connection dropped…" | N, Dev, Des | Said once, in "Show the 2 items left out"; no reassurance lines on success |
| Send: the "Send to" label, "Drop files or folders anywhere in this window" beside "Drop files here", "to Desk PC" twice on the send list, "can't be sent" twice | Dev, Des | The title says where; a line under it only for a warning; each said once |
| The Shelf's Private looked like a second Add key; on or off unclear | Dev, N, Des | A flat toggle, dark with a closed lock when on, an open lock when off; the same in the edit card (lock only at the narrowest width) |
| Too many dark keys: row Copy keys, the drop area's tile | Des | Row Copy keys and the drop tile are light; one dark key per screen |
| A paused transfer's pause sign in a grey circle looked like a key; a greyed Resume that can never be pressed | N, Des | A plain sign; Resume shows only for the computer that can resume (the line under the title says who can) |
| Five title patterns for still transfers; "Sending Site photos and 2 more to Desk PC stopped partway" | Des | "Sending to Desk PC: stopped partway", what was going in the line under it; ▶ on Resume |
| The red badge widened the Send tab and pushed the others | Des | On the tab's corner; nothing moves |
| Bars ending at different places with several transfers | Des | The numbers beside each bar have one width |
| "Removed this pairing." and "Nothing goes between them now." | N, Des | No full stop; "Nothing goes between Desk PC and this computer now." |
| Windows Help named Mac password apps; network talk in the connection check ("removes the block (Ithmo)", "the PC connects out to the Mac") | Dev, N | Windows Help names Windows password managers; "Fix it lets Ithmo through again"; "Windows treats “Home Wi-Fi” as a public network; Ithmo is allowed on it" |
| Help written for engineers (".framework", ".tar archive", "items are not passed further along", "respect the private mark") | N | Plainer: "An app arrives whole…; on Windows it's saved as one archive file", and so on |

## Not changed in round 2

| What | Who | Why |
|---|---|---|
| Resume for a paused clipboard only in the ⋯ | N, Dev | The owner's rule names the clipboard pause options as ⋯ items; the status line says "Paused until 21:14" and the switches dim |
| "Light around the window while files move" is decorative | Dev, N | The owner asked for this switch (§2.5); it's in Settings → Advanced now |
| Drop Copy from the Received moment | Des | The owner asked for it (§6.1) |
| "Send your copies to Desk PC?" reads as files | N | The owner's words (§2.6) |
| No record of where a clipboard copy went | Dev | Would add a list to a main screen; History keeps files only, by design |
| The file list on a paused screen | Des, Dev | beta.1 had none there; the owner's rule keeps paused screens as calm as they were |
| Receiving shows under the Send tab; no Pause in the multi-transfer list; Clear in History's or the Shelf's own ⋯; the doctor's Try again when all is green | Dev, N, Des | Nits, or would add controls to main screens |
| The header's stacked device tiles; the Windows title bar's gear and mark | Des | Nits for the owner, listed in Needs the owner |
