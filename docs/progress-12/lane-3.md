# Lane 3: What goes and what arrives

Branch `mission-12-files`. Brief and plan: see `docs/PLAN-12.md`.

## Items

| Item | State | Cause (file and line) | Proof (test, run, what it was tried on) |
|---|---|---|---|
| **37** "Sent" when nothing was sent | Done | **Core:** `node/xfer.rs` `on_sent` and `on_received` took every `Complete` for success and never looked whether a file had gone; `transfer/send.rs` (`Stop::Unreadable`) knew why one couldn't be read and dropped it; `checked_words` then said "Every file checked". **Window:** `Done.tsx` had only the one title. Proved as the brief says it. Now one list in the core (`transfer/left_out.rs`) says what should have gone and didn't, with the reason, and Sent, Received, the pop-up, History and the log read it. | **Red first:** the same tests with that list empty, as before: 7 of 22 in `nothing_lost` fail, all with "Done" or "nothing missing" where nothing had gone (run 52146231342, Linux). **Green:** `lib nothing_lost setup stopped news history report join received`: 416 tests on Linux (runs 52146557945, 52147298125), and all but one of them on real Windows (52146561596: `report` failed there and on Linux on a list in the test itself that named a function I had moved; mended, and run again on Linux only). Loopback inside one process. Window: `Done.test.tsx`; pictures of "Sent 25 of 27" and "Nothing was sent" at 552 x 780 and 420 x 560, light and dark. Walk: written (`sending`, `receiving`, `history`), started with the push. Untested on real hardware: a real OneDrive that's closed (his own case). |

## Decisions (the main session numbers them in DECISIONS.md)

- **37:** When a part went, the tick and the title stay, and the title counts: "Sent 25 of 27". It isn't a failure, and it isn't all of it.
- **37:** Links, shortcuts and system files that are left out on purpose don't count as missing: nobody wanted them, and Sent already says so on a line of its own.
- **37:** An older version on the other side still says there what it always said: it isn't told. This side tells the truth with any version.
- **37:** What didn't go is listed by name with its reason, two rows and then "Show all". When nothing went, Try again sends the same choice once more; when a part went there's no such key.

## Needs the owner

## For the next one who carries on
