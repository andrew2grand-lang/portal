# Reports of problems

**Today** a report is a text file. **Report a problem** (beside a speed, on the Stopped screen, in Details, Help and
Settings → About) saves "Ithmo report 22 Dec.txt" in Downloads and says "Send it to whoever gave you Ithmo." Ithmo sends
nothing by itself, and there's no email address anywhere in the app: it would only bring spam.

It holds what the person wrote, both computers' versions and how they're connected, and the last 15 minutes of the
technical log, or its last 200 lines if that's more: a transfer can stop while nobody is there. Names, addresses and file
names are hidden ("Computer B", "address 1", "file 1.jpg"), also in the words Ithmo filled in; what somebody typed stays
as it is. Only sentences in `crates/portal-core/src/report/says.txt` are shown as they are. **A new log line needs its
sentence there**; a test says which one is missing.

**At the launch** a form on Ithmo's website takes them. All the app needs is its address: `reportForm` in `src/links.ts`,
empty until then. With it set, **Save report** becomes **Send report**: the file is saved as today, and the form opens in
the browser for the person to add it. So nobody sends what they haven't seen.

What keeps spam out stands behind the form:

- **A size limit** of 400 KB: no report is larger (`MOST` in `report/mod.rs`).
- **A few a day** from one computer.
- **Only Ithmo's own format:** plain text whose first line is `Ithmo report, format 1` (`FIRST_LINE`), never opened as
  anything else.

**To clear up before the launch:**

- Where reports arrive, who reads them, how long they're kept, and how somebody has theirs deleted. The form's page says so.
- Whether the form asks for a way to answer.
- How to count "a few a day from one computer" without following anybody around.
- The form has to be on `ithmo.com`: the app opens no other site (`src-tauri/capabilities/default.json`).
