# Restyle: Portal's structure and keycaps, the fresh white look

**What this is:** a **look-only restyle** of the desktop app to match the owner's approved boards in `boards/`. It's not Mission 06 or 07. **No technical fixes, no rename, no new features, no protocol or Rust changes.** The only things removed are settings the owner cut (§4).

The owner's verdict on the cream design pass: the buttons went flat and 2D, things sat out of place, and there was too much empty space. He prefers the **original Portal look** (`boards/00-portal-original-reference.png`). The new boards are that look, calmer and tidier.

---

## 0. How to work

1. **Start from `main`, not `design-pass`.**
   - `main` still has the original look, the keycap `Key` component and the white theme, and the boards are much closer to that.
   - Create a branch `restyle` from `main`.
   - Then bring over the saved-look files from `design-pass`, so they live on this branch too: `git checkout design-pass -- brand docs/design CLAUDE.md`, plus `src/styles/legacy` and `docs/screens/legacy` if they exist. Leave the cream styling behind.
   - Copy this pack's `boards/` to `docs/design/restyle/`.
   - Keep `design-pass` as it is (pushed, never merged). It's a record of the cream attempt.
2. **The old look stays safe.** The tag `look-seamdrop-0.5` and `CLAUDE.md`'s rules still apply.
3. **Work live.**
   - Run `npm run tauri dev` so the owner sees changes in the real app as you make them.
   - Use the browser mock (`npm run dev`, `/?mock=<scenario>&os=mac|win`) for states that are hard to reach for real.
4. **Look-only.** Change tokens, CSS, component markup and layout. Don't touch Rust, the protocol, discovery, update feeds or the app's name and identifier. If a board needs something that isn't visual, leave it out and list it.
5. **Easy to adjust.** Every colour, radius, shadow and glow lives in the tokens file, and components use only semantic tokens.
6. **Check against the boards.** Each board has an exact `.html` (open it for values) and a `.png`. Screenshot every screen in the app at the default size (552 × 780) and at the minimum size into `docs/screens/restyle/`, and compare them before you call a screen done.
7. **Don't ask questions.** Decide, write a one-line reason in `docs/DECISIONS.md`, and keep going.

---

## 1. The look

### 1.1 Colours: the original white theme
The light theme already in `main`'s `tokens.css` (the window ground, cool greys, the keycap colours) is the base. **Keep it.** These are the values the boards use:
- **Window ground:**
  - a cool white gradient from `#f8f9fc` through `#f6f3f8` to `#f2ecf4`;
  - a blue wash at the top left (`rgb(94 143 255 / .3)`), an orange wash at the bottom right (`rgb(255 148 82 / .3)`), a lilac wash at the top right, and a rose horizon at the bottom.
  - It's the same as today's `--window-ground`.
- **Cards:** white.
- **Text:** `#141824`, secondary `#4a5160`, labels `#656c7b`.
- **Lines and wells:** `rgba(20,30,60,…)` at low alpha.

### 1.2 Theme rules
- **Light only.** Hide the Appearance setting (§4). The dark tokens stay in the file, unused, so dark can come back later.
- **No yellow anywhere.** The owner dropped it.
- **The blue/orange glow appears only as a keycap's backlight**, under main actions.

### 1.3 Keycaps for every button
Use the existing `Key` component (cap, skirt, 2–3 px travel, drop shadow), as on the boards:
- **Main action on a screen** (Add files, Send clipboard, Pause, Accept, Pair, Connect):
  - `ink` (navy-black `#2b3142 → #161a25`), lit with the **dual blue/orange backlight glow** underneath.
  - **No LED dot.** The owner finds it weird: remove the LED from `Key` entirely.
- **Other buttons:** the plain white keycap.
- **Small buttons** (Copy, Put on Shelf, Pause 1 hour, Change…, Help/About/Advanced): `size="sm"`. Copy is `ink`, the others plain.
- **Press:** the cap travels down, as the component already does. Under reduced motion, no travel animation.

### 1.4 The window structure (same on every screen)
From top to bottom:
1. **Title bar:**
   - the small Ithmo mark (`brand/02-mark`, about 11 × 16) and the app name as today;
   - the **Settings** button as a small icon keycap, as on the boards.
   - **No big logo inside the window.**
2. **Device header:**
   - a white keycap-style **device tile** (56 px) with the OS icon;
   - the device name big (28 px, bold, tight tracking) with a **▾** that opens the device chooser;
   - under it, "Windows · Connected" (or the honest state) with a coloured dot;
   - on the right, the **Wi-Fi/Ethernet chip**, only if the app already knows the connection type.
   - **Several devices:** the header shows the target. With several targets ticked, it reads "3 computers". The ▾ menu lists the devices with ticks, as today's selection works, plus "Pair another computer". With only one paired device, no ▾.
