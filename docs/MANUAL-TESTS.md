# Ithmo 0.6.0-beta.5: the test round (Mission 11 §18)

A bit over an hour, on **the PC and the MacBook Air**. This Mac is only for looking: it never updates in the app, and its security software has reacted to Ithmo before. Most important first. Each step: what to do, what you should see, what to send back. If something looks wrong, a screenshot and the time are enough; both logs come at the end anyway.

1. **Update both (5 min).** Settings → General → **Check for updates** → **Restart Ithmo to update**, on the PC and on the Air. *You should see:* 0.6.0-beta.5 afterwards, on both. **Send back:** if one of them needed the installer.
2. **The Mac's Wi-Fi, three times (6 min).** Send a 3 GB file to the PC. Turn the Air's Wi-Fi off, wait a few seconds, turn it on. Count from the moment the Wi-Fi symbol is back until the bar moves. *You should see:* under 5 seconds, one calm **Reconnecting…**, no flicker. **Send back:** the three numbers. If one is over 10 seconds: open any website on that Mac and note whether it loads.
3. **The same with the PC's Wi-Fi (5 min).**
4. **Task Manager (4 min).** With Ithmo's window open on the PC: is it under **Apps**? If not, send a screenshot with both windows in it. Then end it there during a send and open Ithmo again. *You should see:* the send carries on by itself.
5. **Add files during a send, then a folder (2 min).** *You should see:* nothing jumps; they go next.
6. **Pause, Resume, Cancel (2 min).** *You should see:* after Cancel nothing is left in Downloads on the other computer.
7. **400 photos and a few films (6 min).** *You should see:* the smallest first; **Show all** and **Hide** at once; a time left that never counts seconds. On the other computer Received offers to keep them together: try both pictures, and look in Downloads each time.
8. **Copy on Received (3 min).** A picture, then a document. Paste each into a folder, then into a chat. *You should see:* the real thing both times.
9. **Copy from Tor Browser with another app in front (3 min).** *You should see:* a small pill low in the middle, **Not shared**. Point at it: it opens, with the app's name. Press **Send anyway**: the other app stays in front. Then paste on the other computer.
10. **The pop-up and its neighbours (4 min).** Set the Mac's Dock to hide itself (⌥⌘D, and the same again to bring it back), and copy from Tor Browser again. *You should see:* the pill sits lower, and rides up when the Dock comes out. Then with Wispr Flow's bar at the bottom: do the two ever touch, also while you dictate? **Send back:** a screenshot if they do. It's one number to change.
11. **Dictate (3 min).** A few sentences with Wispr Flow on each computer, the first one right after opening Ithmo. *You should see:* nothing from Ithmo, and the other computer's clipboard as it was.
12. **The Shelf (3 min).** A long text in the box, then as a page (the arrows). Go to another tab and back: it's still there. On the PC: open a private item, press **Reveal**, close the window with **×** and open it from the tray. *You should see:* dots.
13. **The grid with the arrow keys (1 min).** On the Mac, add a few files and press an arrow without clicking first.
14. **Window sizes (4 min).** A tall window, a tiny one, and full screen on the 1080p monitor. Drag the edge from narrow to wide: **Clipboard sync** stays in the tabs' row. Drag the window around: the logo stays in the middle of its rings. Quit and open Ithmo: it's where it was, as large as it was.
15. **The welcome in dark (1 min).** Settings → Advanced → **Show the welcome again**.
16. **Report a problem (2 min).** From the **ⓘ** beside the speed. Save it and read the file. *You should see:* no names in it.
17. **× and − after an arrival (3 min).** On the PC, close Ithmo with ×, send it a file from the Mac, and when its window comes up press **×**. Do it again and press **−**. *You should see:* both do what they say.
18. **Pop-ups instead of the window (3 min).** On the PC: Settings → General, turn off **Bring Ithmo forward**, and send a photo there. *You should see:* the pill **1 photo arrived**. Point at it: **Copy** and **Show**.
19. **Tips, and the first question (4 min).** Settings → Help → **Show tips again**. Look at the tips on Send, Clipboard and Shelf, then receive one file. *You should see:* the choice with three pictures, and the real path under them. Then × on one of two rows in **Recent**: only that one goes.
20. **An hour of nothing.** Leave both computers on for an hour with nothing happening. **Send back:** both logs (Details → **Copy technical log**). They hold addresses and file names, so they stay out of the repo.

On this Mac's own builds, **Settings → This computer → Open at login** is greyed out ("Not available in this build"). Send a screenshot if it can ever be turned on there.

# Ithmo 0.6.0-beta.4: the test round (Mission 10 §12)

About 40 minutes, on **the PC and the MacBook Air**. This Mac is only for looking at the app: it runs Ithmo from the build folder (`target/release/bundle/macos/Ithmo.app`) and never updates in the app. Each step says what to do, what you should see, and what to send back. If something looks wrong, a screenshot helps; the technical log (the last step) helps most. Every step marked **(new)** is something this beta changed; if a step can't be done, say why and carry on.

