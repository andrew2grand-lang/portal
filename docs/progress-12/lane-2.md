# Lane 2: The connection

Branch `mission-12-connection`. Brief and plan: see `docs/PLAN-12.md`.

## Items

| Item | State | Cause (file and line) | Proof (test, run, what it was tried on) |
|---|---|---|---|
| 35 A send thrown away when connections change | done, 27 Dec | `node/links.rs`, `keep()`: "over there it's this one" from any program with the key moved a send to the newest connection after 1 s, and `on_link_use` obeyed any of them. The program there didn't know the transfer; its "unknown" was the end (`node/resume.rs`, `paused_ended_there`), and `tell_ending` told the right one "cancelled by a person", which deleted what it had. In the PC's log at 10:06:24: five connections lost and made again within 0.3 s. Found on the way: with the doubled side deciding, the used connection went back and forth between the programs without end while nothing ran. | Red: 14 cases of `tests/two_links.rs` on the core as it was: 12 failed with "no longer has this transfer" or "cancelled", 2 passed (this Mac, 17:28). Green: `tests/two_links.rs`, 32 of 32: on Linux four times over (run 52147085131), CI on real Windows (52146326868). In it: a gigabyte while a second program with the same key connects ten times, whichever side decides, both ways; "unknown" for ten seconds and a receiver that asks meanwhile; a silent one replaced within 2 s. The outage table with this core: 30 of 30, CI on real Windows (52142613495). Beta.5 beside it: `old_version` 4 of 4, outage cases 12a to 12d (loopback between processes, this Mac). Several Ithmos on one real PC: untested on real hardware. |
| 5 Reconnecting, and a key for it | written, not proved yet | `transfer/shown.rs`: "Reconnecting" stood for a minute, then "Still looking … Is it awake …?", and "asleep, or closed there" was one state. | |
| 5b A goodbye shown as a loss first (outage case 8b, 1 of 20 on Windows) | written, not proved yet | `node/links.rs`, `silent_for`: a connection that had closed, but whose closing wasn't read yet, was left out, so for a moment nothing had been heard for hours. | |
| 4 Pause and Resume flicker while nobody answers | written, not proved yet | `transfer/shown.rs`: Resume always began with "moving", and only the next look a second later saw that nobody was there. | |
| 12 "Asleep or off" isn't always true | written, not proved yet | `src/window/deviceWords.ts`: one word for whatever can't be reached; the core didn't say why. | |
| 21 A shut Mac that shows as there | written, not proved yet | macOS tells apps like this one neither of a wake with the lid shut nor of its end: 108 wakes in the log, "going to sleep" twice. So no goodbye went out, and `node/netwatch.rs` counted each as a real wake: a try a second for 20 s. That's the 863 tries. | |
| 14 Any network will do | written, not proved yet | (words) | |
| 13 An address changes | written, not proved yet | no fault | |
| 42 The log holds a day | written, not proved yet | `node/attempts.rs` and the hourly lines in `node/mod.rs` measured with a clock that stands still while a Mac sleeps: with its lid shut, "ten minutes" were an hour. | |
| 2 Reconnecting after a drop | written, not proved yet | see "Item 2, point by point" | |
| 43 A send that starts slowly | written, not proved yet | not known; the log now says band and link speed | |

### Item 2, point by point

- **The goal** is counted from when the two computers can reach each other, not from when the Wi-Fi is back: `tests/outages.rs`, `docs/MANUAL-TESTS.md`. (The outage tests always measured it that way.)
- **Do Ithmo's own tries start macOS's 20 s?** By the log, yes: "host is down (64)" stands there 493 times for an address that only Ithmo tried, and macOS says that without asking only after about five questions nobody answered. So on a Mac, after a change of network, the broadcast and the mDNS question go first, and an address is tried on a sign of the computer, on a press, or after 3 s. The test on a real Mac is written and hasn't run: `tests/system.rs`, `five_unanswered_tries_make_a_mac_send_nothing_for_twenty_seconds` (ignored; `check.yml`'s Mac runs it). If it says no, take `careful` out of `node/effort.rs`.
- **IPv6 on the PC:** none of its 56 connections was over IPv6, it never told of an IPv6 address of its own, and all 1,374 tries at one say "no route": its network card has no IPv6 address at all, so IPv6 is switched off there. It's no second way in. An address that can't be reached from here isn't tried any more (`node/cands.rs`).
- **How far a try got** is in the log: "reset", "reset in TLS", "reset after TLS", and on a Mac "no hardware address (64)" (`node/mod.rs`, `Got`).
- **"First heard from it after …"** counted mDNS answers, which other computers and the system itself remember from before it went. Only what comes from the computer itself counts now (`node/trust.rs`, `on_sign`).
- **Second connections in the first seconds** are meant: both sides dial, and for ten seconds after an outage a spare is kept (Mission 11 §2.5). The silence of 3 s, 6 s after a reconnect, is what the spare is for.
- **Help** says that some routers take up to a minute.

## Decisions (the main session numbers them in DECISIONS.md)

- **Nothing takes the place of a connection that answers, but the word of the program at its other end** (§35). Each connection has a name only its two ends know (from TLS), so another program with the same key can't speak for it. Wider than "while bytes move": also between two files nothing is thrown away. One that has gone silent is still replaced within 2 s.
- **"Unknown" is asked about for 10 s, on every connection to that computer; then the send stops, and what has arrived stays for a day** (§35). It goes on by itself if the program that knows it asks in that time. Deleted only after a person's Cancel, or when a day is over.
- **"Cancelled by" is said only after a person's press** (§35). An answer of "unknown" and a failed start are told as what they are, also to the other side.
- **At rest after 10 s, not after a minute** (§5): "Desk PC can’t be reached. It carries on by itself when it’s back." Counted from the last word heard. "Try again now" stands beside Pause and Cancel in every state in which nobody answers, not where a try can't help (this computer is offline, or a person paused).
- **"Try again now" shows for four seconds that it tries, also when nobody is there** (§5), so that a press is always answered; pressed twice within a second it's one press.
- **"Asleep" and "Ithmo is closed there" only after a goodbye; "On another network" after 10 s there; anything else "Not found"** (§12).
- **After 10 s a computer that isn't found is no longer "Connecting…"** (§12; it was 20 s): the same ten seconds everywhere.
- **A wake that only the clock knows of is a short one with the lid shut** (§21): such a Mac looks for nobody but whom a transfer waits for, and says "asleep" to whom nothing waits for. It counts as awake once the system says so, somebody presses something, or after a minute.
- **A computer that just came back shows as there after 5 s; at once if something waits for it or somebody presses for it** (§21). Only what the screen reads waits: a send, the clipboard and the Shelf don't.
- **The same line within ten minutes becomes a count in the log** (§42), written at once, after 10, 100 and 1,000 times, and at the end. What happened once is never held back.
- **On Windows only the link speed is written down, not the band** (§43): Windows 11 asks for the location permission before it tells the channel.

## Needs the owner

- Whether a shut Mac really stays "Asleep" on the others (§21), and what a Mac does in the first seconds after a Wi-Fi drop (§2), can't be tried here: the MacBook Air, lid shut for ten minutes, with the PC's window open.

## For the next one who carries on

- Before each push the commit itself is built, in `.claude/worktrees/m12-2-pushed`: the worktree holds the next items too, and 35's first push was picked out of it and didn't compile (7d27a0f).
