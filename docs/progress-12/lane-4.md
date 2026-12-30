# Lane 4: Clipboard and pop-up

Branch `mission-12-clipboard`. Brief and plan: see `docs/PLAN-12.md`.

## Items

| Item | State | Cause (file and line) | Proof (test, run, what it was tried on) |
|---|---|---|---|
| 24 passwords from browsers | built; the real browsers on GitHub's Windows and Mac agree, with what can't be told on a Mac (point 15) | `clip.rs` `gate` knew two things only: a private mark, and a list of password apps. Edge marks nothing on its page with the passwords, and Chrome nothing in its own window | see below |
| 38 the pop-up always dark | built; the checks and the walk hold it now | `popup/mod.rs` asked `effective_dark` and the page asked the computer; both are gone, and its colours stand once in `tokens.css` | `windowConfig.test.ts`, `tokens.test.ts`; `scripts/popup.mjs` "always dark: the same picture, dot for dot" (light and dark computer, and a change while it's up); `walk/popup.mjs` with Ithmo light and dark |
| 25 60 px above | built | `popup/place.rs` `ABOVE` was 48 | `place.rs` test; `walk/popup.mjs` measures it on the real desktops, with the taskbar and the Dock shown and hidden. 125 and 150 %: the number is in logical pixels, the walk runs at 100 % |
| 3 an old copy goes again by itself | built | proved: `node/clip.rs` `next_look` looked only once a second after two quiet minutes. The dictated words, private and there for half a second, came and went between two looks; what was there before them came back, counted as a new copy, and went out again. The second way, the PC's log of 26 December (three times): Copy on Received puts a file there with its picture beside it, a dictation app puts back only the picture, and `node/before.rs` compared the whole copy | `tests/dictation.rs`: `an_old_copy_never_goes_again_because_somebody_dictates_after_three_quiet_minutes`, `a_picture_that_arrived_and_was_copied_never_goes_back_by_dictating`, `dictated_words_that_stay_a_little_longer_arent_said_either` (all failed first: on this Mac at 18:24, the last one in run 52150776853); on GitHub's Windows `real_clipboard_tells_of_every_copy`, `real_clipboard_a_picture_put_back_without_its_file_is_the_same_one` |
| 23 "Not shared" every time | built | `clip.rs` `NotSharedGate`: once a minute per app, once ever for a password manager | red first, with 19's and 11's (run 52148688634, Linux: 8 fail, each for want of its code); `tests/clipboard.rs` `not_shared_names_the_app_and_is_said_every_time`, `five_private_copies_in_ten_seconds_are_said_five_times`; `popup/stage.rs` `not_shared_five_times_is_one_pop_up_that_changes_to_the_newest_copy` |
| 11 say when a send or a delivery is complete | built, and joined with lane 3's list of what didn't go (`Part`, `NothingSent`) | `news.rs` had no "Sent"; `popup/mod.rs` `place_for` let the window come *instead of* the pop-up | `news.rs` (the table), `tests/news.rs` `a_send_thats_complete_is_said_once_too`, `a_send_to_several_computers_is_said_once_when_the_last_one_has_it`, `a_send_that_left_some_behind_says_how_much_went`, `a_send_of_nothing_is_never_called_sent`; `popup/mod.rs` tests; `walk/popup.mjs` |
| 39 "arrived" while the bar still moves | built | the pop-up came when the file was saved, and the window showed its bar for two seconds more (`moment.ts`) | `moment.test.ts` "once somebody has been told…"; `popup/mod.rs` `it_waits_until_the_bar_in_a_window_that_can_be_seen_is_full`; `walk/popup.mjs` |
| 18 Send clipboard stays | built | `Clipboard.tsx` hid it when `targets()` was empty, and that leaves out every computer that's busy | `Clipboard.test.tsx`; `tests/clipboard.rs` `send_clipboard_arrives_while_a_large_transfer_goes_on` (both ways); `walk/clipboard.mjs` |
| 19 a picture copied in Finder or Explorer | built | by design until now: files never went by themselves (`node/clip.rs`) | `tests/clipboard.rs` `one_picture_file_goes_as_a_picture_and_other_files_wait_for_send_clipboard`, `clip.rs` `a_picture_file_is_the_picture_up_to_the_limit`, `tests/dictation.rs`; `walk/clipboard.mjs` on the real clipboards |
| 28 Recent opens and says what's kept | built | `ClipRecent` drew one cut line, and a row didn't know whether it's on the Shelf | `scripts/clip-recent.mjs` (Edge and WebKit, in `ui.yml`), `Clipboard.test.tsx`, `tests/clipboard.rs` `an_item_of_recent_opens_whole_and_knows_whether_its_on_the_shelf`, open rows in `overlap.mjs`, `walk/clipboard.mjs` |
| 29 no page moves sideways | built | `.paneBody` had `overflow: auto` both ways, and the glow under the lit key is wider than the page | `overlap.mjs` moves every scrolling area sideways, on every page at every size, and found one more (the Report sheet, 2 px): red on the page as it was (17 px at 420, 22 px at 552, as the brief has it), green now |

**The walk through the real app on GitHub's Windows** (run 52165857848: welcome, looking, pairing, tips, receiving, clipboard, popup): 103 checks passed, none needs a look.
On screen after what it's about: "wants to send" 0.09 to 0.14 s, "arrived" with the window closed 0.10 and 0.12 s, with the window behind another program 2.1 to 2.3 s (its bar fills first), "sent" 2.2 s,
"Not shared" 1.5 s. Linux: 53 passed. **What doing nothing costs** on Windows (run 52150048436): 0.18 % of the processor, before it 0.2 %; budget 0.5 %.

**What the walk found and no other test had:** the pop-up vanished 0.16 s after it came when the window came forward behind it; the window didn't know which transfer had been told of
(its id went out as a number); "Not shared" took the place of the answer to Send clipboard; a row of Recent looked like a key and was none.

### 24, in detail
- **What the real browsers do** (GitHub's Windows, `browser-markers`, runs 52136415853 and 52141025046): Edge and Chrome say the page for all
  seven ways of copying from one (a selection, a field, four kinds of Copy key, one in a frame), also InPrivate. Their own pages with the passwords
  say `edge:` and `chrome:`, words from the address bar say nothing, and a link from there goes. Firefox does the same under another name
  (`text/x-moz-url-priv`), and says nothing on `about:logins`; it says no page for "Copy image" either, so there the rule is narrower: a picture without words goes.
- **What GitHub's computers don't open:** the key that copies a saved password on Edge's, Chrome's and Firefox's own page (the browser asks for the computer's
  password first), and the small window under the toolbar key. Those are the same clipboards made up: `real_clipboard` on Windows, a pasteboard of the test's own on
  a Mac (`a_password_from_a_browser_is_told_by_what_is_beside_it`), and two cores with each of them (`tests/clipboard.rs`). The browsers themselves stay the owner's step 4.
- **The rule**, in one function: `held_back` in `crates/portal-sys/src/clipboard/browser.rs` (which app, what's beside the copy, which text: private or not, and the words for the log).
- **Two leaks found on the way:** a password without a mark that a dictation app puts back, or that comes out of Windows' clipboard history,
  is a plain text from another app by then. `node/before.rs` remembers the last 32 that were held back, by their fingerprints.
- **On a Mac** (`look-mac` in `mac.yml`, run 52210645271): Chrome and Edge as on Windows, but private windows mark nothing there. Firefox and Safari say no page for anything, so a password from them goes like any other text.
- **What can't be told:** a password on a web page; on a Mac, one from Firefox or Safari. (One from Chrome's own window, with another app in front
  within half a second, was a third: point 4.4 below. macOS tells which app comes to the front, and still nothing is asked about the desktop, DECISIONS 657.)

### Line by line against the brief: what isn't proved the way it's worded there
| Item | *Prove* of the brief | How far it is |
|---|---|---|
| 24 | every way Chrome, Edge and Brave offer to copy a password, on both systems | the pages and the address bar in the real browsers on Windows; the password keys themselves with the same clipboard made up (a browser asks for the computer's password first, Brave isn't there); the real browsers on a Mac too, but for what Firefox and Safari never say (point 15); the rest is the owner's step 4 |
| 3 | a private copy of 0.4 s after three quiet minutes; the budget for doing nothing (§5) | the first in two cores, on both kinds of clipboard; the budget on Windows by `e2e/idle.mjs`, **on a Mac not measured yet** |
| 11 | one pop-up for a send to three computers, in the walk | three computers in `tests/news.rs`; the walk has two others, so there it's "To Studio and Attic" |
| 11 | with Ithmo in front none, pop-ups off none, both ways, two computers | the walk on Windows; two computers in `several.mjs` (its first run named them the other way round: mended, runs again with the whole walk) |
| 25 | 60 px at 100, 125 and 150 % | on real Windows at 100 % (GitHub's computers have no other scale); 125 and 150 % by the numbers, `popup/place.rs` |
| 28 | the bookmark, Copy and × never open a row | there's no × on these rows; bookmark and Copy are tried |
| 19 | a HEIC, one over the limit, two pictures and a PDF, on real clipboards | PNG and JPEG on real clipboards, both ways round; the others in two cores (a HEIC on a Mac only: Windows treats it as a file) |
| 38, 25, 11, 39, 23 | on both systems | both by the walk (Mac: 52210645271) |

### The independent review (14 points), and what became of each
| Point | Was it right | What there is now | Test, red first in run 52163358085 where it says so |
|---|---|---|---|
| 1 a password from before Ithmo looked (Mac) | yes | such words, with no page, no Mac's own writing and no web address beside them, may be a password: not in Recent, Send clipboard asks | `a_copy_from_before_ithmo_looked_may_be_a_password_on_a_mac` (red first; after a dictation as well: red first, run 52166757622), `windows_knows_the_app_of_a_copy_from_before_ithmo_looked` |
| 2 pages of extensions | yes | `chrome-extension:`, `moz-extension:`, `chrome-untrusted:`, `devtools:` stay, whoever is in front; the browsers' PDF viewer is an ordinary page | `browser.rs` |
| 3 more browsers | yes, as far as it can be looked up | Windows: Thorium, LibreWolf, Waterfox, Floorp, Zen (their build files and installers). Mac: ChatGPT Atlas, Yandex, Whale (their entries in Homebrew's list) | `browser.rs` |
| 4 Copy on Received sends the picture back | yes | the files' fingerprint is noted before they're written | `copy_on_a_delivery_never_sends_it_back_however_long_the_clipboard_takes` (red first) |
| 5 a private copy put back as plain text by a tool that drops the marks | can't be known | nothing to build: Ithmo doesn't read what an app marked as private, so it can't recognise it either. Help says "passwords Ithmo can tell" | |
| 6 quick private copies are never said | yes | the newest one is said, also over another private one; only one from no app that's known is taken for something put back | `quick_private_copies_are_said_too_and_send_anyway_means_the_newest` (red first) |
| 7 `vscode-file:` with Chrome in front | yes | kinds of page that no browser has aren't a browser's on a Mac; Windows knows the app | `browser.rs` |
| 8 never tried in real browsers | yes | a PDF's words, "Copy email address", "Copy text from image" in `browser-markers.mjs` | see "Browsers" below |
| 9 a real repeat copy is swallowed | yes | changes within 60 ms are one copy (Windows); on a Mac an app that counts two for each copy isn't sent once more (second look, point 1: nothing tells that from a dictation there) | `copied_once_more_in_an_app_that_changes_the_clipboard_twice_goes_again` (red first) |
| 10 a send to three is said in parts | yes, for the busy one | it waits for a computer that was busy, unless that one has gone away | `a_send_to_several_is_said_once_also_when_one_of_them_was_busy` (red first, run 52165830724) |
| 11 only one of several bars is over | yes | the window hears of each | `a_send_to_three_is_over_for_each_of_the_three_bars`, `moment.test.ts` |
| 12 WebKit moves the page sideways | yes | the strip under the key clips its light, on three pages; in a wide window all of the light is there | `overlap.mjs` in WebKit |
| 13 a row opens with 8 MB of text | yes | the first 64 KB, and "This is the beginning. Copy gives all of it." | `an_item_of_recent_opens_whole…`, `clip-recent.mjs` |
| 14 Enter does nothing while words are marked | yes | it does | `clip-recent.mjs` |
| macOS asks whether Ithmo may read a folder | right, by Apple's documents; not tried here | see "Needs the owner" | `a_picture_where_a_mac_would_ask_first_isnt_read_by_itself` |

**Browsers** (GitHub's Windows: Firefox, Edge and Chrome, normal and private windows; run 52197919695)
- **71 of 79 ways tried, none goes or stays where it shouldn't, and none is left that should have been tried.** Among them all ten that were missing: "Copy image" in Edge and Chrome, "Copy email address" everywhere, words from a PDF in Edge (it says its viewer's page, `pdf:`). Words typed in the address bar are held back 18 times of 18.
- **"Copy email address"**: Edge and Chrome say the page, so it goes; from a private window as well, because they mark nothing there. That can't be told. Firefox says no page: it stays, as "It may be a password from Firefox", and one press sends it. (An address isn't let through: a password can look like one.)
- 8 can't be tried there: a browser's own "Copy password" (it asks for the computer's password), `about:mozilla` in Playwright's Firefox, "Copy text from image" (the browser fetches that part first).
- What stood in the way was the check's own: the window's edges, which nobody sees, moved its right click by 8 pixels; a click on what the address bar suggests began a search (Chrome); "select all" marks nothing in Edge's PDF viewer.

### The second look (six points), and what became of each
All red first in run 52175238166 (Linux), each for its own fault; green: runs 52175589997 (Linux) and 52175593035 (Windows), the new ones five times each on both in 52177354508 and 52177357159, and all of it again with point 7 in 52196924067 (Linux: lib 335, clipboard 51, dictation 15, news 11) and 52196927215 (Windows: the same)
| Point | Was it right | What there is now | Test |
|---|---|---|---|
| 1 point 9's repair lets item 3 back in on a Mac | yes: the old copy went on the first dictation | a Mac: only one single change is a new copy of the same thing. An app that counts two for each copy isn't sent once more. Windows keeps its 60 ms | `a_copy_that_took_two_changes_never_goes_again_because_somebody_dictates` |
| 2 "Not shared" while dictating over a password | yes: it named the app that somebody dictated into | that app is never taken for the one that made a copy; only one that's sure is (its mark says so, one copy right after the other in it, or it stayed and was said) | `dictating_over_a_password_never_says_not_shared` |
| 3 four browsers' names for their own pages | yes | `comet:`, `whale:`, `atlas:`, `browser:`, and `thorium:` as a guess; the comment says what each of `BROWSERS` writes | `the_browsers_own_pages_count_as_private_whatever_was_copied_there` |
| 4 Firefox's address bar | no, it was the check: the log says "page none", not "https:", and without a page only a web address goes. The words hadn't been there yet, and it copied something else. It reads back what it copied now and says so: 12 of 12 held back in Firefox, and twice it had copied other words first (run 52175740540) | nothing in Ithmo; "Browsers" below for the ten copies | `browser-markers.mjs` |
| 5 a picture on the Desktop waits after every start | yes | the places are kept in `places.json` for one version of Ithmo; a new version asks by Send clipboard again. Downloads (or wherever things arrive) opens with the first thing that arrives, **if the folder may be read** (below) | `pictures_on_the_desktop_go_by_themselves_once_that_was_opened_also_after_a_restart`, `a_picture_where_a_mac_would_ask_first_isnt_read_by_itself` |
| 6 "maybe a password" until Ithmo closes | yes | a new copy of the same words is judged by itself; a dictation that puts them back isn't one | `words_from_before_ithmo_looked_are_judged_anew_when_somebody_copies_them_again` |

**5, one thing isn't as it was decided, for a reason.** "Open as soon as Ithmo itself has saved something there and could read it" would have brought up macOS's question because
of a copy in Finder: an app may always read what it created itself, asked or not (Apple, WWDC 2019, session 701: "So long as your app is accessing files it created or which the user
selected, no consent prompts are necessary"). So its own file proves nothing. The folder is asked instead, in the way that never brings up a question (the same talk: "apps can test whether
a given file is readable or writable without triggering consent prompts"): `access` on the folder, `portal_sys::fs::may_read`. **Not tried on a real Mac yet**: nothing here or on GitHub has shown what it answers
before and after somebody has allowed it. Says it no although it's allowed, one press on Send clipboard opens the place, as on the Desktop.

### What the first Mac run and the full walk found (points 7 to 12)
| Point | Whose fault | What there is now | Proof |
|---|---|---|---|
| 7 ordinary copies are "maybe a password" on a Mac | **Ithmo's.** While sharing was paused, or its switch off, Ithmo didn't look at all, so every copy was "from before Ithmo looked", and plain words with nothing beside them (what any app may write) were held back. The same after turning a switch on | on a Mac the change number is watched during a pause too, and which app is in front when it changes; nothing is read. A copy from Chrome's own window still asks. Where nobody knows, the note says "Ithmo didn't see where it was copied." and not "in the browser" | `send_clipboard_sends_what_an_ordinary_app_copied_while_sharing_was_off_on_a_mac` (red first: run 52179593342; green: 52196924067); on the real Mac "Send clipboard sends it once, also while nothing goes by itself" green in 52210645271; the rest of it is point 13 |
| 8 pictures, "Too big…" | the same one: the check that failed left sharing paused, and everything after it failed | a check that fails turns it on again | as 7 |
| 9 the shortcut's check | the walk's: a window went while macOS counted them ("Invalid index") | they're counted anew | green in the second walk on the real Mac (52210645271) |
| 10 "51 files arrived" | the walk's: `arrives()` looked for them loose | it looks in their folder, too | both green in the walk on Windows (run 52199445523) |
| 10 the page after the pop-up was pressed | **Ithmo's.** A Mac draws nothing while its window is closed: the page stood at the start of its fade, and whoever opened the window saw "Send to…" go | it's there at once. (Only over a page that's kept, Settings or the Shelf left open, does it still fade: that one would lose what was typed) | `received.mjs` "a page that's turned while nobody sees the window…", red first in WebKit and Chrome, green in both, with all 126 cases of that script in Chrome; green on the real Mac in 52210645271 |
| 11 a pop-up gone after 156 ms | **Ithmo's**: "arrived" waits up to 2.2 s for the bar in the window, and nobody asked then whether the delivery was still there. In the walk the failed check before it ("51 files", dark) had put its own away, so that one's message came up during the next check, always the same one, and went with the core's next state: 156, 161 and 163 ms in three walks. Somebody meets it who puts a delivery away within two seconds and goes on in another program | what's put away in that time is never said | `stage.rs` `a_delivery_thats_put_away_before_its_bar_is_full_is_never_said` (red without its line: run 52199192639; green: 52197784441), and in the real app the walk's new check "Put away before its bar is full": without the repair a pop-up came 1.9 s after it was put away (run 52203940013), with it none (52203547107) |
| 12 "Send anyway sends that copy" | the script's: the page never began (before anything was pressed), which `overlap.mjs` and `frames.mjs` know of GitHub's Windows | it's said, and loaded once more | `window-note.mjs`, its 50 cases green in Chrome here (the reload itself has had no occasion yet) |

### The second Mac run (points 13 to 15)
| Point | Whose fault | What there is now | Proof |
|---|---|---|---|
| 13 an ordinary copy is still "maybe a password" during a send or a receive | **Ithmo's**: Send clipboard was pressed sooner than the next look (40 ms after the copy, with Ithmo in front), and that counted as "from before Ithmo looked". Nothing to do with the transfer | what's newer than the last look is half a second old at most, and belongs to the app in front | `send_clipboard_sends_what_an_ordinary_app_copied…`, "at once" (red first: run 52217599386; green: 52217848640 Linux, 52217851650 Windows); **on the real Mac not tried yet with the repair** (GitHub had no Mac free, twice: 52220786743, 52222919923) |
| 14 two pictures went across by themselves | **the walk's**: its script was over before the second file was on the clipboard. On a real Mac 24 times: 11 times the clipboard held one file, and exactly then one picture went; 13 times two, and nothing did (run 52217525363) | the script stays until both are there, and the check looks at its own copy first | the 24 copies show the cause; **the mended script hasn't run on a Mac yet** |
| 15 the browsers of a real Mac (52210645271, 69 ways) | nobody's: Chrome and Edge, normal windows, all right. Firefox and Safari say no page for anything there, and private windows of Chrome and Edge mark nothing | nothing in the rule. The check expects of each system what's really there; Help says it on a Mac ("Passwords from web pages, Safari and Firefox go."), and the README no longer promises private windows there | `help.test.ts` (3,000 letters, the limit); the check with the next `look-mac` |

**Found on the way, a commit of its own (`On a Mac a copy is read once it's all there`), and not the cause of 14:** a Mac's number goes up when an app begins to copy, and nothing says when it's done. A look in
between found words without the mark that makes them private, or the first of two files. It's read 0.1 s after it was first seen now, as on Windows, and belongs to the app in front at first sight. Red first:
`a_copy_thats_still_being_written_is_read_once_its_all_there` (52217599386). It can be taken out by itself.

### The review of the whole (30 Dec, points 4.1 to 4.10)
| Point | Was it right | What there is now | Proof |
|---|---|---|---|
| 4.1 a picture on a Mac's Desktop stays, and nothing says why | yes | "Not synced", "It's on the Desktop, where macOS asks first" (Documents, Downloads, iCloud Drive, a cloud folder, another drive each by their name), with **Send it now**: that's Send clipboard, it opens the place, and from then on they go by themselves. Each time until then; only with "Say when a copy isn't shared" on; by the file's name alone, so nothing of macOS's comes up by itself | `pictures_on_the_desktop_go_by_themselves…` (red first: run 52771815545), `a_picture_where_a_mac_would_ask_first…`; on a real Mac "A picture on the Desktop…": the note, the press, and the next one by itself (52781297531) |
| 4.2 a send that fails is silent while another page is open | yes | stopped, declined, not accepted, nothing sent, nothing arrived, and a cloud that waits for an answer are notes with Open, unless their own screen is open; seen there, they aren't said again; gone with the transfer | `popup/mod.rs` `in_front_its_a_note…`, `notes.test.ts`; in the walk on Windows "With Ithmo in front…" (run 52773278615) |
| 4.3 a delivery goes unsaid when the next begins | yes, and my own repair of point 11 had made it so | only a person's putting it away (`portal_dismiss`) takes it back. Found on the way: Copy and Show of such a pop-up didn't know any more where it was; the core remembers it for the last eight | `whats_done_is_told_until_a_person_puts_it_away`, `one_whose_place_the_next_has_taken_can_still_be_copied_and_shown` (red first: 52771815545); in the walk on Windows "The next one begins before its bar is full…" (52773278615) |
| 4.4 a password goes if somebody changes apps within half a second (Mac) | yes | macOS tells of each app that comes to the front (`NSWorkspaceDidActivateApplicationNotification`), by its id and nothing else; a password app or a browser that was in front since the last look counts, and its rule holds. No polling, nothing about windows, no new dependency. A commit of its own | `a_password_stays_however_quickly…` (red first: 52771736738), `fronts.rs`; on a real Mac "Copied in Chrome's own window, and on to Finder at once…": eight of eight stayed as Google Chrome's, Finder in front already for all eight when Ithmo read them, and the next ordinary copy went (52792393994) |
| 4.5 copied files with the shortcut don't wait for a computer that has just come | yes | `arriving` counts, as in the window | read; the core's side is item 21's |
| 4.6 three sentences | yes | "“Firefox” doesn't say where it was copied."; of a picture "A picture from Edge itself, not a web page" and "Not sent: it may be private"; "Passwords stay here when Ithmo can tell." | `noteWords.test.ts`, `browser.rs`, `news.rs` |
| 4.7 the reason is cut with a long name | yes | names give way in their middle (computers, files, apps, folders); where that isn't enough the second half-sentence goes ("It was paused for too long") | `popupLogic.test.ts`; `scripts/popup.mjs`: no line of any message is cut at its end |
| 4.8 a slice of a letter before the dots | yes | letters that never show aren't there | the same script |
| 4.9 "this PC" on the Mac's sheet | yes | the list follows the system | the sheet |
| 4.10 "Passwords marks copies as private" | yes | an app's name that begins a sentence stands in quotes, in the pop-up, the notes and Details | `news.rs`, `noteWords.test.ts` |

**Not mended, on purpose**
- 10, after a restart: sends to several computers that were still under way then are said one by one. What belongs together isn't written to the drive.
- 6: somebody copies a password in an app on a Mac, leaves it on the clipboard and dictates into the same app: "Not shared" comes once for it. Nothing on a Mac tells that from a second password copied there.
- 3, left out because their names are a guess, or another program could have them: Whale (Windows), Yandex on Windows (its program is called `browser.exe`), DuckDuckGo, Thorium on a Mac. **Firefox and what's made of it, and Safari, stay out on a Mac**: they say no page for anything there, so everything copied from them would be held back (measured on 28 December).

## Decisions (the main session numbers them in DECISIONS.md)
- 24: Firefox on Windows is told apart the same way as Chromium's browsers | it says the page for every copy from one (measured)
- 24: `blob:`, `view-source:` and a reader's view count as the web page they show; every other kind of page, extensions' too, stays | in doubt private wins; password managers' extensions copy from such a page
- 24: a copy without a page and without words (a picture the browser took itself, like Edge's Web capture) stays as well | the brief's rule to the letter; one press on Send anyway
- 24: a web address with a name and a password in it (`https://name:password@…`) stays | it is one
- 24: words that a Mac's own text system put there go, though a browser is in front half a second later | nobody who copies in Notes and goes on to Chrome is to read "It may be a password from Chrome"
- 24: what Ithmo held back itself is said as what it is: "It may be a password from Edge", never "Edge marks copies as private" | it doesn't
- 24: Help says "A password on a web page looks like any text, and goes"; for the room (3,000 letters at most) "Clipboard sync turns it on or off." went | the switch says that itself
- 38: the light colours of the pop-up are gone from `tokens.css`, not only unused | "The light form goes"
- 3: Windows says itself when the clipboard changes (`AddClipboardFormatListener`), and it's looked at 0.1 s later; once a minute it's looked at all the same | a system that forgets to say so must not stop the clipboard
- 3: a Mac has nothing that says so, so its change number is read twice a second as before | the number alone, never the contents
- 3: on a Mac a copy like the one before it is sent once more only after one single change | two changes are also a dictation nobody saw, and an old copy that goes by itself is worse than one that has to be copied once more
- 24: while sharing is paused or off a Mac's change number is still watched, and the app in front noted when it changes; nothing is read | nothing says afterwards which app a copy is from, and Send clipboard has to know
- 24: `comet:`, `whale:`, `atlas:`, `browser:` and `thorium:` count as a browser's own pages, whoever is in front | in doubt private wins
- 24: words from before Ithmo was opened stay "maybe a password" until somebody copies them again | a dictation that puts them back isn't that
- 19: the opened places are in `places.json`, for one version of Ithmo | an update can take macOS's answer back, and then the question would come from a copy in Finder
- 11: "arrived" and "sent" aren't said of what was put away while their bar filled | it came up and was gone after 0.16 s
- 39: a page that's turned while nobody sees the window doesn't fade; over a page that's kept it still does | that one would lose what was typed in it
- 23: `managers_told` is gone from the settings file; an old file with it opens as before | nothing asks for it any more
- 11: "sent" stays 5 s and has no keys; only what didn't all go stays 8 s, with Open | nothing to do about a send that's there
- 11: to several computers, one message once none of them is under way any more; it names those that have it, and a "no" is said on its own | "sent to 3 computers" when one said no would be wrong
- 11 and 37: the pop-up says "25 of 27 sent" and "25 of 27 arrived" (lane 3 had "25 of 27 files arrived"), with the first one that's missing when it's open; to several computers it's said of the one with the most missing | one form for both ways, as short as "3 photos sent"
- 11: a send that ends while Ithmo is in front with another page open (Settings, Clipboard) is a line in the window's foot, "3gb.bin sent to Desk PC", as "Clipboard sent" is; if some of it didn't go, a note with Open | a delivery brings Received from every page (10), a send doesn't take somebody away from what they're doing, and nothing said it
- 11: a send never brings the window forward, a delivery does if the switch says so | the switch is called "when something arrives"
- 39: while Ithmo's window can be seen the pop-up waits until its bar is full (2.2 s from the start at most); hidden or minimised, the window shows Received from its first moment | Ithmo doesn't ask whether another window lies over it (657)
- 18: greyed it says why, in one line that's always there; with somebody to send to the same line says "Copied files go with Send clipboard." (19) | nothing moves when a computer comes or goes
- 19: every picture the computer can read goes as a PNG, up to the clipboard's limit for pictures; a photo that's too large as one is made smaller first; a HEIC goes from a Mac, on Windows it stays a file | a Mac reads it by itself, Ithmo on Windows doesn't
- 19: Send clipboard, too, sends one picture file as the picture, not as a file (until now it asked "Send it?") | what's copied there is pasted there; as a file it goes from the Send page
- 23: a private copy counts for as long as it was there for certain, not until it's found gone (up to half a second later on a Mac) | 1.3 s of dictation would have been "Not shared"
- 19: one that's only in the cloud stays a file | copying it mustn't fetch it
- 28: pictures have no bookmark, though the drawing shows one | the Shelf keeps text only
- 28: the words "An image" stay | they are the copy's name in Details and History too

- 4.1: a picture copied where a Mac asks first says so each time until that place was opened once, and only with "Say when a copy isn't shared" on | silence looked like a fault; the switch is there for who doesn't want to hear it
- 4.1: the place is told by the file's path alone, nothing of the file is asked before the press | asking is what brings macOS's question up
- 4.3: what's done is told until a person puts it away; that the next one takes its place on the list doesn't take it back | nobody had seen the first one
- 4.4: which app came to the front since the last look is told by macOS, by the app's id; nothing is asked about windows. The last eight ids stay in memory while Ithmo runs, never in a file; only those since the last look count | DECISIONS 657 stays as it is
- 4.4: ordinary words without a mark, copied within half a second after Chrome was in front, stay as well | in doubt private wins, and one press sends them
- 4.7: in the pop-up names give way first, in their middle; then the second half of the sentence | the reason is what somebody has to read
- 4.10: an app's name that begins a sentence stands in quotes | "Passwords marks copies as private" reads like a sentence about passwords

## What the real Mac has shown (walk 52210645271, 28 Dec)
- **11, 23, 25, 38, 39:** every check of the pop-up green: "sent" and "arrived" with another program in front, none with Ithmo in front, the window coming forward, Received at once, one message for two computers, 51 files, nothing said of what was put away.
  "Wants to send" was there after 0.09 to 0.11 s, "arrived" with the window closed after 0.10 and 0.16 s.
- **7, 18, 19, 28:** the clipboard's part green but for points 13 and 14; the shortcut and the menu beside the clock too.
- **24:** the browsers, point 15.
- **Not measured there:** what doing nothing costs (`idle.mjs` with `mac`): twice a second the change number, also while sharing is paused.

## Where the branch stands (30 Dec)
- With `mission-12-all` 7f29735f in it (lane 3's repairs): the core on Linux (lib 344, clipboard 53, dictation 15, copy 8, news 11, report 26, received 11, put_away 38: run 52787984337) and on Windows (lib 343, put_away 37, the rest the same: 52787990197); the app's tests, Clippy, the real Windows clipboard and the Mac's part of `portal-sys` as types (52791662427, red only for `launch.rs`, below);
  on a real Mac the clipboard's part, 41 checks and none to look at (52792393994). Here 1,326 unit tests.
- With 7e140e8e, before lane 3's repairs: the walk's parts of this lane on Windows 106 checks and on Linux 53, none to look at (52773278615); the pop-up's part on a real Mac green, 4.2 and 4.3 with it (52781297531); the pop-up's 220 films and the 50 notes in Chrome and in WebKit.

## Not proved (30 Dec)
- **On a real Mac**: whether macOS's own question comes with "Send it now", and what somebody sees who says no to it: GitHub's Macs allow everything, so there the picture went without one (item 19, 4.1); what doing nothing costs there. (Points 13 and 14 were proved since: 52225070937.)
- Seen on GitHub's Mac, and not this lane's: "Received, one file: its picture opens it" is red there, twice (52773295382, 52781297531). Its screen is 768 pixels high, and Received shows no picture to press; the name's key is there, but the check ended before it. Whether that's meant at this height isn't looked into.
- **Not this lane's, and open: an app that's opened again connects more slowly than in beta.5.** `launch.rs`, `two_apps_opened_together_connect_within_five_seconds`, the case "Restart" (closed for 20 s, then opened again), on GitHub's Windows, six times a row, two restarts each time:
  beta.5 (db9f2c8a) 0.0 to 3.0 s, 0 of 12 red; the present state in the same run 3.6 to 7.1 s, 3 of 12 red (52799261502). It's older than the review of the whole: e2bd86b6 6 of 6 red, 7e140e8e 6, 57a73a08 6, 366095b4 6, 7f29735f 2, this lane before the last merge 1 (52797725027). The test allows 5 s, so one full check is green and the next red.
  The joined branch with lane 2's last repairs (80f403da): 3.6 to 7.1 s, 2 of 12 red (52800722340); one of the two wasn't a restart but "Late, follower first, offset 20 s", 7.9 s.
  Both versions of the test measure from "both are up" to "both connected". Which commit it came with, and whether Linux and a Mac have it too, isn't looked into.
- `wifi.rs`, `a_slow_link_with_latency_is_used_at_close_to_full_speed`, not of this lane: red once on Windows inside the full check (13.9 and 13.1 of 16 MB/s, 14.4 wanted, run 52167536735), green by itself there and on Linux (runs 52170572698, 52170575533). Why it was slow isn't known.

## Needs the owner
- 24: pictures that a browser takes itself (Edge's Web capture) say "Not shared" now. Should they go? (Now: they stay, one press sends them.)
- 19: macOS asks somebody whether an app may read their Desktop, Documents, Downloads, iCloud Drive or another drive, the first time it does. Ithmo doesn't bring that question up by itself: a picture copied there in Finder waits, and says so with "Send it now" (4.1). Once that or Send clipboard was pressed on one, and allowed, pictures from the same place go by themselves, also after a restart; after an update the first one waits again, because an update can take macOS's answer back. Downloads opens by itself once something has arrived there and the folder may be read. Should Ithmo ask once for all of them, at a moment of its own?
- 28: the drawing shows a bookmark on a picture, but the Shelf keeps only text. Should it keep pictures one day? (Now: no bookmark on pictures.)

## For the next one who carries on
- Everything is in this branch; nothing of this lane is under way. The try branch `mission-12-clipboard-try` can go once Mission 12 is done.
- One test file of the core alone: `gh workflow run check.yml --ref <branch> -f only="clipboard:sharing_was_off dictation" [-f where=windows-latest] [-f times=5]`. The app's own tests (`src-tauri`) run only in the full check, job `windows-app`.
- One way of copying alone, many times: `WAYS='address bar' TIMES=10 node scripts/browser-markers.mjs`, on GitHub's computers only (it copies to the system's own clipboard).
- If a picture in Downloads ever makes macOS ask by itself, `Places::saved_in` has to go, and Send clipboard opens that place as on the Desktop.
