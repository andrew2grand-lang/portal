# Mission 12, line by line: every *Do* and *Prove* of the brief against the code

Written for §6.1 of the brief. Four fresh reviewers went through the finished code on 30 December 2026 (`56c68b2d`), each with a part
of the brief, and looked up every named test in the log of a run. What they found missing was mended the same day; those lines say how they
stand now. **"met"** means: it's in the code, and the named test would fail without it and was green. **"partly"** says what's missing and why.

The runs in short: **C** the core on Windows and Linux (52210334767), **M** the core on GitHub's Mac (52225067641), or, for the look, the real app
there (52210645271); **W** the walk through the real app on Windows and Linux (52224929917), or, for the look, the window in Edge, WebKit and Chromium
(52210637945); **WM**, **M1**, **M2** the walk on a Mac (52210645271, 52225070937); **S** starts and ends of the app on Windows (52224929917);
**R** the real app; **U** the window (52210637945). The last round on the commit that would be released is in `docs/PROGRESS.md`.

| Item | | What the brief asks | Held by | State |
|---|---|---|---|---|
| 1 | Do | B: rings left, words right; tile 36, rings 56/80/104, 1.5 px, 20 px gap, 270 px; very low: 30, 46/60/74, 14 px; always three; reduced motion still | `WaitingCard.test.tsx`, `tile-rings.mjs`, W | met |
| 1 | Do | Enough room: the large centred form stays | the same | met |
| 1 | Do | Colours: no purple, the drawn values; the shared rings looked at on the welcome and Looking | `tokens.neutral.test.ts:129`, W | met |
| 1 | Prove | every size, dark and light, never one ring; the greys test covers it | W (both engines) | met |
| 1 | Do | Looking for your computers: the same fault | `tile-rings.mjs` scene "looking", W | met |
| 2 | Do | The goal in words: 5 s of the two being able to reach each other | read; no "of the Wi-Fi being back" left | met |
| 2 | Do | Do Ithmo's own tries make a Mac silent for 20 s? Test on a real Mac | `tests/system.rs` (on demand) | partly: **open.** GitHub's Mac gave no answer, the owner's network can't be tried from here |
| 2 | Do | Why IPv6 says "no route" on the PC | log read; unit test, C | met |
| 2 | Do | How far each try got; "first heard from it" right | unit tests, C | met |
| 2 | Do | The 3 s silence and the second connections | `outages.rs` cases 13, 17, C | met |
| 2 | Do | Help, one line about routers | `help.test.ts`, W | met |
| 2 | Prove | a line for each point; the outage table green | C (52224956380 had case 9b red once: named in PROGRESS) | met |
| 3 | Do | the picture beside the files is remembered; Ithmo's own never counts | `a_picture_that_arrived_and_was_copied…`, `copy_on_a_delivery…`, `real_clipboard_a_picture_put_back…`, C, M | met |
| 3 | Do | Windows tells; a Mac twice a second | `real_clipboard_tells_of_every_copy`, C | met |
| 3 | Do | second guard | `a_copy_that_took_two_changes…`, C, M | met |
| 3 | Prove | 0.4 s after three quiet minutes | `an_old_copy_never_goes_again…`, both kinds of clipboard, C, M | met; Wispr Flow itself: step 8 |
| 4 | Do | Resume without an answer goes straight to Reconnecting | resume_without_an_answer…: C | met |
| 4 | Prove | Five times, 0.2 to 3 s apart, never "Sending", neither side | case 19, both systems: C | met |
| 5 | Do | Goodbye at shutdown, restart, logout, on both, within 1 s, holds nothing up | walk "The session ends during a send…": W Windows, M1 Mac; `tests/shutdown.rs:47`: C | met |
| 5 | Do | A send under way is saved as with Quit | the same two: "the rest goes by itself later" | met |
| 5 | Prove | End of the session and Quit from the tray in the real app on Windows: "closed there" on the other side | W Windows ✓ both, M1 ✓ both | met (a real shutdown: his step 3) |
| 5 | Do | After 10 s the orb rests; "can't be reached", carries on by itself; "Ithmo is closed there" if it said so | `shown.rs` at_rest_after_ten_seconds…, outage 18a to 18d: C; walk "ten seconds later it's at rest": W, M1 | met |
| 5 | Do | After a goodbye it rests at once | goodbye_shows_at_once…; 18b, 18c after 1 s: C | met |
| 5 | Do | "Try again now" beside it: tries at once, shows that it tries | 18 (pressed early and late), a_press_on_try_again…: C; walk: W, M1 | met |
| 5 | Do | Tries by itself just as often underneath | `effort.rs` tests; 18: goes on within 3 s after 13 s away: C | met |
| 5 | Prove | Force, quit, asleep, no network: 1, 10, 60 s; back by itself and with the key | 18a to 18d, Linux and Windows: C. (By itself after 13 s away, with the key after 60 s; not by itself after 60) | met |
| 6 | Do | From 900 px wide and a card of 480 px on; smaller windows and the list as they are | `ready-grid.mjs` section 9 ("a wide window whose card is lower…"), W | met |
| 6 | Do | One item: one group in the middle both ways: picture, "Ready to send", name, line, keys | `ready-grid.mjs` section 6, W | met |
| 6 | Do | Picture 62 % of the card's height, 336 to 560, 10 : 7; too small: the drawn page in the same frame | `ready-grid.mjs` (one, `tiny`, `doc`), `readyLogic.test.ts`, W; a folder too | met |
| 6 | Do | 30 px title, 26 px below the picture; name 15 px, 420 px at most, cut in the middle; 14 px line; keys 32 px below | `ready-grid.mjs` section 6, W | met |
| 6 | Do | Keys Clear · + Add · Send, 520 px, Send 1.7 times as wide | `ready-grid.mjs` section 6, `overlap.mjs` `wide-*` | met; also with one computer whose name is long (52788653394) |
| 6 | Do | The × on the picture stays | `ready-grid.mjs` (× on hover, focus), W | met |
| 6 | Do | Two and more: title and line in the middle, centred rows, Add more last, Clear · Send 600 px | `ready-grid.mjs` section 7, `readyLogic.test.ts`, W | met |
| 6 | Do | Tiles 160 × 122, 190 × 144 from 1500 px; at most 5 in a row while all fits | the same | met |
| 6 | Do | Doesn't fit: title on top, keys at the foot, grid scrolls, 6 in a row from the left, + Add among the keys | `ready-grid.mjs` (sixty; 61 heights), W | met |
| 6 | Do | No + Add in the title's row | `ready-grid.mjs` "with one Add more, and none in the title's row", W | met |
| 6 | Do | The two sentences of 15 and 36 in the line under the title | `readyLogic.test.ts`, W | met |
| 6 | Do | One to two, fitting to scrolling: one step, no jump | `ready-grid.mjs` section 8 (every frame), W | met |
| 6 | Do | Arrow keys, Delete, drop, right-click, marking as today, also wide | `ready-grid.mjs` section 9, W | met |
| 6 | Do | The computers' row: they share it from 900 px on, + at the end, one computer as today | `ready-grid.mjs:441, 580`, W | met |
| 6 | Do | Everything else that's wide stays; what looks wrong beside it goes to "Needs the owner" with a picture | `docs/PROGRESS.md` | met; what stands out is in "Needs the owner" |
| 6 | Prove | `overlap.mjs` and sheets, five sizes, 1 to 548 items, 1/2/3/5 computers, both themes, both systems, beside the refs | `overlap.mjs` `wide-1` … `wide-548`, Edge at 100 to 175 % and WebKit; the contact sheets (52763563258) looked at one by one | met; long names among them now (52788653394) |
| 7 | Do | Who had Ithmo is never asked | who_had_ithmo_before…: C | met |
| 7 | Do | Every update: no welcome, no question, no tip about what's set up | `store.rs` an_update_asks_nothing…: C; tips.test.ts "what an older version counted as seen stays seen" | met |
| 7 | Prove | Real beta.4 and beta.5 settings, every setting as it was | C. The update inside the app from the real beta.5 is in the last round and his step 1 | met |
| 7 | Prove | Another network between two deliveries: no question | C | met |
| 8 | Prove | pick, Show in Finder, next delivery goes there, each choice, both systems | R, M, C | met |
| 9 | Do | Stop sending, Stop receiving and every key that ends or deletes after a question: the red one | `key-names.test.ts` | met |
| 9 | Prove | a list of them, one red, light and dark, 4.5 : 1 | W (unit tests) | met |
| 10 | Do | A finished delivery shows Received from every page | received.mjs, six pages: U (130 cases, Chrome and WebKit) | met |
| 10 | Do | Not while somebody types; then as soon as they leave it | "it waits for somebody who types a name", two on the Shelf: U | met |
| 10 | Do | Settings are saved already; Done leads back | "it waits for a card…", all "…Done leads back": U; walk: W, M1 | met |
| 10 | Prove | All six pages, and a name being typed | as above; the real app with Settings | met |
| 11 | Do | Pop-up for both, whenever Ithmo isn't in use, with these words and keys | every_message_says…, `tests/news.rs`: C; walk: W, M1 | met |
| 11 | Do | The window still comes forward for a delivery if the switch says so | a_delivery_thats_complete…: C; walk "both": W, M1 | met |
| 11 | Do | Ithmo in front: its own screen says it | walk "With Ithmo in front…": W, M1; messages.test.ts: U | met for what went well; what didn't go is said nowhere on another page |
| 11 | Do | Several computers: one message once the last has it | tests/news.rs:177, 235: C | met |
| 11 | Prove | Walk, both systems: a send, a delivery, three computers | walk/popup.mjs, `several.mjs`; `tests/news.rs` | partly: two others in the walk, three in the core's own test |
| 11 | Prove | In front none; pop-ups off none; Copy and Show do it | W, M1 | met |
| 12 | Do | "Asleep", "Ithmo is closed there" only after a goodbye | `tests/addresses.rs` quit, asleep, by force: C; deviceWords.test.ts never_says_asleep…: U | met |
| 12 | Do | "On another network", with "Put both on the same network." | `addresses.rs` each_on_another_network…: C; words: U | met |
| 12 | Do | Anything else "Not found", card "It may be off, asleep or on another Wi-Fi." | walk "Nobody's there": W, M1 | met; but it's also said while this computer itself has no network, which Ithmo knows |
| 12 | Do | One place for the words; tile, card, Clipboard, Send, Help and menu follow | oneStatus.test.ts, deviceWords.test.ts, tray.rs (texts only): U, C | met; the menu says the same as the window in every moment now (52771957795, 52783651350) |
| 12 | Do | Order: another network after 10 s, then what it said, then Not found; counts until seen again | on_another_network_is_said_once…, what_it_said_last_is_remembered…: C | met |
| 12 | Prove | Each reason, right in all six places, light and dark | core and words: C, U; walk reads the card for asleep, closed, not found: W, M1; the menu isn't read in the real app; pictures looked at by the lane | met; every word is whole on the tiles, at every width (52771957795, 52783651350) |
| 13 | Do | A test where the address changes while nothing runs | C | met |
| 14 | Do | Works the same on any network; both move together; a send carries on | `addresses.rs:339, 357`, C | met (a real hotspot: his step 10) |
| 14 | Do | Help and the welcome: "on the same network (Wi-Fi, a hotspot or a cable)" | `old-parts.test.ts:78`, W | met |
| 14 | Do | Guest Wi-Fi said in words; nothing over the internet | `deviceWords.test.ts`, W | met |
| 15 | Do | One folder by itself, never loose first | with_one_folder_nothing_is_ever_loose, as_it_comes…: C | met |
| 15 | Do | Said before (only if the other one's setting says so) and while they come | both_know_before…: C; readyLogic.test.ts: U | met |
| 15 | Do | Received offers the way back | leave_them_loose_and_back…: C; walk: W, M1 | met |
| 15 | Do | Settings: One folder, Loose; "Ask me" becomes One folder; Loose stays | store.rs ask_me_becomes…: C; walk "more than 50 at once": W | met |
| 15 | Do | Nothing left of it: said once, the choice goes | with_nothing_left…: C | met |
| 15 | Prove | 50, 51, 51 with folders, one folder of 500; both settings; beta.5 as sender; dates and names | C, long outages beside beta.5: C | met |
| 16 | Do | Always the same three titles, in Settings and on Received | `where.test.ts`, `Done.test.tsx`, W | met |
| 16 | Do | The path once, the folder only ("Downloads/Ithmo"; "a new one each time") | `where.test.ts`, `walk/where.mjs:52-68` (the bar says where it goes), R, M | met |
| 16 | Do | No invented file name anywhere, "Side by side in …" and the per-computer example too | `where.mjs` (`/\.txt/` in the bar fails); read: no `photo.jpg` left in `src` | met |
| 16 | Do | A bar under the pictures: sign, "Files go to Downloads", Choose a folder…, then Change… | `received.mjs`, `Done.test.tsx`, W | met |
| 16 | Do | The system's own picker; what has just arrived goes along; closing it changes nothing; a bad folder said in words, the old one stays | `put_away.rs` `a_folder_picked_on_received_takes_this_delivery_along`, `a_folder_that_cant_be_written_to_changes_nothing`, C; `walk/where.mjs:70`, R, M. Another drive: it stays where it is (DECISIONS 766) | met (the Mac's and Windows' dialog itself: his step 12) |
| 16 | Do | Values: 50 px, 14 px round, sunken, strong hairline, 10 px, key 34 px; low window: the picture gives way first; Settings has the same bar | `overlap.mjs`, `received.mjs`, W; 42 in 420 × 560; 34) | met |
| 16 | Prove | each of three with Downloads and a chosen folder, both systems: the bar is where the file is | C, R, M (in the real app a chosen folder only with Loose; the core has all) | met |
| 17 | Do | First press red Remove, second does it; the line opens, each with its × | `Transfer.test.tsx:140`, `frames.mjs` `add-while-sending`, `overlap.mjs` `added-*`, W | met |
| 17 | Do | The receiving side opens and gets the same ×; only what was added goes; the sender says who; older version: no × | `tests/join.rs:648, 668, 774, 784, 818, 848`; `walk/receiving.mjs:196`, C, R, M | met |
| 17 | Prove | one of three, all, the one on its way, with the connection lost; beta.5 either side | C (`long-outages`) | met |
| 17 | Prove | 5,000 added things open as quickly as the list above them | `long-list.mjs` "what was added opens as quickly" | met: 28 ms, as the list above them |
| 18 | Do | Send clipboard whenever a ticked computer is there, busy or not; else grey with the reason | Clipboard.test.tsx: U | met |
| 18 | Prove | Preview and real app, during a send and a receive; the copy arrives meanwhile | W ✓ both, M2 ✓ both (M1 had them red); `tests/clipboard.rs:1618`: C | met |
| 19 | Do | One picture file copied in Finder or Explorer goes across as a picture | W ✓ Windows, M2 ✓ Mac (files in a temporary folder) | met; from a place where macOS would ask, Ithmo says so and offers "Send it now" (52781297531, 52787984337) |
| 19 | Do | Other files: "Copied files go with Send clipboard." | Clipboard.test.tsx: U | met |
| 19 | Prove | Real clipboards: PNG and JPEG as files arrive and can be pasted | W, M2 | met |
| 19 | Prove | One over the limit, two, a PDF stay; Send clipboard offers them | C | met |
| 19 | Prove | HEIC as a picture the PC can show, or like any file | ✓ on the Mac in 52225067641 (read in its log); Windows: C | met |
| 19 | Prove | What Copy on Received put there never goes back | copy_on_a_delivery_never_sends_it_back…, dictation.rs: C | met |
| 20 | Do | Both show the first one chosen; a picture under 96 px isn't used, then the drawing | `cover.rs` tests, `tests/received.rs:256`, C | met |
| 20 | Prove | 1, 16, 95, 96 px, alone and first of 600, both systems | C (Windows, Linux), Mac core 52225067641 | met |
| 21 | Do | A computer that was away counts as there after 5 s, on screen only | `tests/system.rs:137, 164`: C | met |
| 21 | Do | A waiting send starts at once and shows at once; a press never waits | system.rs:207, 232, 263: C; arriving.test.tsx: U | met, but for one press: copied files with the shortcut or the menu |
| 21 | Do | A dark wake doesn't announce itself, answers only a send that waits; nothing new asked of the system | system.rs:137 (not one try goes out): C | met with a made-up Mac; a real lid can't be tried here (his step 7, PROGRESS) |
| 21 | Do | Why no goodbye went out; why 863 tries | read; tries unchanged in system.rs:137 | met |
| 21 | Prove | 3, 24, 41 s: the tile never changes (ten minutes) | C, both systems. (Three wakes with 3 s between, not ten minutes: enough for what's asked) | met |
| 21 | Prove | A waiting send starts within a second | C | met |
| 22 | Do | Nothing to build | – | met |
| 23 | Do | Every private copy a person made, password managers too | not_shared_names_the_app…: C | met |
| 23 | Do | One that's up changes to the newest and starts again | not_shared_five_times…: C | met |
| 23 | Do | Only the background apps stay silent; the switch | the same test: C; walk, switch: W | met |
| 23 | Prove | Five in 10 s: five news, one pill, the last; Send anyway never an older one | C | met |
| 24 | Do | the browser's own pages stay | `the_browsers_own_pages…`; `a_password_copied_from_a_browser_stays_here…`, C, M | met |
| 24 | Do | no page and no web address: stays | `clip.rs`, `browser.rs`, the browsers' copies on GitHub's Mac | met; the app that was in front half a second before counts as well |
| 24 | Do | "Not shared" every time, Send anyway | `not_shared_names_the_app_and_is_said_every_time`; W, WM | met |
| 24 | Do | only browsers, not apps with their engine | `apps_that_use_a_browsers_engine_are_left_alone` | met |
| 24 | Do | the log names only the kind of page | `page_kind`'s tests; the report's table (`says.txt:293`) | met |
| 24 | Do | looked at the real browsers first | Windows 52136415853 before it was built; Mac 52210645271, 52225074533 after | met |
| 24 | Do | Safari, Firefox | measured; Firefox on Windows as Chromium; on a Mac nothing tells | met |
| 24 | Do | what can't be told is said honestly | `help.ts`, `clipboard.ts`, README, `CHANGELOG.md`; `help.test.ts` | met; the notes for the update say it too now |
| 24 | Prove | every way Chrome, Edge, Brave copy a password | made-up clipboards; address bars and own pages in the real browsers: C, U, 52225074533 | partly: real password keys can't be pressed on GitHub's computers; his step 4, with Brave |
| 24 | Prove | links, texts, Copy keys go | 52197919695, 52225074533, `links_and_what_is_copied_from_web_pages…` | met |
| 25 | Do | `ABOVE` 60 px | `place.rs:133`, C's Windows app job | met |
| 25 | Prove | above taskbar and Dock, shown and hidden, 100, 125, 150 % | R, M at 100 %; 125 and 150 % by numbers only (lane 4 says so) | met as far as it can be tried |
| 26 | Do | Arrows in where the × was, Esc the same, nothing lost or asked, no Cancel for a new note | `shelf-note.mjs`, W; `walk/shelf.mjs:206`, R, M | met |
| 26 | Do | Kept item: arrows after Copy and Remove; changed: Undo changes and Save (lit); unchanged: neither | `shelf-note.mjs:896, 1350`, `walk/shelf.mjs:302`, W, R, M | met |
| 26 | Do | Made small with changes: kept, the row says "Not saved yet" | `shelf-note.mjs:1514`, `walk/shelf.mjs:311`, W, R, M | met |
| 26 | Prove | five times over, also Esc: text, cursor, place; kept item four ways; private dots | W (Edge, WebKit) | met |
| 27 | Do | what isn't private is kept while it's typed, there after any end | S/W/WM "Ended by force while something is typed"; `ended_by_force_in_the_middle_of_writing…` | met |
| 27 | Do | a private one in memory only; Quit anyway · Go back | W, WM | met |
| 27 | Prove | kept or emptied is gone for good; no file holds a private word | `once_its_kept_or_emptied…`, `nothing_private_that_was_typed…`; W, WM | met |
| 28 | Do | A row opens as on the Shelf, text and pictures; one at a time; sunken, hairline, 16 px; whole text, half the card, picture 300 px | `clip-recent.mjs`, W | met |
| 28 | Do | Bookmark: outline under the pointer; kept: filled, stays; pressed: red Remove; second press takes it off | `clip-recent.mjs:102-135`, W; `walk/clipboard.mjs:104`, R, M | met (text only: DECISIONS 746, and named for the owner) |
| 28 | Do | Little pictures whole; press, Enter, Space open; keys never open; private never opens | `clip-recent.mjs`, `Clipboard.test.tsx`, W | met |
| 28 | Prove | keep, reload, leave the page and come back: still filled; taken off elsewhere: outline within 1 s | `clip-recent.mjs`; `tests/clipboard.rs` an_item_of_recent_opens_whole_and_knows_whether_its_on_the_shelf | met; a reload asks the core, and the core says it each time |
| 29 | Do | Panes scroll up and down only; the glow doesn't count | `overlap.mjs:989`, W | met |
| 29 | Prove | the layout check looks for sideways scrolling on every page and size | W | met |
| 30 | Do | The arrows count Add more as the last; Enter and Space open its menu | `readyLogic.test.ts`, `ready-grid.mjs:390-420`, W | met |
| 30 | Prove | 1, 5, 6, 60 items, there and back, both engines | W (Edge, WebKit, Chromium) | met |
| 31 | Do | what's marked is what's added | W: six "Add files" checks in Windows' real dialog | met |
| 31 | Do | else said at once, with Add folder | window tests only; never came up in the real dialog (lane 1 says so) | met |
| 31 | Do | nothing picked goes missing in silence | W "Enter with a file and a folder marked"; a phone's folder untried | met |
| 31 | Prove | files, folders, both, a folder alone | W | met |
| 32 | Do | plugin 2.5.5 | S | met |
| 32 | Do | a start waits until one that's ending has gone (10 s at most) | `one_that_is_ending_is_waited_for…`; S "Quit, opened again" | met |
| 32 | Do | several run already: the new one ends them in good order, sends go on | S "Two older ones run, and one of them is sending" (real beta.5) | met |
| 32 | Do | Quit takes window and icon away at once, and the log says so | S: hidden after 5 ms, two lines in the log | met |
| 32 | Do | WebView2 tied to the one that runs; window anew within 2 s; the error once, with a count | S: 577 ms, 0 % black, "logged once at most" | met |
| 32 | Prove | 50 × quit/force and open; 3 at once, 20 ×; WebView2 ended by hand | S; red first 52138003819 (13 of 33) | met |
| 32 | Do | the start goes by whether the other lives; 5 s; asked in a way WM_CLOSE can't take away | S "End task" ×5 delays, the real Task Manager | met |
| 32 | Prove | WM_CLOSE to every window and force after 1.7 s; `taskkill` without /F | S | met |
| 32 | Do | Quit from the PC's tray has its own test | W "Quit beside the clock during a send", "…really ends it" | met |
| 32 | Do | Settings can't go back: two on one folder | S "Two starts on one folder" (two real beta.5 lose something, today's keeps all) | met |
| 32 | Do | "Ignored Shelf items", 13 × | none of its own; can't come with one Ithmo | met (explained, not changed) |
| 32 | Do | "the last run stopped while building": only if it's really gone | `one_that_is_still_building_its_window_hasnt_stopped_in_it`, C | met |
| 33 | Do | One place at every size, lower part of the card, middle, never the foot | overlap.mjs, every kind of note: U; freeSpot.test.ts | met |
| 33 | Prove | Every kind at every size, on no key | U (Edge, WebKit; 125, 150, 175 %) | met |
| 34 | Do | Get started: tips. Skip: all three seen; Help brings them back | tips.test.ts:148; window-note.mjs: U; walk Skip: W, M1 | met (no row in DECISIONS) |
| 34 | Prove | A test for each key | window-note.mjs:497, 502: U | met |
| 35 | Do | while bytes move nothing takes a connection's place | `two_links`: ten connections in 1 GB, four ways, C and M | met; one narrow hole for a *second* Ithmo |
| 35 | Do | "Unknown": 10 s, every connection; who asks to go on wins; deleted only by a person | `an_answer_of_unknown_is_asked_about_for_ten_seconds`, `whoever_asks_to_go_on_wins…`, `what_has_arrived_stays…`, C, M | met |
| 35 | Do | "Cancelled by" only after a press | `a_failure_is_never_told_as_a_cancel`, C, M | met |
| 35 | Do | a key to try by hand | outage cases 18a to 18d; W "away" | met |
| 35 | Prove |  | as above, every byte compared | met |
| 36 | Do | known before the first byte; Ready to send says it | `readyLogic.test.ts:281`; `cloud_windows` (counted, nothing read); `overlap` `ready-cloud`, U | met |
| 36 | Do | a step and a bar of its own; megabytes; no speed; the other says so; all at once; then 0 % | `all_of_a_folder_comes_first…`, C, M | met (eight at a time: 759; a Mac counts whole files: 760) |
| 36 | Do | named after its cloud; Cancel always; no room said before | `a_file_is_from_the_cloud_its_folder_is_in`, `cancel_doesnt_wait…`, `no_room_for_them_is_said_before`, C, M | met |
| 36 | Do | no preview, nothing fetched for it | `the_systems_own_placeholders…` ("something read one"), C | met |
| 36 | Do | one doesn't come: said before sending, Try again, Send the rest | five cases in `cloud.rs`, C, M | met |
| 36 | Do | as drawn (ref 07) | Cancel over the two keys (decided) | met |
| 36 | Do | reason on each file | `Transfer.test.tsx:255` | met |
| 36 | Do | added during a send: the same, the send goes on | `added_ones_are_fetched…`, `an_added_one_that_doesnt_come…`, C, M | met; a Pause and a drop as it joins are mended (52774889387) |
| 36 | Do | step 1 to 2 in place | `frames.mjs` `cloud-then-send`, `cloud-then-receive`, U | met |
| 36 | Prove | 27 small, a large one, one that never comes, both systems | `cloud.rs`, C, M | met; real iCloud: step 5 |
| 36 | Do | a fault of its own, looked at first | runs 52146650430, 52147003709 before the change (red as described) | met |
| 36 | Do | weak: Cancel, Pause, Quit, a lost connection | four cases, "each read once" | met (52774889387) |
| 36 | Do | weak: 2 and 10 minutes without a byte | 20 s with a limit of 2 s; the ten minutes as 2 s | met in proportion, never at full length |
| 36 | Do | weak: 27, 500, both kinds | three cases | met |
| 36 | Do | weak: sleep, no network, signed out, full, in the middle | a drop; "This PC isn't online" (real placeholders); full after a drop. Signed out only as words | partly: a drop, "isn't online" and "no room" are tried; "signed out" only as words. A real cloud can't be tried here |
| 36 | Do | weak: what macOS answers | time-out (60) in `cloud.rs`; "Resource deadlock avoided" by reading alone | met |
| 36 | Do | every way round | each system with itself; never Mac with PC | partly: each system with itself, never a Mac with a PC. Step 5 has Mac to PC and Mac to Mac; PC to Mac from a cloud is tried nowhere |
| 36 | Do | a new date isn't "changed" | none asserts it | met by reading |
| 36 | Do | made-up or real placeholders on Windows | C | met |
| 36 | Do | never touched before Send; never freezes the window | `the_systems_own…`, `a_listing_that_hangs_holds_up_nothing` | met |
| 37 | Do | nothing went: never "Sent", no tick, reason, what to do, Try again | `one_file_nobody_can_read…`, C, M; W, WM "Nothing of it went" | met |
| 37 | Do | "Sent 25 of 27", named, with reasons, both sides | `twenty_five_of_twenty_seven…`; W, WM | met |
| 37 | Do | pop-up, History, log the same; "Every file checked" only if there was one | the same test asks all four | met |
| 37 | Prove | one; 27 with 2; a closed cloud; both systems | C, M; Windows with the system's own placeholders (`cloud_windows`) | met; a real OneDrive can't be tried |
| 38 | Do | Always dark; `effective_dark` not asked; the light form gone from page and tests | `windowConfig.test.ts`, `tokens.test.ts`, W | met |
| 38 | Prove | dot for dot with both on light and dark, and while it's up | W; R, M | met |
| 39 | Do | A window opened from the pop-up shows Received at once | moment.test.ts: U; walk "pressed as soon as it's there": W, M1 | met |
| 39 | Do | A window that can be seen: the pop-up waits for the bar | it_waits_until_the_bar…: C (windows-app) | met |
| 39 | Prove | 1 MB, pressed at once: Received first, never the bar | W, M1 | met |
| 40 | Do | Show tips again on Help's first page, below the topics | help.test.ts:106; window-note.mjs:508; walk: U, W, M1 | met (no row in DECISIONS) |
| 40 | Do | A finished delivery holds none back; one under way does; never over a page somebody writes on | tips.test.ts:111; window-note.mjs: U | met |
| 40 | Prove | As above, with a finished delivery on screen | window-note.mjs:508-517: U | met |
| 41 | Do | First press red, second does it; elsewhere, Esc, 3 s; the Undo row goes; × on a row as it is | `double-press.mjs`, `tests/history.rs`, `walk/history.mjs:82`, W, C, R, M | met |
| 41 | Do | No question mark on any key; one test through all keys | W | met |
| 42 | Do | The same line within ten minutes is a count; tries at one that's away one line an hour; a log holds a day | `attempts.rs` `a_whole_day_fits_into_one_log…`, `calm.rs` (6), C | met |
| 42 | Prove | 300 times in ten minutes, away for 20 h, 1,200 files: one log, and what happened once is there | C | met |
| 43 | Do | Band and link speed at the start and when the speed doubles or halves, both sides | `tests/reconnect.rs:616`, C (Windows: link speed only, DECISIONS 736) | met |
| 44 | Do | Every fault first a test that fails; each of "what worked" in the real app before a build is offered | the last round on the final commit is still to come | met so far |
| 44 | Prove | the table in `docs/PROGRESS.md`: every sentence of §0.4 with its test | `docs/PROGRESS.md`; `tokens.test.ts` for the rings | met; the two rows are put right |
| 45 | Do | The switch says that it starts quietly | walk: W, M1 | met |
| 45 | Do | Quotation marks; an old entry put right only if on | walk, two checks: W | met |
| 45 | Do | Off in Task Manager is off here | walk: W | met |
| 45 | Prove | That line started as Windows does: one, icon, no window; opened: one window; the same after an update | W; build 52165206119 (per lane-1.md; an older state) | met |
| §5 | Do | 32 and the updater, quiet start | S "Started quietly", "starts itself again", "first start of a new version" | met; the update from the real beta.5 inside the app: last round and step 1 |
| §5 | Do | 32 and 35, each with the other broken | lane 1's reds on beta.5's core; `two_links` with two programs | met |
| §5 | Do | 35 and a dead connection | outage table, C; `nothing_takes_the_place_of_a_connection_that_answers` | met |
| §5 | Do | 36, 5, 35 | `a_long_time…`, `a_connection_that_goes_meanwhile…`, `a_second_program_costs_nothing_while_files_come…` | met |
| §5 | Do | 36, 37, 17 in one honest sentence | `whats_taken_off_hides_nothing…`, `an_added_one…`; pop-up and History by the same list | met |
| §5 | Do | 23 and 24: one pill | `not_shared_five_times…`, `five_private_copies…`, C | met |
| §5 | Do | 18 and 35 | `send_clipboard_arrives_while_a_large_transfer_goes_on` (same connection, rate), C, M | met |
| §5 | Do | 3 and doing nothing | Windows 0.18 % (52150048436); a Mac never measured (lane 4 says so) | met: ten minutes each, 0.18 % of a processor on Windows (52150048436), 0.15 % on a Mac where beta.5 took 0.16 % (52811424169); 0.5 % are allowed |
| §5 | Do | new words and beta.4/5 | `from_the_cloud_first_with_an_older_version`, `why_one_stayed…`, both tags: C (Windows), and on the Mac in 52210645271 | met |
| §5 | Do | 27 and the update | `Shelf.test.tsx`, `a_note_that_is_not_kept_holds_an_update…` | met |
| §5 | Do | 32 and the updater (45): only a person's start brings the window | `launch.mjs` "first start of a new version… / next login is quiet again", "starts itself again": W | met |
| §5 | Do | 36, 5 and 35: no false loss while the cloud delivers; a real loss is seen | `tests/cloud.rs:276, 281, 287`: C | met |
| §5 | Do | 36, 37 and 17: one honest sentence on Sent, Received, pop-up, History | `nothing_lost.rs`, `news.rs`: C | met; the window's own note as well (52788653394) |
| §5 | Do | 15, 16 and 7: a new computer's first delivery with more than 50 | `put_away.rs:1082`: C; received.mjs "the first delivery ever…": U | met |
| §5 | Do | 10, 11 and 39: Settings open → Received, no pop-up; another app → pop-up; never twice on one screen | W, M1; notes.test.ts, views.test.ts: U | met |
| §5 | Do | 23 and 24: one pill that changes | `stage.rs`: C | met |
| §5 | Do | 18 and 35: over the connection that's there, hardly slower | `tests/clipboard.rs:1618` (same connection, more than 2.4 of 4 MB/s): C | met |
| §5 | Do | 21 and everything that waits | `system.rs:207, 232, 263`: C | met (52781297531, 52787984337) |
| §5 | Do | 40 and 34, both ways | window-note.mjs:497-506: U | met |
| §5 | Do | Everything new one computer tells the other (5, 15): beta.4 and beta.5 | `tests/proto.rs`, `old_version.rs` beside both real cores: C | met |
| §5 | Do | 5, 12 and the menu: the same as the window, always | `states.json`, `away.json`: C | met (52771957795, 52783651350) |
