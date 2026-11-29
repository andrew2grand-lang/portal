# Review 07: fresh eyes on Ithmo 0.6.0-beta.1

Three reviewers (subagents) saw only the built app's 310 screenshots
(`docs/screens/m07`), the Help text, and one line: "Ithmo moves files and your
clipboard between your computers, and keeps a shared Shelf." They did not see the
mission, the plan or the decisions.

- **N**: a non-technical person with two laptops (first launch, pairing, sending,
  pausing, finding the file, the Shelf).
- **Dev**: a developer moving keys and snippets between a Mac and a PC all day.
- **Des**: a designer checking that every screen looks like one calm app.

Nobody rated anything "blocks use". Every point below that was rated "confuses"
or "looks broken" was either fixed and re-checked with fresh screenshots, or is
explained under "Not changed". Re-checked screens are in `docs/screens/m07`
(taken again after the fixes).

## Fixed (rated "confuses" or "looks broken")

| # | What the reviewers saw | Who | Fix |
|---|---|---|---|
| 1 | Words and buttons cut off at the bottom of the card, with nothing to say the card scrolls. Worst at the smallest window: the pairing request's Ignore / Show code buttons, the fix on "still looking", Cancel on "doesn't accept files". | N, Dev, Des | A centred screen whose words don't fit now docks its buttons under the scrolling part, so they are always in view. A card that scrolls shows a longer fade and a thin line above the buttons. At the smallest window, the ring is smaller and centred screens drop their big icon tile, so most fit with no scrolling. |
| 2 | Help said pairing turns on "files come in by themselves" and a shared Shelf, but Settings → Devices showed Ask / Shelf off, and the empty Shelf said "Only on this computer". | N, Dev | The screenshots' demo data still had the old defaults. It now matches what a new pairing really gets (Always accept, Shelf shared). The app itself was already right. |
| 3 | Help said a paused transfer waits forever; other screens said 24 hours; the Paused screen said nothing. | N | The app ends any pause after 24 hours. Help and the Paused screen now say so ("What's done is kept for 24 hours"). |
| 4 | Too many words for one thing: Continue, Resume, Stop for now, Disconnect. | N | "Continue" is now "Resume" everywhere. "Stop for now" is now "Disconnect", the same word as in Settings. |
| 5 | First launch didn't say Ithmo must be on the other computer too. | N | "Install and open Ithmo on your other computer too, on this network." (No download link: the website isn't confirmed yet.) |
| 6 | Help said "your Downloads folder"; the screens said Downloads/Ithmo. | N | Help now says Downloads/Ithmo, and what each Received files option does. |
| 7 | The lock banner said "three wrong codes"; Help agreed; so did the reviewer's fear of locking themselves out. | N | The app really locks after ten wrong codes (three per code). Banner and Help now say that. |
| 8 | Shelf: placeholder suggested photos; the lock key looked the same on and off; no way to hide a revealed item. | N, Dev, Des | Placeholder "Paste or type text to keep…", line "Text you keep, on your computers." The lock key turns dark when on. A Hide key appears after Reveal. |
| 9 | Help said a private copy is skipped "and nothing is said", and "Send clipboard sends to the ticked computers" (there are no ticks on Clipboard). | Dev | Help now says pressing Send clipboard explains why a private copy wasn't sent, and that it goes "to the computers you send to (Change chooses them)". |
| 10 | Resuming showed "Paused" in the header; "Paused" had a green dot on some screens, orange on others. | N, Des | The header says "Resuming…" with a hollow dot; "Paused" always has the orange dot. |
| 11 | Disconnect and Remove… weren't explained. | N | Each has a line under it: "Stays paired; Connect brings it back" and "Unpair; you'd pair again with a code". |
| 12 | The "refused" screens looked like the plain Send screen. | N, Des | The screenshot never pressed Send. It now does, and shows the item that can't be sent and why. |
| 13 | A tab looked selected under Connect by IP. | N, Des | The mouse was resting there after the screenshot script's last click (a hover). The script now moves the mouse away first. |
| 14 | "Send to MacBook / Pro and Studio iMac" split a computer's name. | N, Des | A computer's name stays on one line. |
| 15 | Help's search icon floated above its box; topics ran into each other. | Dev, N, Des | The icon sits inside the box; each topic has space above it. |
| 16 | Disabled main buttons (Add, Pair, Connect) still looked raised and ready. | Des | Disabled buttons are flat and sunken with grey words. |
| 17 | "OK" looked like an icon tile. | Des | A button with a word is never square (minimum width). |
| 18 | A browser triangle on "Show the 2 items left out". | Des | The app's own chevron. |
| 19 | Studio iMac drawn as a laptop, Old Laptop as a desktop; "Select all" shown with everything ticked. | Des, N, Dev | The icon follows the name when it says (iMac, Mac mini, PC → desktop; Book, Laptop → laptop). "Select all" shows only when it would tick something. |
| 20 | Pair another computer and Connect by IP had both ✕ and Done / Cancel. | Des | One way out (Done or Cancel); Esc still closes. |
| 21 | "Recent · See all" heading over no rows at small sizes. | Des | A short card shows one Recent row; shorter still, just a "History" link. |
| 22 | "Skip system files" didn't say what it skips. | Dev | "Like .DS_Store and Thumbs.db; never your own files." |
| 23 | "Return accepts" on Windows. | N, Des | "Enter accepts" on Windows. |
| 24 | At narrow sizes, Pair and Cancel dropped under their rows. | N, Des | A row's single button stays on the right; several buttons wrap under the words, lined up with them. |