1. **The PC first: put beta.4 on it by hand, with no restart (10 min).** The PC can't open Ithmo to update itself, so install over it.
   - *Before you install, save the evidence of the freeze.* Open `%LOCALAPPDATA%\com.ithmo.desktop\logs` (paste it in File Explorer's address bar) and copy `ithmo.log` somewhere safe. Open **Event Viewer → Windows Logs → Application** and look for entries from **Ithmo.exe** with the source **Application Hang** or **Application Error** around the time of the freeze; copy each one's text. Send these back.
   - *Then:* open **Task Manager → Details** and **End task** on every **Ithmo.exe** (and nothing else). Download the beta.4 installer (`Ithmo_0.6.0-beta.4_x64-setup.exe`) from the releases page and run it. It ends any Ithmo that's still stuck, so if one is left it doesn't matter.
   - *You should see:* Ithmo opens, in the appearance you left it in (Light), with no freeze. **Send back:** whether it opened and how long it took, and, if it didn't, the new `ithmo.log` (its last lines say how far it got).
2. **Appearance on the PC (3 min).** Settings → General → Appearance: **System, Light, Dark, System**, several times in a row, once while a file is sending. Then quit Ithmo (tray → Quit) and open it again on each setting. *You should see:* the window follows every time, nothing freezes, it opens every time. **Send back:** anything that stuck, even for a second.
3. **The update on the Air (3 min).** Open Ithmo, **Settings → General**: the first card is the version with **Check for updates**. *You should see* "Ithmo 0.6.0-beta.4 is ready" and **Restart Ithmo to update**; press it. (There is no "Get test builds" switch any more.)
4. **Screen changes (3 min).** Switch between **Send**, **Clipboard** and **Shelf**, start a send, let it finish, open and close Settings and Help, on both computers. *You should see:* each screen in its final layout from its first frame. **No cramped or side-by-side screens, ever.** **Send back:** a screenshot or a short video of anything that jumps.
5. **A 3 GB send and a dropped Wi-Fi (6 min).** Send the 3 GB file from the PC to the Air. Turn the Air's Wi-Fi **off**, wait ten seconds, turn it **on**. *You should see:* "paused", then it continues by itself within a few seconds of the Wi-Fi coming back (before it took minutes), with nothing sent twice. While it is paused, press **Try now**. **Send back:** how many seconds it took, and both computers' logs (step 16).
6. **Quitting one computer (3 min).** Quit Ithmo on the PC from Task Manager. *You should see* on the Air: for a few seconds "Connecting…", then **"Asleep or off"**, the same word on the PC's tile, on **Clipboard** and on the Send screen, with no "Connecting…" or "Not connected" anywhere else. On the Send screen the PC's tile is dimmed but its name and "Asleep or off" read clearly (only the little icon fades). Open Ithmo on the PC again: it says Connected within seconds.
7. **The keys on Windows (2 min).** On the PC, finish a receive and look at **Done**, **Copy** and **Show in File Explorer**: they should look the same size as on the Mac. Then maximise the window: the keys keep their size, centred.
8. **A fresh first run (4 min).** On one computer: **Settings → Advanced → Show the welcome again**. *You should see:* the welcome, then **Get started** takes you to pairing (or into the app if a computer is paired). Then open Send, Clipboard and Shelf once each: a small **Tip** shows the first time on each, with no dimming and nothing blocked, and goes away by itself. **There is no tour anywhere.** (Help → "How do I see the tips again?" brings the tips back.)
9. **The clipboard switch (3 min).** On every tab, at the right of Send · Clipboard · Shelf: **Clipboard sync** with who it goes to ("with Desk PC"). Switch it off and on; press "with Desk PC" to choose **one computer only**. *You should see:* the switch green when on, the choice kept when you turn it off and on, and it **stays off after you quit and reopen Ithmo**. Copy something: it should arrive only where chosen.
10. **"Not shared" (4 min).** With clipboard sync on, copy something from **Tor Browser** (or a password app). *You should see, once:* a small "Not shared" pop-up at the bottom of the window ("You copied from Tor Browser. Ithmo keeps copies from private apps…"). Now **close the Ithmo window** (it stays in the menu bar or tray) and copy from it again: a **small Ithmo notice in the screen's corner** for about 3 seconds (bottom-right on Windows, top-right under the menu bar on the Mac), which doesn't take the keyboard and lets clicks through. **Never** a normal Mac or Windows notification. Normal copies still go across. **Wispr Flow** (dictation) must **not** set it off. *The corner notice is the one piece I could not run on real hardware:* tell me exactly what you see.
11. **The speed ⓘ (1 min).** On a transfer, press the **ⓘ** after the speed: "About this speed…" with "Seems far too slow? Report it", which opens Help at "How do I report it?".
12. **The Shelf × (2 min).** Add two items. Press **×** on one: it turns into a red **Remove** (no question mark) and nothing else moves. Press it again: it's removed (on both computers). Press × and wait 3 seconds, or press Esc: it goes back to ×. There is no "Removed · Undo" row.
13. **Ready to send, the grid (5 min).** Add a few photos, a PDF, a Word or Excel file and a folder: you get a **grid** with "6 items" and "112 MB, ready for Desk PC", photos as real previews, documents with their type, the folder with its count. Remove one with its **×**, add more with **+**; add 100 or more photos and scroll (header and keys stay put; the window must not freeze). Arrow keys move between tiles and Delete removes the one you're on. Check light and dark. *Two things I could not run on real hardware:* the **PC's picture decoding** (Mac photos are checked here; the PC path ran on this Mac in a test, never on Windows), and **iPhone HEIC photos on the PC**, which show a type tile instead of a preview (Ithmo doesn't decode HEIC on Windows). Tell me if a photo shows a blank tile or the window stutters. *To go back to the old list:* `docs/design/THEMES.md` says how (one setting, `READY_LAYOUT`).
14. **Help (1 min).** Settings → Help: seven topics with icons; open a question or two. It should read easily and say nothing that's no longer true.
15. **Dark mode on both (2 min).** Set both computers to dark: near-black, with the white main key. Look at Send, Clipboard, Shelf, a transfer, Settings, the welcome.
16. **The logs, from both computers.** **Details → Copy technical log** on the PC and the Air, paste each into a file, and send them. (They hold network addresses and file names; they stay out of the repo.)

# Ithmo 0.6.0-beta.3: the test round (Mission 09 §12)

About 20 minutes on **the MacBook Air and the PC**. This Mac only for looking at the app: it runs Ithmo from the build folder (`target/release/bundle/macos/Ithmo.app`) and never updates in the app. Most important first. Each step: what to do, what you should see, what to send back. If something isn't as described, send a screenshot with **Details** open (bottom left) and the step number.

1. **The update (Air and PC, 3 min).** Open Ithmo, **Settings → General → Check for updates**. You should see "Ithmo 0.6.0-beta.3 is ready" and **Restart Ithmo to update**; press it. After the restart, Settings → General says 0.6.0-beta.3. Send: whether each updated by itself or needed the button.
2. **A fresh first run (one computer, 4 min).** **Settings → Help → Show the tour again** (it brings the welcome back without deleting anything). You should see "Welcome to Ithmo" over the whole window in the computer's appearance, the Ithmo tile with three rings, and "Others will see this Mac as <name> · Laptop" (the PC: "this PC … · Desktop"). Press **Change**: the name, Laptop / Desktop, and one line saying why Ithmo picked it; pick the other one and you should see "You picked this."; press **Cancel**. Press **Get started**: four steps, each a dimmed window with one thing lit and a card: **1 of 4** on the + (Pair), **2 of 4** on the drop area (Send), **3 of 4** on the Clipboard tab (Show me opens it), **4 of 4** at the top right with an arrow up while the menu bar icon blinks for a few seconds (the PC: bottom right, the tray icon). Press **Done**. Then Show the tour again once more and press **Skip, I'll explore myself**: the app, no tour. Send: a screenshot of the welcome and of one tour step.
3. **The welcome in dark (1 min).** Set the computer to dark (Mac: System Settings → Appearance → Dark; PC: Settings → Personalization → Colors → Dark), then Help → Show the tour again. You should see the dark welcome: a dark ground with faint blue and orange, a white **Get started**, softer rings. Send: a screenshot.
4. **Laptop or desktop on the other computers (2 min).** On each computer, look at the other two at the top of the window and in **Settings → Devices**. You should see the PC as a desktop and the Macs as laptops. Send: whether any shows the wrong one.
5. **Appearance (2 min).** **Settings → General → Appearance**: try **Light**, then **Dark**, then **System**. With System, switch the computer between light and dark while Ithmo is open. You should see the whole window follow at once, with nothing left light in dark (or the other way). Send: anything that stayed the wrong colour.
6. **Waiting for your computers (3 min).** Quit Ithmo on two of the computers (or put them to sleep). On the third, open Send. Within about a minute you should see "Waiting for your computers" with "Both look asleep or off. Wake one and open Ithmo on it." (with only one other computer paired: "<name> looks asleep or off. Wake it and open Ithmo on it.") and the Ithmo tile breathing; the tiles at the top say "Asleep or off". Make the window smaller: three rings, then one, then the tile beside the words. Add a file: it waits under "Ready to send" with Send greyed and Clear working. Open Ithmo on one of them again: the card goes and Send works. Send: a screenshot at the smallest size.
7. **The menu bar and tray menu (2 min).** Open the menu. You should see: **Open Ithmo**, (**Review incoming files** only when files wait), **Send clipboard to** (a list when several computers are on), **Pause clipboard sync** (when clipboard sync is on), **Quit Ithmo**. Press Pause → For 1 hour: the menu then says **Resume clipboard sync**; press it. With every other computer asleep, the top line says "No computers nearby". On the Air, drag a file onto the menu bar icon: Ithmo opens with it ready to send. Send: a screenshot of the menu on the Air and the PC.
8. **The Shelf × (1 min).** Add something to the Shelf, then press its **×**. It goes at once, with "Removed · Undo" for a few seconds; press **Undo**: it's back, on both computers. Send: whether Undo brought it back on the other computer too.
9. **The version message (only if a computer is still on an older beta, 2 min).** On the older computer you should see "Update this computer" / "To use Ithmo with <name>." with Check for updates; on the newer one "<name> needs an update" / "To work with this one.". Send: which side said what.
10. **The Wi-Fi symbol (1 min).** Press the **+** to pair (or open Ithmo with nothing paired). You should see "Looking for your computers…", the computers found as "Mac laptop · nearby" / "Windows desktop · nearby", and the note "Your Mac may ask to let Ithmo find devices on your network. Choose Allow." with a two-arc Wi-Fi symbol (the PC: the firewall note). After 15 seconds with nothing found, "No computers found" shows the same symbol beside "Are both on the same Wi-Fi?". Send: a screenshot.
11. **The logs.** On all three computers: **Details → Copy technical log**, paste each into a file, and send them.

# Ithmo 0.6.0-beta.2: the test round (Mission 08 §10)

*Steps 1–16 describe 0.6.0-beta.2 as published; steps 17–26 need the newer build (this Mac's, the CI installer, or beta.3), where steps 2, 12 and 14 look different (see 19–22). What's on `main` since beta.2 comes in beta.3: the simpler screens (the owner's rule: the Wi-Fi pill off the main screens, the Clipboard settings tab folded into General, fewer keys), the new Send screen (computers chosen in the device panel), image previews and Office icons on the send list, the new success screen, "Is this your computer?", the new Clipboard, Shelf and History, No computers found, and the Settings moves.*

About 30 minutes, most important first, with all three computers: **this Mac**, **the PC** and **the MacBook Air**. Each step says what to do, what you should see, and what to send back. If something isn't as described, send a screenshot with **Details** open (bottom left of the window) and say which step.

1. **The update, on the PC and the MacBook Air (5 min).** Open Ithmo on each of them, then **Settings → About → Check for updates**. You should see "Ithmo 0.6.0-beta.2 is ready" and **Restart Ithmo to update**; press it. After the restart, About says 0.6.0-beta.2. (Not on this Mac: it runs Ithmo from the build folder and never uses the in-app update.) Update both before going on: beta.1 and beta.2 can't connect to each other. If one doesn't offer it within a minute: check **Get test builds** is on in About, press Check for updates again, and if it still doesn't come, download it from the "Ithmo 0.6.0-beta.2" release on https://github.com/andrew2grand-lang/ithmo-releases/releases and install it by hand. Send: which computers updated by themselves.
2. **Clipboard switches (2 min).** On each computer open **Clipboard**. You should see one row per paired computer, "Send my copies to …", each with its own switch, and one status line at the top. Turn on the switches you want (all of them for this round). Send: a screenshot of one computer's Clipboard.
3. **Passwords never travel (5 min).** On the MacBook Air, in Apple's **Passwords** app, copy a password every way you can: right-click → **Copy Password**, select it and press **⌘C**, and from the **Passwords menu-bar extension**. On the PC, copy a password from **Brave**'s password manager. After each, look at the other two computers: nothing should arrive (nothing new under Recently received, nothing to paste). Then copy an ordinary sentence on the Air: it should arrive **once** on the others, and not again a few seconds later. Send: whether anything arrived that shouldn't have, and the time you did it.
4. **A tiny file and an .ics, new folder each time (2 min).** On this Mac: **Settings → Received files → A new folder for each delivery**. From the Air, send a small text file, then an .ics calendar file. Each should arrive at once (no loop, no "Resuming…"), in "Ithmo 001", "Ithmo 002"…, with no empty folder left behind. Then set it back to **Straight in**. Send: the folder names you got.
5. **An app, Mac to Mac (2 min).** Send **Excel.app** (or any other app from Applications) from one Mac to the other. It should arrive as one item and **open** when you double-click it on the other Mac. Send: whether it opened.
6. **Lots of small files (3 min).** Send a big folder of small files (a photo library export, a code folder, or Excel.app's contents) from a Mac to the PC. The progress should keep moving: no pause of several seconds with nothing happening. Send: how long it took and its size.
7. **One big file to two computers at once (5 min).** From this Mac, tick both the Air and the PC under **Send to** and send the 3 GB file. Note the speed each shows (both should move at the same time). Send: both speeds and where each computer was (same room, Wi-Fi or cable).
8. **Pause belongs to who pressed it (2 min).** Start a big send. Press **Pause** on the receiving computer. The sender should show "Paused by <that computer>", with Resume greyed and Cancel available. Resume it from the computer that paused. Send: a screenshot of the sender while paused.
9. **Cancel says who (2 min).** Start a send and press **Cancel** on the sender; the receiver should show "Cancelled by <sender>". Do it again, cancelling on the receiver; the sender should show "Cancelled by <receiver>". Send: one screenshot of each.
10. **The transfer screen and the moment (2 min).** Send a small file: no "0 %" flash; the bar glides for about 2 s, then the **Received** moment shows what came, with **Show in Finder** / **Show in File Explorer** and **Copy**. Press Copy, then paste into a Finder or Explorer window: the file should be pasted. Send: whether the paste worked.
11. **Coming forward, and the badge (2 min).** On one computer set the other to **Ask every time** (Settings → Devices), put Ithmo behind another app, and send it something. Ithmo's window should come in front without taking your typing, and the Dock icon (taskbar on the PC) should show a red **1** until you answer. Send: whether both happened, on a Mac and on the PC.
12. **The pairing question (1 min, only if you pair again).** Right after pairing, Ithmo asks "Send your copies to <device>?" with **Yes** / **Not now**. Send: what you chose and what Clipboard then showed.
13. **Send to with three computers, and the Windows logo (1 min).** On Send, you should see "Send to" with a chip per computer; only connected ones can be ticked. On the PC, look at the small mark at the top left of the window: is it crisp? Send: a screenshot of the PC's window.
14. **The Shelf (2 min).** Add some text, then a second item with **Private** on. Each row should show Reveal (for the private one) and Copy side by side, and a **⋯** with Edit and Remove. Click an item's text: the edit card opens with the whole text and its lock; change it and press Save; the change should appear on the other computers. Send: whether the edit arrived.
15. **Sleep (5 min, at the end).** Put the MacBook Air to sleep for a few minutes, then wake it. The others should show it as not reachable without flapping on and off, and it should reconnect by itself within a few seconds of waking. Send: how long it took to reconnect.
16. **The technical logs, from all three.** On each computer: **Settings → Advanced → Save technical log**, and send the three files. (They hold your network addresses and file names; they stay out of the public repo.)
17. **The success screen (6 min, the newer build).** Send these to a computer one at a time: a **landscape photo**, a **portrait photo** (an iPhone photo is ideal), a **PDF** (one with a long name if you have it), a **Word file**, and **3 files at once**. **Expect,** on the receiver: one object in the middle with a round dark tick on its bottom-right corner and a soft light under it. A photo shows itself, upright and in its own shape, in a thin white frame (for a moment it may show a document card first). The PDF is a white card with a folded corner and "PDF"; the Word file shows the Word icon; the 3 files are the first one's card with two cards behind it and "3 files". Under it the big word **Received**, the name on one line (a long one shortened in the middle, its end still showing), then "7.7 MB from … · saved in Downloads". The sender shows the same with **Sent** and "to …". The buttons are where they always were. *Send back:* a screenshot of each.
18. **History (2 min, the newer build).** Press **History** at the bottom left, beside Details (it's blue). Rows are plain: an icon, the name, "To/From … · size", and the age on the right. Point at a row: the age turns into a small **×** and the row lights up faintly. Press it: the row leaves the list, and its file is still where it was (look in Downloads). Right-click another row: **Remove from history** does the same. Then press **Clear all** (small, red text, on the same row as the close key) and **Undo** within a few seconds: the list comes back. *Send back:* whether the file stayed and whether Undo brought the list back.
19. **"Is this your computer?" (3 min, the newer build, on two computers).** After updating, each computer asks once about every computer it was already paired with: two cards, **It's mine** and **Someone else's**, *neither chosen*, and **Done** greyed. Press Done: nothing happens. Choose **It's mine** on both the Mac and the Air, then Done: if the Mac wasn't already sharing its clipboard with the Air, it asks "Share your clipboard with …?". While it asks about the PC, press the gear without choosing: it doesn't ask about the PC again until Ithmo next opens, and until then the PC counts as someone else's. (Closing the window instead leaves the question there for when you open it.) *Send back:* whether anything was already chosen when the question appeared.
20. **Someone else's computer (3 min).** Mark the PC **Someone else's** (Settings → Devices → the PC → Your computer / Someone else's). On the Mac's **Shelf**, the line under the title should name only your own computers, and nothing new added on the Mac should reach the PC's Shelf. On **Clipboard → Change**, the PC's switch is greyed with "Someone else's". **Send clipboard** still sends to the PC by hand (choose it at the top). Then mark it **Your computer** again. *Send back:* a screenshot of Change's card.
21. **Clipboard Recent (3 min).** On the Mac, copy nine short different things (in any app) and open **Clipboard**: **Recent** shows the last **seven**, newest first, "From this Mac · …", each with **Copy**. Copy one thing twice: it shows once. Copy a password from the Passwords app: it never shows. (The "gone after a day" part is checked in the browser preview: `npm run dev`, then http://localhost:5180/?mock=online&clip=old shows none, and `&clip=many` shows seven of nine.) *Send back:* how many rows you saw.
22. **Keep on Shelf, and removing from the Shelf (2 min).** On a Recent row, point at it: a small **bookmark** appears beside Copy. Press it: the text is on the **Shelf**, saying "Kept from Clipboard", and on your other computers' Shelf. Then press that Shelf row's **×** (beside Copy): it asks "Remove this item from the Shelf on your computers?"; press **Remove**, and **Undo** brings it back. *Send back:* whether it arrived on the other computer, and whether removing it took it off there too.
23. **Send's Recent: removing doesn't pull older ones up (2 min).** On **Send**, point at the top row of Recent and press its **×** (or right-click → Remove). It disappears, and the older row below it *doesn't* move up into its place. Remove the other one too: Recent and its See all are gone. Send something new: Recent comes back with only that. History (bottom left) still lists everything. *Send back:* whether an older transfer ever came back into Recent.
24. **No computers found (2 min).** Quit Ithmo on the other computers, then on one computer: Settings → Devices → **Pair another computer**, and wait. After **15 seconds**: "No computers found", "Ithmo looked for 15 seconds.", three questions in a box, **Look again** and **Connect by IP**, and "Other computer doesn't have Ithmo? **Copy the download link**". Press the link, paste it into a browser: it's Ithmo's download page. Press Look again: it searches for another 15 seconds. *Send back:* a screenshot.
25. **The Settings moves (1 min).** **General** has **Updates**: the version, Check for updates and Get test builds. **Advanced → Files** has "Leave out hidden system files" and "Keep each file's original dates". On a computer that had dates off before the update, they stay off: turn them on there if you want. *Send back:* whether both were where described.
26. **Help (2 min).** Settings → **Help**: eight short sections. Read "Your computer or someone else's" and "If no computers are found". *Send back:* anything that doesn't match what you see.
27. **Versions that can't talk (3 min, once beta.3 is out).** Before updating the **MacBook Air** (still on beta.1, protocol 5), open Ithmo on a computer already on beta.3. The beta.3 computer's tile for the Air says **Needs update**, and opening it says "MacBook Air needs updating. Open Ithmo there and update it." (The Air itself keeps beta.1's old words until it's updated: a version already installed can't be changed.) beta.2 and beta.3 speak the same protocol, so they simply connect. The other direction, "… has a newer Ithmo. Update this computer to connect.", appears on whichever computer falls behind a future version; the core's loopback tests check both directions. *Send back:* a screenshot of the beta.3 computer.
---

# Ithmo 0.6.0-beta.1: the test round (Mission 07 §8)

About 35–40 minutes, most important first. You need all three computers: **this Mac**, **the PC** and **the MacBook Air**, at home on your own router. Each step says what to do, what you should see, and what to send back. If something isn't as described, send a screenshot with **Details** open (bottom left of the window) and say which step.

The logs are in `~/Library/Logs/com.ithmo.desktop/ithmo.log` on a Mac and `%LOCALAPPDATA%\com.ithmo.desktop\logs\ithmo.log` on Windows.

**Install and clean up (8 min)**
1. **PC:** follow "Hand installs" under Needs the owner in `docs/PROGRESS.md` (install Ithmo, More info → Run anyway, uninstall SeamDrop). You should see Ithmo open with the **ithmo logo** (the mark and "ithmo" with a small star over the i) at the top left, and **Ithmo** (capital I) in the Start menu with the black icon. Say whether the star looks like a star or a dot on this screen. Send a screenshot of the window and of the Start menu entry.
2. **MacBook Air:** install it the same way (the xattr line, then delete SeamDrop). You should see the black Ithmo icon in the Dock, the mark in the menu bar, and macOS asking about the local network (press Allow). Send a screenshot of the menu bar icon.
3. **This Mac:** Ithmo is already installed in `~/Applications`. Open it. You should see the same logo centred at the top and the menu bar icon. Then look at `docs/screens/m07/titlebar/` and say which title bar you want: the full logo (`lockup-…`) or the mark alone (`mark-…`).

**Pairing (5 min)**
4. **PC:** in the list of nearby computers, press **Pair** beside this Mac; on this Mac press **Show code**; type the six digits on the PC. You should see "Paired with" on both. Then on both, **Settings → Devices**: the other computer's card says Incoming files **Always accept** and **Shelf sharing** on. Send a screenshot of Settings → Devices on the PC.
5. Pair **PC ↔ MacBook Air**, then **this Mac ↔ MacBook Air**, the same way.

**Pause and Resume from each side (6 min)**
6. From this Mac, send a big file (1 GB or more) to the PC. While it moves, press **Pause** on this Mac. You should see "Paused" here and "**Paused by** (this Mac's name)" on the PC, and nothing moving for 30 seconds. Press **Resume on the PC**: it carries on from where it stopped, not from zero. Send screenshots of both paused screens.
7. Send again; this time press **Pause on the PC** (the receiving side), wait 30 seconds, and press **Resume on the PC**. It should finish, and the file should open.
8. Send again, press **Pause**, then **quit Ithmo on this Mac** (menu bar icon → Quit Ithmo) and open it again. You should see the transfer still paused, with **Resume** and **Cancel**; the PC still shows it paused. Press Resume. Tell me what you saw.

**Send both ways, and the clockwise light (5 min)**
9. From this Mac, drag a folder onto the window with only the PC chosen. You should see the ring with the moving orb, Time left · Speed · Up next, and on the PC the files arriving **without a question**, with the light running round the window's edge. On the PC's Done screen, press **Show in File Explorer**. Send a screenshot of both screens mid-transfer.
10. From the PC, send a big file to the **MacBook Air**. Watch the Air's window edge: the warm receiving light should run **clockwise**, the same way as sending. Say which way it ran.

**Quit mid-transfer (2 min)**
11. Start a big transfer from the PC to this Mac and quit Ithmo on the PC halfway (tray icon → right-click → Quit Ithmo). Open it again. You should see "stopped partway" with **Resume** and **Cancel**, and this Mac waiting. Press Resume; it should finish.

**The device panel and the chooser (3 min)**
12. On this Mac (two other computers paired), the top panel shows two tiles and "2 computers" with their names. Press **Change**: a card under the panel with both computers, tick boxes (Select all shows only when one isn't ticked), Pair another computer and Done; the rest of the window dimmed. Untick one, press Done; the panel shows that one. Turn the other computer off or quit Ithmo there: its row is greyed and can't be ticked. Send a screenshot with the card open.

**"Send with Ithmo" from the file manager (5 min)**
13. **This Mac:** in Finder, select three files, right-click → **Quick Actions** (or **Services**) → **Send with Ithmo**. Ithmo should come to the front with the three files in the send list and the chooser open; press Done, then **Send**. If it isn't in the menu: System Settings → Keyboard → Keyboard Shortcuts → Services → Files and Folders → tick "Send with Ithmo". Send a screenshot of the menu.
14. **PC:** right-click two files → **Show more options** → **Send with Ithmo**; then right-click a folder → the same. You should see them all in one list in Ithmo. Send a screenshot of the menu.
15. **This Mac:** drop a file on Ithmo's **Dock icon**. It should be staged the same way.

**History and Send again (2 min)**
16. On this Mac, Send shows **Recent** (the two newest) under Add files; **See all** opens History. Press **Send again** on something you sent: it goes again. Move one of the sent files to another folder: History says "Moved or deleted". On a received entry, press **Show in Finder**.

**The Shelf with a private item (3 min)**
17. On this Mac, **Shelf**: type a made-up password, press the **lock**, then **Add**. It shows as dots. On the PC's Shelf it appears as dots too; **Reveal** shows it for a few seconds, **Copy** pastes it. Point at a row: a small ✕ appears; right-click a row: it asks before removing, and **Undo** brings it back. Send a screenshot of the PC's Shelf.

**Clipboard sync (2 min)**
18. On both this Mac and the PC, **Settings → Devices** → the other's **Clipboard sync** on. Copy some text on the Mac and paste on the PC within a few seconds. Copy something from a password manager: it is not synced and nothing pops up (that's on purpose).

**Settings (2 min)**
19. On the PC, open **Settings** and each tab: General, Devices, Received files, Clipboard; a device's **⋯** (Rename, Disconnect, Remove); General's **About** and **Advanced**. Nothing waiting (no banners) shows inside Settings. Send a screenshot of each tab.

**The smallest window (2 min)**
20. On each computer, make the window as small as it goes (it stops at its minimum). Look at Send, Clipboard, Shelf, Settings, a transfer and a pairing request: nothing overlaps, and the buttons are always in view. Where there's more than fits, it scrolls: the words fade out above a thin line over the buttons. Send a screenshot of anything cut off without that fade.

---

# Manual tests: Mac ↔ Windows on home Wi-Fi (brief §4, updated)

Everything here needs your real Mac and PC. Each test says what to do, what you should see, and what to send back if it doesn't happen. Tick them off as you go.

**Where to test:** at home, on your own router. Not on school or guest Wi-Fi: those networks keep devices apart on purpose, so nothing there proves anything about SeamDrop.

**The setup to test (the common one):** the **PC plugged into the router by Ethernet**, the **Mac on that router's Wi-Fi**. Same router, not a guest network. If your router has separate 2.4 GHz / 5 GHz names, either is fine.

**If something fails, send:**
1. A screenshot of the window with **Details** open (the **Details** button at the bottom left), and its **Copy technical log** pasted into your message (or **Send feedback** with "Include technical log": it saves the log in Downloads).
2. The log file: macOS `~/Library/Logs/com.seamdrop.desktop/seamdrop.log` (Finder → Go → Go to Folder…), Windows `%LOCALAPPDATA%\com.seamdrop.desktop\logs\seamdrop.log` (paste into the Explorer address bar).
3. For anything network-related: on the PC, the output of `ipconfig`, `Get-NetConnectionProfile` and `Get-NetFirewallRule -DisplayName SeamDrop | Format-List DisplayName,Enabled,Action,Profile` in PowerShell; on the Mac, `ifconfig en0` in Terminal.

## beta.2: the 5-minute Settings check

On each computer with 0.5.0-beta.2, Settings (the gear, top right). Every change should stick when you quit SeamDrop and open it again. If anything doesn't work, the window now says so at the bottom: send a screenshot of **Details** (bottom left).

1. **About:** it says "SeamDrop 0.5.0-beta.2". Tick **Get test builds**: the line under the version says "You're on the latest test build." (never that the update information couldn't be read).
2. **Appearance:** Dark, then Light, then System. The window changes at once each time.
3. **Name:** type a new name and press Enter. The other computer shows it within a few seconds.
4. **Picture:** pick a colour, then an icon: the picture in the window's header changes, and on the other computer too. **Choose photo…** and pick a photo: it shows in a circle. Then **Default**.
5. **Received files:** **SeamDrop folder**, tick **A folder for each computer**, then **New folder each time**, then **Straight in**. The line under them changes each time.
6. **Keep original dates**, **Skip system files**, **Open at login**, **Install updates automatically**: tick and untick each. Quit SeamDrop (menu bar or tray → Quit), open it: they're as you left them.
7. **Send clipboard shortcut → Change…**, press a new combination: it shows the new one. Copy some text and press it: it arrives on the other computer.
8. **Paired devices → Files from <the other computer> → Always accept**, then send a file from the other computer: it arrives without asking.

## Mission 05: the 25-minute check

Ordered by what matters most. **All three computers need 0.5.0-beta.1** (it can't talk to 0.3): this Mac already has it; the PC and Sam's MacBook Air get it by hand from the pre-release page once it's published (PROGRESS → Needs the owner). In each step, the Mac is this Mac (MacBook Pro), the PC is Den_PC, and the Air is Sam's MacBook Air.

1. **Check the version (1 min).** On each computer: Settings → About. **Expect:** "SeamDrop 0.5.0-beta.1". Turn on **Get test builds** on all three. *Send back:* the version line if it says anything else.
2. **Find each other with nothing paired (3 min, three computers).** On each computer remove every pairing (Settings → Paired devices → Remove). Quit and reopen SeamDrop on all three. **Expect:** within about 5 seconds each window lists the two others with name, system and address, a **Pair** key beside each, nothing picked for you. *Send back:* a screenshot of any computer that lists fewer than two, and how long it took.
3. **Pair all three (3 min).** Mac: **Pair** beside the PC, then **Show code** on the PC, type it on the Mac. Do the same Mac ↔ Air and PC ↔ Air. **Expect:** "Paired with …" on both sides, then the list again with whoever is left. *Send back:* anything that read oddly.
4. **A computer that disappears shows within 3 seconds (3 min).** Send a big file (a few GB) Mac → PC. On the PC, pull the Ethernet cable. **Expect, Mac:** "Sending to Den_PC: paused" with "Lost connection…" within about 3 seconds (count them), the bar still. Plug it back in: "Den_PC is back", "Checking the … already there", then it carries on by itself; the time left says nothing until it's moving again, then changes calmly. *Send back:* the seconds you counted, and any time-left words that jumped back and forth.
5. **Quit is asked, a drop isn't (3 min).** During the same kind of transfer, quit SeamDrop on the Mac (menu bar icon → Quit) and open it again. **Expect, Mac:** "Sending … to Den_PC stopped partway", "SeamDrop closed before it finished…", with **Continue** and **Cancel**; **PC:** "Receiving from MacBook Pro: paused", "SeamDrop closed on MacBook Pro before it finished. Press Continue there." Press **Continue**: it goes on from where it was. *Send back:* a screenshot of both sides before you pressed Continue.
6. **The queue (3 min, three computers).** Start a big transfer PC → Air. While it runs, on the Mac tick only the Air, drop a file and press Send. **Expect, Mac:** "Sam's MacBook Air is busy: these go next." then "Next for Sam's MacBook Air: … · starts when the current transfer finishes", with ✕ to take it off. When the PC's transfer ends, the Mac's starts by itself. *Send back:* whether it started without you, and how long after.
7. **The receiving light on the Air (2 min).** Send a big folder Mac → Air and watch the Air's window. **Expect:** a calm light travelling around the edge, smooth, no orange crawl, no stutter. Open Activity Monitor on the Air while it runs. *Send back:* SeamDrop's % CPU, and a short screen recording if it isn't smooth.
8. **Receiving feels finished (2 min).** Send one PDF Mac → PC. **Expect, PC:** a tick, "Received … from MacBook Pro", **Show in File Explorer** (opens the folder with the file selected), **Open** and **Done**. Then send a `.command` or `.exe` file: **Open** isn't offered, only Show in File Explorer. *Send back:* a screenshot of each.
9. **Clipboard (3 min).** Mac: **Clipboard** in the header → **Sync with Den_PC**; on the PC say yes. Copy a sentence on the Mac, paste on the PC; copy on the PC, paste on the Mac. Then copy from a Firefox private window (or a password manager). **Expect:** the window says once "Not synced: the app you copied from marked it private." with **Put on Shelf**. **Recently received** lists the last five things that arrived; an image there has **Save as file**. *Send back:* anything synced that shouldn't have been, or not synced without a reason shown.
10. **The Shelf between three computers (4 min).** Share the Shelf Mac ↔ PC and PC ↔ Air, but not Mac ↔ Air (answer **Not now** there). Add a text on the Mac. **Expect:** it appears on the PC, **not** on the Air. Add one on the PC: it appears on the Mac and on the Air. Remove the PC's item on the Mac: it's gone on all three. Add one as **Private**: dots until you press the eye, never in a notification. Quit and reopen the Mac: the Shelf is still there. *Send back:* a screenshot of the three Shelves after the first two adds.
11. **Where received files go (2 min).** PC: Settings → Received files. **Expect:** **Straight in** picked, going into Downloads; if it used to be Downloads\SeamDrop, it said once where files go now. Send an old file from the Mac: in File Explorer it's dated today, at the top when sorted by date. Turn on **Keep original dates** and send it again: the old date. Try **New folder each time**: "SeamDrop 001 – from MacBook Pro". *Send back:* anything dated wrong.
12. **Help (1 min).** Settings → Help, search "private". **Expect:** the Privacy part, in plain words. *Send back:* anything you couldn't find there.

## Mission 04: the 20-minute check

The things that matter most, in order. Two computers (Mac and PC) first; a third one for the last part if you have it. Update both to the Mission 04 build (test 1) before you start.

1. **Opening both connects by itself (2 min).** Quit SeamDrop on both. Open it on the Mac, then on the PC, within a few seconds of each other. **Expect:** each shows the other as Connected within about 5 seconds; never "isn't reachable" on the way. Repeat three times. *Send back:* how many seconds each time, and a screenshot if it said "isn't reachable".
2. **Pair by typing the code (3 min).** Remove the pairing on both (Settings → Paired devices → Remove), then do test 4 below: Pair on the Mac, **Show code** on the PC, type it on the Mac, once with a wrong digit first. **Expect:** "Paired with …" on both, with a notification. *Send back:* anything that read oddly, and whether you understood which computer to type on.
3. **A big transfer that drops and comes back (5 min).** Send the 10 GB file Mac → PC. While it runs, watch the time left for a minute: it should change calmly ("About 2 minutes", then "Less than a minute"…), never jump back and forth. Turn the Mac's Wi-Fi off for 20 seconds, then on. **Expect:** "Paused" with a still mark (nothing spinning), then it carries on by itself from where it was ("nothing sent twice"); at 100 % it says "Finishing…"; the done screen says where the files went and counts only what moved after the pause in the speed ("10.0 GB: 6.1 GB sent in …"). While it runs, drop a small file on the window: the send list shows, saying the PC is busy with another transfer. *Send back:* the time-left words you saw, and the Details story after it finished (Copy technical log).
4. **Small window (2 min).** Make the window as small as it goes, on both. Look at the drop zone, a transfer, Settings, the Shelf and Details (the button at the bottom). **Expect:** no words on top of each other, nothing cut off. *Send back:* a screenshot of anything that overlaps.
5. **The clipboard and the Shelf (4 min).** Copy a sentence on the PC, press the Shelf key (next to the gear) → **Send clipboard**. Paste on the Mac. Then copy two files in Finder and press Send clipboard: "2 files on the clipboard · Send them to Desk PC" → press it. In a Firefox private window on the PC, copy a sentence and press Send clipboard: it says the app marked it as private; paste it into the Shelf's text box, tick **Private** (the text turns to dots) and press Send. **Expect, Mac:** the Shelf lists "Private text" with no preview, and ⌘V pastes it. Send a private sentence the other way too: on the PC, ⊞ Win+V (clipboard history, if it's on) doesn't list it, and **Copy** on the Shelf keeps it out too. Take one item off the Shelf with its ✕; **Clear Shelf…** asks first. *Send back:* anything that arrived when it shouldn't have, or didn't when it should, and whether Win+V showed the private one.
6. **Appearance and where files go (2 min).** Settings → Appearance → Dark, then System; the tray / menu bar has the same switch. Settings → "Received files go to" → **Open**. Tick **A folder for each device** and send a file: it lands in `SeamDrop/From MacBook Pro`.
7. **A third computer, if you have one (5 min).** See "3–4 computers" below: pair it, tick two devices in the strip, drop a file. **Expect:** it goes to both at once, each with its own progress row.

---

**Test data** (make once; none of it needs an administrator):
- Mac, 10 GB file: `dd if=/dev/urandom of=~/Desktop/big10g.bin bs=1m count=10240` (takes a minute or two).
- Mac, 5,000 small files: `mkdir -p ~/Desktop/many && for i in $(seq 1 5000); do head -c $((RANDOM % 4096 + 512)) /dev/urandom > ~/Desktop/many/file-$i.txt; done`
- Mac, awkward name: `cd ~/Desktop && touch 'Résumé: Q3?.pdf'` (Finder shows it as "Résumé/ Q3?.pdf").
- PC (PowerShell), 10 GB file: `fsutil file createnew $HOME\Desktop\big10g.bin 10737418240`
- PC (PowerShell), 5,000 small files: `mkdir $HOME\Desktop\many; 1..5000 | % { Set-Content "$HOME\Desktop\many\file-$_.txt" (Get-Random) }`

---

## 0. Moving from Portal to SeamDrop (Mission 03; do this first, once)
Start with Portal (the old build) installed and paired on both computers.
- [ ] **One computer first (say the Mac):** install SeamDrop (§1) but leave Portal installed on the PC. Open SeamDrop on the Mac.
- **Expect, Mac:** macOS asks again to **find devices on your local network**: SeamDrop is a new app to macOS. Click **Allow**. Details shows `migrate  settings, 1 paired device and keys brought over from Portal  old folder left at …`. If Portal used the default receive folder: `received files now go to …/Downloads/SeamDrop`. Settings shows the same device name and the PC under Paired devices. If Portal opened at login, SeamDrop's **Open at login** is on and Portal's is gone.
- [ ] Leave Portal open on the Mac too for a moment. **Expect:** Connection check on the Mac says **"The old Portal app is still open on this Mac"** with how to quit and remove it. Quit Portal, move it to the Trash; the line goes away within a minute.
- **Expect, Mac, with Portal still on the PC:** the PC shows up, and the window says **"Update SeamDrop on Desk PC"** ("It runs an older version that can’t talk to this one…"). Not "offline", not a silent wait. Portal on the PC shows its own "needs an update" screen.
- [ ] **Then the PC:** install SeamDrop on the PC (Portal can stay installed for now), open it, quit Portal from the tray, uninstall Portal in Settings → Apps.
- **Expect:** the two connect **without a pairing code**. A file sends both ways. "Files from …" in Settings is what it was in Portal, and a send still lands with the short arrival moment.
- [ ] Portal's old data folders are still there (Mac `~/Library/Application Support/com.project1000.portal`, PC `%APPDATA%\com.project1000.portal`). Delete them once you're happy.
- **If it asks for a pairing code anyway:** send both log files (paths above) and Portal's old folders' file list (not their contents).

## 1. Install from the CI builds
- [ ] **Mac (no administrator):** follow **Install a test build → macOS** in `README.md`: SeamDrop goes into the Applications folder *in your home folder*, then one Terminal command clears the download flag. Open it and click **Allow** when macOS asks about your local network.
- [ ] **PC:** run the installer (More info → Run anyway, accept the admin prompt).
- **Expect:** SeamDrop opens on both. On the PC, PowerShell `Get-NetFirewallRule -DisplayName SeamDrop` lists two rules (TCP and UDP), Enabled True, Action Allow, Profile Any.
- **If macOS refuses to open it** even after the Terminal command: send a screenshot of the message. (If Terminal itself is blocked on a managed Mac, tell me: there's no other way round without an administrator.)

## 2. They find each other within 5 seconds (PC on Ethernet, Mac on Wi-Fi; 5 out of 5)
- [ ] Quit SeamDrop on both (menu bar / tray → Quit SeamDrop). Open SeamDrop on the Mac, then on the PC, and count the seconds until the other computer's name appears at the top ("Desk PC · Not paired yet" before pairing, "· Connected" after). Repeat 5 times.
- **Expect:** ≤ 5 s every time. The pill at the top right says **Wi-Fi** on the Mac and **Ethernet** on the PC.
- [ ] Note in Details how it was found: `found … via mdns`, `via broadcast`, or (if your router passes neither between wired and Wi-Fi) SeamDrop asks every address directly: `asking every address on this network directly`, then `found … via broadcast`. Any of these is fine; tell me which you saw.
- **If not:** after 10 s the window shows "Still looking" with likely causes; screenshot it, then do test 3.

## 3. If the Mac's Local Network permission is off: Connect by IP from the PC
Do this once on purpose, before pairing (test 4), even if test 2 worked. With the permission off, the Mac can't reach out to anything on your network, but connections *into* the Mac still work. So the PC does the reaching.
- [ ] On the Mac: System Settings → Privacy & Security → **Local Network** → turn **SeamDrop off**. Quit and reopen SeamDrop on the Mac. Note the Mac's address: SeamDrop's Settings (gear) → "This computer's addresses" (e.g. `Wi-Fi 192.168.1.23`).
- **Expect, Mac:** it can't get anywhere by itself. It shows "Still looking" (the first line says macOS may be blocking SeamDrop and repeats the address), or it lists the PC but pairing from the Mac fails.
- [ ] On the PC: **Connect by IP** (on the "Looking" or "Still looking" screen) → type the Mac's address → **Connect**. Then press **Pair** on the PC; on the Mac press **Show code** and type that code on the PC (as in test 4).
- **Expect:** paired. Send a small file **both ways**: both work.
- [ ] Quit and reopen SeamDrop on the Mac (permission still off). **Expect:** within about 15 s the PC has reconnected by itself, because it dials the Mac's address.
- [ ] Turn SeamDrop back **on** in Local Network afterwards.

## 4. Pair by typing the code (Mission 04 §2), still paired after a restart
Two computers that aren't paired yet (Settings → Paired devices → **Remove** on both first, if they are).
- [ ] On the Mac click **Pair** next to the PC. **Expect, Mac:** "Asking Desk PC to pair": "Now go to Desk PC: it asks whether to pair. Press Show code there, then come back and type the 6 digits here.", and how long it waits. **Expect, PC:** "MacBook Pro wants to pair", "From 192.168.1.…", with **Show code** and **Ignore**, when the request lapses, and a notification if the window was in the background. No code anywhere yet.
- [ ] On the PC press **Show code**. **Expect, PC:** six digits in two groups, "Type this code on MacBook Pro", "The code works for 1:59 more" counting down. **Expect, Mac:** "Type the code shown on Desk PC" and a box with the cursor in it, the same countdown.
- [ ] On the Mac type the code **with one digit wrong** and press **Pair** (or Return). **Expect, Mac:** in amber under the box, "That's not it. Check the 6 digits on Desk PC: it's the same code. 2 tries left, then you'll need a new one.", and an empty box. **Expect, PC:** the same code still shown, "A wrong code was typed on MacBook Pro. 2 tries left. If that wasn't you, press Cancel: nothing gets paired.", Cancel now the main key.
- [ ] Type the right code. **Expect, both:** "Paired with …" and a notification "Paired with …"; then the drop zone with the other Connected. Details on each: "Paired with …" (key … as the detail).
- [ ] **Ignore:** remove the pairing again, press **Pair** on the Mac, and **Ignore** on the PC. **Expect, PC:** "Ignored MacBook Pro (192.168.1.…). Nothing was paired." at the bottom, and its nearby screen no longer pushes Pair. **Expect, Mac:** nothing changes for 2 minutes ("Asking Desk PC to pair"), then "No answer from Desk PC within 2 minutes. Nothing was paired." with **Pair again**. The Mac never learns that Ignore was pressed. Pressing **Pair** again within a minute of Ignore: the PC isn't asked at all.
- [ ] **A code nobody types:** Pair, Show code, then wait 2 minutes. **Expect, both:** "The code expired after 2 minutes. Nothing was paired." and what to do next.
- [ ] **Cancel** on either side while the code is shown: nothing is paired; the other side says "… cancelled pairing".
- [ ] **Three wrong codes** in one go: "… 3 times. Nothing was paired." on the Mac, "The code was typed wrong 3 times on MacBook Pro" on the PC.
- [ ] Quit SeamDrop on both, open both again.
- **Expect:** they reconnect by themselves (no code), Connected within a few seconds.

## 4b. Pairings made before the update keep working (Mission 04 §2)
- [ ] With 0.3.x installed and paired on both, update both to the Mission 04 build (test 1). **Expect:** they connect **without** pairing again; Settings → Paired devices lists each other as before.
- [ ] Update only one of them. **Expect:** that one says "Update SeamDrop on …: it runs an older version that can't talk to this one" (the versions can't talk until both are updated); nothing is unpaired.

## 5. 10 GB file and 5,000 files, both directions, verified
For each of the four transfers below: drop it on the sender's window (it goes into the send list), press **Send**, then click **Accept** on the receiver.
- [ ] Mac → PC: `big10g.bin`
- [ ] PC → Mac: `big10g.bin`
- [ ] Mac → PC: the `many` folder
- [ ] PC → Mac: the `many` folder
- **Expect:** progress with speed and time left; at the end "Received from …" and "Sent to …". Details on both sides shows `blake3 ok`. The receiver has `Downloads\SeamDrop\big10g.bin` (or `many` with 5,000 files; Windows: right-click → Properties shows 5,000 files). Nothing named `.seamdrop-incoming` is left inside `Downloads/SeamDrop`.
- Optional extra check: Mac `shasum -a 256 ~/Downloads/SeamDrop/big10g.bin` vs PC `Get-FileHash $HOME\Downloads\SeamDrop\big10g.bin`: same value as the original.

## 6. Network changes: it reconnects by itself, no code
Paired and Connected before each step. "Reconnects" means the top of the window says **Connected** again on both; Details shows `net …` lines explaining what happened.
- [ ] **Mac sleeps:** Apple menu → Sleep, wait 2 minutes, wake it. **Expect:** Connected again within about 15 s of waking (Details: `woke up after about 2 min`).
- [ ] **Mac switches Wi-Fi networks:** join another network (e.g. your phone's hotspot). The PC shows the Mac as not reachable. Join your home Wi-Fi again. **Expect:** Connected again within about 10 s of rejoining (Details: `network changed  Wi-Fi … → Wi-Fi …`).
- [ ] **The PC gets a new address:** restart your router (both computers usually get new addresses), or on the PC run `ipconfig /release` then `ipconfig /renew` in an administrator Command Prompt. **Expect:** Connected again within about 30 s of the network being back. Paired the whole time: no code asked.
- [ ] **Unplug the PC's network lead from the router** for a minute, then plug it back in. **Expect:** same as above.

## 7. Transfers pause and continue by themselves (Mission 03)
Use `big10g.bin` (10 GB) so there's time. Each case: when it's done, check Details shows `blake3 ok` on both sides and nothing named `.seamdrop-incoming` is left in the receive folder. Optional exact check: `shasum -a 256` on the Mac vs `Get-FileHash` on the PC.
- [ ] **Wi-Fi off for 30 seconds.** Send `big10g.bin` from the PC to the Mac. At about 30 %, turn the Mac's **Wi-Fi off**, count to 30, turn it back on.
- **Expect, both:** "Connection interrupted. Waiting for it to come back…" under the bar, then (within about 30 s) **"Paused: lost connection to Desk PC"** / **"…to MacBook Pro"**, "Will continue when it’s back.", with what's done so far (e.g. "3.1 GB of 10.7 GB · Paused"). The tray/menu bar says "Paused at 30% · waiting for …". When Wi-Fi is back: connected again by itself, briefly "MacBook Pro is back · Checking the … that already arrived" (the bar says Checking…), then the bar carries on **from about 30 %, not from 0**, with no new question on the Mac. Details: `pause …`, then `resume … continuing from 30 %`.
- [ ] **Close the lid.** Send from the Mac to the PC; at about 40 % close the Mac's lid for a minute, then open it. **Expect:** the PC shows Paused within about 30 s; after the Mac wakes, both carry on from about 40 % by themselves.
- [ ] **Quit the app.** Send from the Mac to the PC; at about 50 %, quit SeamDrop on the **PC** (tray → Quit SeamDrop). **Expect, Mac:** Paused. Open SeamDrop on the PC again. **Expect:** the PC starts with the paused transfer showing, and it carries on from about 50 %. Repeat with quitting on the **Mac** (the sender).
- [ ] **Restart a computer.** As above, but restart the PC at about 50 %. **Expect:** after logging in and opening SeamDrop (or automatically, with Open at login), it carries on.
- [ ] **A file changed while paused.** Send a folder with a few big files from the Mac; pause it (quit SeamDrop on the PC). On the Mac, edit (save) the file that was in the middle. Open SeamDrop on the PC. **Expect:** it carries on; the finished screen on the Mac says "“…” changed on this Mac while the transfer was paused, so it was sent again from the start." The PC gets the new version.
- [ ] **Cancel while paused.** Pause a transfer (Wi-Fi off on the Mac). On the PC press **Cancel**. **Expect, PC:** it asks first: "Stop receiving? What has arrived from MacBook Pro is removed…" with **Keep waiting** and **Stop receiving**. **Keep waiting** changes nothing. Press Cancel again, then **Stop receiving**. **Expect, PC:** "Cancelled · You cancelled it. What had arrived from MacBook Pro was removed.", and nothing partial is in Downloads. Turn the Mac's Wi-Fi on. **Expect, Mac:** "Desk PC cancelled. Your files are still on this Mac; nothing was saved on Desk PC.", with **Send again**.
- [ ] **Send again.** On the Mac's stopped screen press **Send again**. **Expect:** the same items are offered to the PC again, without picking them.
- [ ] **Cancel while sending.** During a transfer, press **Cancel** on the Mac. **Expect:** "Stop sending? Your files stay on this Mac; the part that arrived on Desk PC is removed." **Keep sending** carries on; **Stop sending** ends it with "Cancelled" and **Send again**.
- [ ] **Paused too long (optional, takes a day).** Pause a transfer and leave both computers on for 24 hours without reconnecting them. **Expect:** "Paused for more than 24 hours, so SeamDrop …" on both, and the partial data removed on the receiver.
- **If it starts again from 0 %,** or asks again, send both log files and say which case.

## 7b. Updates (Mission 03)
The public releases repo: https://github.com/andrew2grand-lang/seamdrop-releases (installers on the Releases page).
- [ ] **An older build updates itself.** Install the previous release (e.g. 0.3.0) on the Mac from the releases page (README steps). Publish a newer one (docs/RELEASING.md). Open SeamDrop on the Mac and wait (or Settings → About → **Check for updates**).
- **Expect:** within a minute of checking, a calm row under the header: **"SeamDrop 0.3.1 is ready"** with "What's new: …", **Restart SeamDrop to update** and **Later**. The menu bar menu says "Restart SeamDrop to update to 0.3.1". Press **Restart SeamDrop to update**: SeamDrop closes and opens again by itself; Settings → About says **SeamDrop 0.3.1**. Your pairing and settings are as before.
- **Known until the app is signed (docs/SIGNING.md):** macOS may ask again to find devices on your local network after the update, because an unsigned app's new version looks like a new app to it. Click **Allow**.
- [ ] Same on the PC. **Expect:** the administrator prompt (it's installed per machine), a short installer progress window, then SeamDrop 0.3.1 opens.
- [ ] **Never during a transfer.** With an update ready, start sending `big10g.bin` and press **Restart SeamDrop to update**. **Expect:** "SeamDrop restarts to update when the transfer finishes" (no restart); when the transfer ends, SeamDrop restarts into the new version. **Not now** cancels that.
- [ ] **Later.** Press **Later**. **Expect:** the row goes away and stays away for that version; Settings → About still offers **Restart SeamDrop to update**.
- [ ] **Offline.** Turn Wi-Fi off, Settings → About → Check for updates. **Expect:** "Couldn't reach the update server. Check the internet connection; SeamDrop tries again later." Nothing else changes.
- [ ] **Install updates automatically off.** Untick it, Check for updates with a newer release out. **Expect:** "SeamDrop X is available" with **Update and restart**; nothing was downloaded before you pressed it.

## 7c. Shared clipboard (Mission 03)
- [ ] **Text, Mac → PC.** On the Mac copy a sentence from Notes, then press **Send clipboard** in SeamDrop (or ⌃⌥⌘C anywhere). **Expect, PC:** a notification "Clipboard from MacBook Pro" / "“…” — ready to paste."; Ctrl+V in Notepad pastes it. The PC's window also says "Clipboard from MacBook Pro: “…” — ready to paste with Ctrl+V." The Mac says "Sent to Desk PC (text, … bytes). Paste it there with Ctrl+V." Details on both: `clipboard … text, … bytes`, never the words themselves.
- [ ] **Text, PC → Mac** with Ctrl+Alt+Shift+C (from any app). Same result on the Mac.
- [ ] **Rich text.** Copy a bold, coloured line from Word or a web page on the PC, send, paste into Pages or TextEdit on the Mac. **Expect:** the formatting comes along. Paste into a plain-text field: the plain words.
- [ ] **Image.** Take a screenshot to the clipboard (Mac: ⌃⇧⌘4; PC: Win+Shift+S), send, paste into Paint / Preview → New from Clipboard. **Expect:** the same picture.
- [ ] **A password never arrives.** In 1Password, Bitwarden, KeePassXC or Apple Passwords, copy a password; press Send clipboard. **Expect:** "The app you copied this from marked it as private, so it wasn't sent. To send it anyway, paste it into the Shelf's text box." and nothing arrives on the other computer. Details says who marked it where SeamDrop can tell ("Not sent: 1Password marked it as private, as password managers do"), with the marker's name after it. With automatic sync on, copy a password: nothing arrives either. (Tell me which password manager you used; ones that don't mark their copies can't be detected: SeamDrop never guesses.)
- [ ] **A private browser window (Mission 04 §4.3).** On the PC, copy a sentence in a Firefox **private window** (or Tor Browser), press Send clipboard. **Expect:** the same "marked it as private" message; Details: "Not sent: Firefox marked this copy as private, as it does in private windows (Tor Browser always does)". The same sentence copied in a normal Firefox window goes through. Then paste the private copy into the **Shelf's text box** and press Send: it arrives.
- [ ] **Empty / files.** Clear the clipboard (copy nothing) and press Send clipboard: "The clipboard is empty. Copy something first." Copy two files in Finder or Explorer and press **Send clipboard** in the window: "2 files on the clipboard · **Send them to Desk PC**"; press it: an ordinary file offer arrives. Copy files and press the **shortcut** instead: they're sent straight away ("Sending 2 files from the clipboard to Desk PC").
- [ ] **The Shelf's text box (Mission 04 §4.1).** Open the Shelf, type a line with an emoji and some other script (日本語), press **Send** (or Return). **Expect:** it lands on the other computer's Shelf, and on its clipboard unless that computer set this one to **Shelf only**. This computer's own clipboard is untouched.
- [ ] **Stress, by hand (Mission 04 §4.5).** With automatic sync on: copy ten things quickly one after another: the other computer ends with the last one and nothing bounces back. Copy rich text from Word or Pages, and an image from a web page: they arrive whole. Send clipboard while a big file is moving: it arrives at once and the file carries on. Quit the app you copied from, then paste on the other computer: still there. Put the other computer to sleep and copy: nothing is lost on this one; it says the other isn't connected if you press Send clipboard.
- [ ] **Huge.** Copy a 40 MB screenshot or a very long text and send. **Expect:** "…too big for a clipboard, so it’s being sent to Desk PC as a file instead (Clipboard image.png)", and the other computer gets an ordinary file offer.
- [ ] **Automatic sync needs both computers.** Settings → Clipboard → **Sync the clipboard automatically** on the Mac. **Expect, Mac:** a pill "Sync: waiting for Desk PC"; nothing syncs yet (copy on the Mac: nothing arrives on the PC). **Expect, PC:** a row "MacBook Pro asks to sync the clipboard" with **Turn on** and **Not now**, and a notification saying the same. Press **Not now**: off on both (the Mac's box is unticked). Ask again from the Mac and press **Turn on** on the PC: both windows show **Clipboard sync on**, the tray says "Clipboard sync on". Copy on the Mac, paste on the PC within about a second; then the other way. Nothing bounces back (the received list grows by one per copy). Turn it off on the PC: off on both.
- [ ] **Offline.** Quit SeamDrop on the PC and press Send clipboard on the Mac: "Desk PC isn’t connected right now."
- [ ] **Shortcut.** Settings → Clipboard → Change… and press a new combination; it works from any app. Try one another app uses: SeamDrop says so and keeps the old one.
- [ ] **History.** The **received** button under the drop area (e.g. "4 received") opens "Clipboard from …": Copy puts an item back, **Clear list** empties it. Quit and reopen: the list is empty (it's kept in memory only).

## 8. "Files from …": Ask every time, Always accept, Never (Mission 02)
There are no Send / Both / Receive keys any more. Each computer decides, per paired device, what happens to files from it: Settings (gear) → Paired devices → **Files from MacBook Pro**.
- [ ] **Updating from Mission 01:** before installing the new build, note the PC's old settings (its role key, and whether "Always accept" was ticked). After updating, open Settings on the PC. **Expect:** "Always accept" ticked before → **Always accept**; the PC set to **Send** before → **Never**; otherwise **Ask every time**. Same on the Mac.
- [ ] **Ask every time** (the default) on the PC. On the Mac drop a file and press **Send**. **Expect:** the PC asks ("MacBook Pro wants to send"); Accept works.
- [ ] Set it to **Never** on the PC. On the Mac drop a file and press **Send**. **Expect:** the Mac says **"Desk PC doesn’t accept files from this Mac"** and "On Desk PC, open Settings and set “Files from MacBook Pro” to Ask every time or Always accept. Nothing was sent; it sends as soon as that changes." The PC shows nothing new (Details on the PC may say `refuse … set to Never`). Nothing arrives in Downloads/SeamDrop on the PC.
- [ ] Still on the PC, switch back to **Ask every time**. **Expect:** the offer arrives on the PC by itself within a couple of seconds.
- [ ] Set it to **Always accept**, send again. **Expect:** no question on the PC; "Accepted automatically" while it runs.
- [ ] Never only affects files coming *in*: with the PC on Never for the Mac, send from the PC to the Mac. **Expect:** it works as usual.
- [ ] Quit SeamDrop on the PC and open it again. **Expect:** the setting is as you left it.
- [ ] Also try **"Always accept from MacBook Pro"** on the PC's accept screen: ticking it there and pressing Accept changes the setting to Always accept.

## 8b. A tiny file still arrives visibly (Mission 02)
- [ ] With the PC on **Always accept**, send a very small file (a few KB) from the Mac.
- **Expect, PC:** no progress bar flashing by. For about a second the window says "Receiving from MacBook Pro" with the orange light filling the window edge, then "Received from MacBook Pro" with the arrival flash. **Mac:** the blue light runs round the edge for about a second, then "Sent to Desk PC".
- [ ] Same with **Reduce motion** on (macOS: System Settings → Accessibility → Display; Windows: Settings → Accessibility → Visual effects → Animation effects off). **Expect:** the same order, with a still lit edge instead of moving light, and a gentle pulse when it lands.
- [ ] A big file still shows the progress bar after a moment, as before.

## 9. Windows network set to Public
- [ ] On the PC: Settings → Network & internet → Ethernet → your network → **Public network**. Restart SeamDrop on the PC.
- [ ] Open Settings (gear) → **Connection check** on the PC.
- **Expect:** a line like *"Network" is a Public network, and SeamDrop is allowed there*, plus Windows Firewall allows SeamDrop. Sending both ways still works.
- [ ] Optional, to see the failure path: Windows Security → Firewall & network protection → Advanced settings → Inbound Rules → right-click **SeamDrop** (both) → Disable. The connection check should say Windows Firewall has no rule for SeamDrop, with a **Fix it** button, and the PC still reaches the Mac (it connects out). Press **Fix it** and click **Yes** on the Windows question. **Expect:** "Fixed. Windows Firewall allows SeamDrop again." and, within about 15 s, the check passes. (Fix it replaces the disabled rules with new ones.)
- [ ] **A Block rule (from pressing Cancel on Windows' question).** In PowerShell as administrator: `New-NetFirewallRule -DisplayName "SeamDrop block test" -Direction Inbound -Action Block -Program "C:\Program Files\SeamDrop\seamdrop.exe"` (use the path SeamDrop is installed at). **Expect:** the connection check shows "A Windows Firewall rule blocks SeamDrop" with **Fix it**. Press it, answer **No** on the Windows question: "Nothing changed: the administrator question was answered No." Press it again and answer **Yes**: "Fixed…", and the block rule is gone (`Get-NetFirewallRule -DisplayName "SeamDrop block test"` finds nothing).

## 10. Window closed: notification, then the accept window
- [ ] On the PC close SeamDrop's window (the ✕). It stays in the tray. From the Mac, send a file.
- **Expect:** a Windows notification "MacBook Pro wants to send"; the tray icon gets an orange dot. Clicking the notification opens a small window with **Accept / Decline**. (Notifications only work in the installed build.)
- [ ] Same on the Mac: close the window (it stays in the menu bar), send from the PC. A macOS notification appears (allow notifications if asked); clicking it opens the accept window. The menu bar item also has **Review incoming files…**.

## 11. An awkward name arrives safely
- [ ] Send `Résumé: Q3?.pdf` from the Mac to the PC.
- **Expect:** on the PC it's saved as **`Résumé_ Q3_.pdf`**. The done screen says "1 name changed so it works on Windows." Details on the PC shows `rename Résumé: Q3?.pdf → Résumé_ Q3_.pdf  ‘:’ and ‘?’ aren’t allowed in Windows names`.

## 12. The send list: collect, then send in one go
- [ ] On the Mac, collect things from different places without sending: drop two files from the Desktop, press **Add a folder** and pick a folder from Documents, drop another folder, and drop a file **with the same name** as one already in the list but from another folder (e.g. two different `notes.txt`).
- **Expect:** nothing is sent yet. "Ready to send" lists each item with its size (folders show "Counting…" for a moment, then their file count), and the total under the title. A shortcut/alias shows "Can't be sent" and doesn't count.
- [ ] Remove one item with its ✕. Press **Send**.
- **Expect:** the PC gets **one** offer listing everything; after Accept, everything arrives together. The second `notes.txt` arrives as `notes (2).txt` (nothing overwritten, nothing merged).
- [ ] While a big transfer runs, drop more files on the sender's window. **Expect:** "1 more item waiting in the send list for when this is done." When it's done and you press OK, the list is there with those items, ready for **Send**.
- [ ] **Clear** empties the list without sending anything.

## 13. Disconnect and Connect (stays paired)
- [ ] Paired and Connected. On the Mac open Settings → Paired devices → **Disconnect**.
- **Expect, Mac:** "Disconnected from Desk PC" with a **Connect** key; nothing moves or searches. **Expect, PC:** after a moment it isn't connected, and its Connection check says "MacBook Pro disconnected from this computer" with "On MacBook Pro, press Connect".
- [ ] Quit and reopen SeamDrop on the Mac. **Expect:** still "Disconnected", no code, no searching.
- [ ] Press **Connect**. **Expect:** Connected again on both within a few seconds, no code.
- [ ] Turn the PC off, wait for "Desk PC isn't reachable" on the Mac, press **Disconnect** there. **Expect:** the Mac stops looking (no moving parts), and Connect brings it back once the PC is on.

## 14. Speed on Wi-Fi, against LocalSend
Same setup as always (PC on Ethernet, Mac on Wi-Fi), the Mac in the same spot every run, nothing else downloading. After each 10 GB transfer, Details shows a line like `speed  middle 80 %: 61.4 MB/s over 133.5 s` (the brief's measure: the middle 80 % of the transfer). Note the receiver's number.
- [ ] Mac → PC: alternate SeamDrop and LocalSend with `big10g.bin`, 3 runs each. For LocalSend, time it with a stopwatch from accept to done and divide 10,240 MB by the seconds.
- [ ] PC → Mac: the same.
- **Target:** in each direction, SeamDrop's median ≥ 90 % of LocalSend's.
- [ ] The 5,000-file folder: note the time. (There's no round trip per file: in the automated tests, 2,000 files over a link with a 50 ms round trip take under 10 s; one round trip each would take 100 s.)

| Run | Mac → PC SeamDrop MB/s | Mac → PC LocalSend MB/s | PC → Mac SeamDrop MB/s | PC → Mac LocalSend MB/s |
|---|---|---|---|---|
| 1 | | | | |
| 2 | | | | |
| 3 | | | | |
| median | | | | |

## 15. 3–4 computers (Mission 04 §3)
Any mix of Macs and PCs on the same home network, all updated, all paired with each other (pair each new one from a computer that already has the others: Settings → Paired devices → **Pair another computer**).
- [ ] **The window with several devices.** **Expect:** the header says "3 devices · 3 connected", and a strip lists each device with a tick and its status (blue dot Connected, ring Connecting, orange Not reachable). Untick one: the drop zone says where files go now ("They go to Desk PC and MacBook Air"). Quit SeamDrop on one: its status changes there within a few seconds; nothing else moves.
- [ ] **Send to two at once.** Tick two devices and drop a 1 GB file. **Expect:** two rows, one per device, each with its own bar, percentage and time left; both finish; each receiver asks first (unless set to Always accept).
- [ ] **One at a time per device.** While a transfer to Desk PC runs, send something else to Desk PC. **Expect:** "Desk PC is busy with another transfer. Send this when it's done (one at a time per device)." Sending to another device works at the same time.
- [ ] **Offers from two devices at once.** Send to the same computer from two others at about the same time. **Expect:** the accept window shows one, "1 of 2: the next one shows when you answer this one"; Return accepts, Esc declines.
- [ ] **A drop with two transfers paused.** Two transfers running to two devices; turn this computer's Wi-Fi off for 20 s. **Expect:** both pause and both carry on when it's back. Quit and reopen SeamDrop while both are paused: both are still there, paused, and carry on.
- [ ] **The clipboard with three.** Turn on clipboard sync with two of them (each has to agree). Copy on one: it arrives on the other two once; nothing bounces around. **Pause clipboard sync** from the tray (1 hour): nothing goes either way from this computer; the others still sync with each other.
- [ ] **Remove one.** Settings → Paired devices → **Remove** on one. **Expect:** it says what that means first; afterwards that device says this computer removed it, and the others are unaffected.