3. **The segmented switch:** Send · Clipboard · Shelf, with icons. It's a sunken tray, and the active segment is a raised white cap. It replaces the header icons and any bottom nav.
4. **The stage card:**
   - a double-bezel card (a translucent white outer shell with a 6 px inset, and a white inner card with radius about 24) that fills the rest of the window;
   - each screen's content lives inside it: a bold headline (26 px), one short sub-line, then the content.
5. **The Details bar** at the bottom, as today.

---

## 2. The screens (boards)

| Board | Screen | Notes |
|---|---|---|
| 01-home | Send | Headline "Send to <device>". The drop well (sunken, dashed, two faint rings) holds the black keycap tile with a **white** file icon and its backlight. Then **Add files** (ink, lit) and **Add folder** (plain) side by side, then **Recent** (last 2–3 rows, "See all") only if the app already has that list; otherwise leave it out. The whole window still accepts drops. |
| 02-clipboard | Clipboard | "Copy here, paste there", a green dot and "Syncing with <device>". A dark panel with the big **Send clipboard** key and the shortcut as tiny keycaps. **Automatic sync** with a real on/off switch, not a checkbox plus "On". Pause keys underneath. **Recently received** rows with Put on Shelf and Copy. |
| 03-sending | Transfer | The gradient ring (`#4F6BFF → #B067E8 → #FF8A4C`) with the **real thinking orb** (64 px preset) inside it and the percentage under it. The dotted ball on the board is only a stand-in. Then the file name, "5.9 of 10 GB · to <device>", a sunken stats strip (Time left · Speed · Up next), and Cancel / **Pause**. Receiving is the same with "from <device>". |
| 04-incoming | Offer (in-app and the accept window) | "<device> wants to send you 3 files", "18 MB · saves to <folder>", the file list in a sunken well, Decline / **Accept**, "Return accepts · Esc declines". |
| 05-pair | Typing the code | Centred: "Type the code shown on <device>", six code boxes pressed into the card (the active one white with a black outline and a caret), Cancel / **Pair**. The computer that shows the code uses the same boxes, filled. No numpad on desktop. |
| 06-shelf | Shelf | "Shelf", "Things you keep, on your devices." A sunken text box, the **lock** key (private toggle) and **Add**. Rows: text, "<device> · time", **Copy**. Private rows show dots with a lock. **Hide the name field and the Share buttons** in the UI (keep the data). |
| 07-settings | Settings | Title "Settings" with **Done**. Grouped rows with small labels: This computer · <each device> (Incoming files as a small raised switch Ask / Always accept / Never; Clipboard sync and Shelf sharing as on/off switches; Remove) · Received files · Updates. **Help · About · Advanced** keys at the bottom. Checkboxes become switches. |
| 08-disconnected | Not connected, older version, blocked… | Centred in the card: the icon tile, a big title ("Disconnected"), one line, and one ink lit key (Connect / Try again). **No dead space** around a small floating pill. |

**States without a board** (busy, queued, done, paused, errors, nothing paired, Help, the Advanced page, mini mode): build them in the same language. Use the device header, a headline in the card, one short line, and keycaps. Done gets a big tick tile with the backlight.

**Text:** keep today's wording, except where a board shows a shorter version. No new explanatory text.

---

## 3. Fit and feel
- Nothing overlaps or clips at the default or minimum size. The overlap check must pass.
- **Reduced motion:** no key travel animation, no pulses, a still orb.
- **Glow:** static shadows and pre-blurred gradients only. Never animate `blur`.

---

## 4. Settings the owner removed
- **Device picture and colour** (`PictureChooser`):
  - Remove it from Settings.
  - Devices show their OS icon everywhere.
  - Leave the protocol and stored data alone (that cleanup is Mission 07). Just don't show pictures.
- **Appearance:** hidden. The app is light only.
- **Moved to Settings → Advanced:**
  - Connect by IP and Connection check;
  - "This computer's addresses".

  These are tucked away, not removed.
- **If you find other settings that look like leftovers, list them; don't remove them.** The owner decides.

---

## 5. Delivery
1. Run `npm test` and the overlap check locally. **No CI runs, no beta, no merge into `main`.**
2. Commit on `restyle` and push the branch. App builds only run on `main`, so it's a free backup.
3. **Install on this Mac:**
   - Run `npm run tauri build`.
   - Quit the running app, replace the installed app with the new build, and relaunch.
4. **The final message:**
   - what changed, screen by screen;
   - the screenshot folder;
   - anything left out (for Mission 07);
   - a short numbered look-check for the owner (under 10 minutes), to do in the installed app.