## Not changed (rated "confuses" or "looks broken"), and why

| What | Who | Why |
|---|---|---|
| Automatic sync also sends what you copy in a terminal or code editor (they don't mark copies private). An "apps never to sync" list, or a "send as private" shortcut. | Dev | A new feature, so the owner decides. Today: sync is off until you switch it on, and Help says what it sends. |
| On a Mac, the Shelf's key is a file any app running as you can read. Use the Keychain. | Dev | Known and written in Help. Keychain storage asks macOS for permission prompts, so the owner decides. |
| Show which computers get each Shelf item; wipe Shelf items from a removed computer. | Dev | New features. The Shelf line already says who it's shared with. |
| IP addresses on the first screens. | N | Kept on purpose: before pairing, the address is how you tell your computer from a stranger's with the same name. |
| "1 name changed" doesn't say which. | N, Dev | It does, one click away ("Show the 1 changed name"); it was below the fold, which fix 1 now makes visible. |
| The sending title is the item moving now, not "Site photos and 2 more". | N | By design (board 03): the line under it gives the whole send. |
| Pause and Resume on each row when several transfers run. | N | Not in this mission's scope; each transfer's own screen has Pause. Listed for next time. |
| One navigation model for every secondary page (Back vs ✕ vs Done). | Des | A design decision beyond a fix; the doubled ways out are gone (fix 20). For the owner. |
| The sync switch stays on while sync is paused. | Des | It is on, and paused until restart; the line under it says so. |
| An unreachable computer stays ticked. | Des | On purpose: files wait for it, and the Send screen says it isn't connected. |
| The accept window has no frame. | Des | It has the system title bar with "Ithmo"; the screenshots show only the page inside it. |
| Two result layouts (Done with a list vs. short centred results). | Des | Screens with a list need their buttons docked; short ones keep the board-08 centred group. |
| Button sizes and roles (small Pair / Fix it in rows; Cancel dark on one screen). | Des | Row actions are small by the restyle boards; a full button-role pass is for the owner. |
| Banners wider than the card; the pink locked banner. | Des | Matches the restyle's notice style; listed for the owner's next look round. |
| Paused ring smaller than sending ring; the dots in the ring. | Des | The small paused ring is board 03; the dots are the thinking orb the brief says to keep. |
| The raised gear among flat Windows caption buttons. | Des | Board 09/10 put the gear there as a key; for the owner. |
| Ragged right-hand columns. | Des | Listed for a polish pass. |

## Rated "annoys" or "nice to have" (listed, not changed)

- Recently received has no per-row ✕ or Clear; private rows look alike (Dev).
- The Shelf has no search, order or expiry; long items can't be expanded (Dev).
- History: Send again only to the same computer; no single-entry delete; relative times only; clipboard sends not logged (Dev).
- Right-click Send with Ithmo opens the chooser over the files; on Windows 11 it's under "Show more options" (Dev).
- A copy made while the other computer is away isn't sent later, silently; "Pause until restart" is vague (Dev).
- The shortcut shown as symbols only; written three ways (N, Des).
- Jargon in Settings: test builds, technical log, the ">_" icon on Details (N).
- No Show in Finder on Recent rows (N).
- No "?" on the main window; the update dot is small (N).
- Repeated lines ("Automatic sync is off." above the Off switch; About's update line) (Des).
- Empty-looking Settings tabs; loose buttons under cards; no Shelf empty state (Des).
- Two focus colours; monospace placeholder; Details layout (Des).
- Six-computer header: four tiles clip each other (Des).
