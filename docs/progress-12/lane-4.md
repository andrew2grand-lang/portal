# Lane 4: Clipboard and pop-up

Branch `mission-12-clipboard`. Brief and plan: see `docs/PLAN-12.md`.

## Items

| Item | State | Cause (file and line) | Proof (test, run, what it was tried on) |
|---|---|---|---|
| 24 passwords from browsers | built; real browsers on GitHub's Windows agree; **the Mac run is ready for the main session** | `clip.rs` `gate` knew two things only: a private mark, and a list of password apps. Edge marks nothing on its page with the passwords, and Chrome nothing in its own window | see below |
| 38 the pop-up always dark | built; the checks and the walk hold it now | `popup/mod.rs` asked `effective_dark` and the page asked the computer; both are gone, and its colours stand once in `tokens.css` | `windowConfig.test.ts`, `tokens.test.ts`; `scripts/popup.mjs` "always dark: the same picture, dot for dot" (light and dark computer, and a change while it's up); `walk/popup.mjs` with Ithmo light and dark |
| 25 60 px above | built | `popup/place.rs` `ABOVE` was 48 | `place.rs` test; `walk/popup.mjs` measures it on the real desktops, with the taskbar and the Dock shown and hidden. 125 and 150 %: the number is in logical pixels, the walk runs at 100 % |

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
- **For the Mac run:** `mac.yml` has it as a step of `look-mac` (Chrome, Edge, Firefox and Safari); its table is in the step's log, the
  names of all formats in the artifact `browser-markers-mac`. It ends red if a copy goes or stays that shouldn't. What Firefox puts there on a Mac
  isn't known before that; until then Firefox on a Mac is as it was (it marks its own Copy password).
- **What can't be told:** a password on a web page; on a Mac, one from Chrome's own window when another app is in front within half a second
  (macOS doesn't say who copied, only who is in front, and Ithmo asks nothing more about the desktop, DECISIONS 657).

## Decisions (the main session numbers them in DECISIONS.md)
- 24: Firefox on Windows is told apart the same way as Chromium's browsers | it says the page for every copy from one (measured)
- 24: `blob:`, `view-source:` and a reader's view count as the web page they show; every other kind of page, extensions' too, stays | in doubt private wins; password managers' extensions copy from such a page
- 24: a copy without a page and without words (a picture the browser took itself, like Edge's Web capture) stays as well | the brief's rule to the letter; one press on Send anyway
- 24: a web address with a name and a password in it (`https://name:password@…`) stays | it is one
- 24: words that a Mac's own text system put there go, though a browser is in front half a second later | nobody who copies in Notes and goes on to Chrome is to read "It may be a password from Chrome"
- 24: what Ithmo held back itself is said as what it is: "It may be a password from Edge", never "Edge marks copies as private" | it doesn't
- 24: Help says "A password on a web page looks like any text, and goes"; for the room (3,000 letters at most) "Clipboard sync turns it on or off." went | the switch says that itself
- 38: the light colours of the pop-up are gone from `tokens.css`, not only unused | "The light form goes"

## Needs the owner
- 24: pictures that a browser takes itself (Edge's Web capture) say "Not shared" now. Should they go?

## For the next one who carries on
- Scripts that aren't in the repo aren't needed for anything.
