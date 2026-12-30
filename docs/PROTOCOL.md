# Ithmo's wire protocol (version 6)

(The app was called SeamDrop when most of this was written; the names that travel, such as `_seamdrop._tcp`, stay. Versions 5 and 6 added what Mission 06 and Mission 08 needed, and Missions 11 and 12 added the messages marked with their names: they are optional, so the version number didn't change.)

What two Ithmo devices say to each other, written so another implementation (a phone, say) can be built from it. The reference implementation is `crates/portal-core`; where this document and the code disagree, the code is wrong or this document is, and either is a bug.

Everything here is implemented in `crates/portal-core`; a phone app can implement all of it from this document (nothing requires linking `portal-core`). §9 says what a relay would change.

## 1. Connection

- **Transport:** TCP, default port 47920 (any port works; the hello says which one to dial back).
- **TLS 1.3 only**, ALPN `portal/1`, SNI `portal` (names aren't checked).
- **Both sides present a certificate** (mutual TLS). Each device has one long-lived key pair (ECDSA P-256, self-signed certificate). Its **fingerprint** is SHA-256 of the certificate's DER encoding. A device is identified by that key, never by its name or device id (both are just claims).
- **First contact** (no pairing yet): any certificate whose CertificateVerify signature checks out is accepted; trust comes from pairing. **A paired device** is pinned: its certificate's SHA-256 must equal the stored fingerprint (constant-time comparison), as well as the signature checking out.
- **Session binding:** after the handshake, both sides compute a 32-byte TLS exporter: RFC 8446 §7.5 exporter with label `EXPORTER-portal-pairing-v1`, no context. Pairing uses it (§3).

## 2. Frames and hello

Everything after the TLS handshake is frames: `[kind: u8][len: u32 big-endian][payload]`.

| kind | payload | limit |
|---|---|---|
| 1 | a control message, JSON (UTF-8) | 4 MiB |
| 2 | file data for the file being streamed | 1 MiB |

A control message is a JSON object with a `t` field naming its type (snake_case) and its fields beside it, e.g. `{"t":"pair_wrong","tries_left":2}`. A message type a device doesn't know decodes as "unknown" and is ignored (forward compatibility). 32-byte values travel as 64 lowercase hex digits; a SPAKE2 share as 130.

**Hello.** Both sides send `hello` first:

```json
{"t":"hello","proto":4,"id":"<32 hex>","name":"MacBook Pro","os":"macos","role":"both","app":"0.4.0","port":47920}
```

Optional `can` (Mission 11): a list of what this side can do that older versions can't. `"move"`: it keeps two links to one device for a moment and moves a running transfer from one to the other (§5), and it understands that a file it holds a part of won't be continued (§7). `"grow"`: files can join a transfer that's under way (§6.9). Absent: `[]`. Optional `now` (Mission 11): the sender's clock in unix ms, only for the technical log.

A device that speaks another `proto` gets `{"t":"error","code":"incompatible_version","msg":…}` and is disconnected. Version 4 is this document (Mission 05 added §5's liveness, §7's `hold` and `kept`, §6's `queue_head`, §11 the Shelf and §12 pictures). There is no negotiation and no fallback.

## 3. Pairing by typed code

Two devices that don't trust each other yet become paired: each stores the other's fingerprint (from the TLS session, never from a message). One device (the **asker**: where the person pressed Pair) asks the other (the **shower**); the shower's person agrees and the shower shows a fresh random 6-digit code; the person types it on the asker. The code goes in only through a PAKE: **SPAKE2 as specified in RFC 9382**, ciphersuite SPAKE2-P256-SHA256-HKDF-HMAC. Nothing derived from the code travels, so it can't be tested offline: each guess costs one exchange with the shower, and the shower limits them.

### 3.1 Roles

- SPAKE2 **A is the TLS client, B is the TLS server**, whichever device asked. There is no symmetric mode.
- A uses M and sends cA; B uses N and sends cB (RFC 9382 §3.3, §4).

### 3.2 Inputs

- **Code:** 6 decimal digits, `000000`–`999999`, each equally likely (rejection sampling from a CSPRNG). Shown as two groups of three ("048 213"). When typed, spaces and hyphens are removed; anything but exactly six ASCII digits is refused before any message is sent (and isn't a try).
- **w** (RFC 9382 §3.2 "the method used to compute w"):
  `w = OS2IP(HKDF-SHA256(salt = "SeamDrop pairing v1", IKM = the six ASCII digits, info = "w", L = 48)) mod p`
  where p is the order of the P-256 group. 48 bytes is 128 bits longer than p, so the bias is negligible. There is no memory-hard function: the code is used for a single exchange and never travels in any form.
- **Identities and AAD** (both from the TLS session):
  - `A = "SeamDrop pairing v1" ‖ " " ‖ "A" ‖ fp_client ‖ exporter`
  - `B = "SeamDrop pairing v1" ‖ " " ‖ "B" ‖ fp_server ‖ exporter`
  - `AAD = "SeamDrop pairing v1" ‖ exporter ‖ fp_client ‖ fp_server`

  `fp_client` / `fp_server` are the 32-byte fingerprints of the TLS client's and server's certificates in this session; `exporter` is §1's 32 bytes. Both fingerprints and the exporter are in the identities, so in the transcript TT and Ke/Ka, and in AAD, so in KcA/KcB. A man in the middle has two TLS sessions (other fingerprints, other exporters), so both sides' keys differ and both confirmations fail.
- **Encoding:** points as uncompressed SEC1 (65 bytes, `04 ‖ x ‖ y`). A received share must be exactly that, on the curve, and not the identity; otherwise the exchange stops. K must not be the identity either.

Everything else is RFC 9382: `pA = w·M + x·P`, `pB = w·N + y·P` with x, y uniform in [1, p); `K = x·(pB − w·N)` / `y·(pA − w·M)` (cofactor 1); `TT = len(A)‖A‖len(B)‖B‖len(pA)‖pA‖len(pB)‖pB‖len(K)‖K‖len(w)‖w` with 8-byte little-endian lengths and w as 32 bytes big-endian; `Ke ‖ Ka = SHA-256(TT)`; `KcA ‖ KcB = HKDF-SHA256(IKM = Ka, salt = empty, info = "ConfirmationKeys" ‖ AAD, L = 32)`; `cA = HMAC-SHA256(KcA, TT)`, `cB = HMAC-SHA256(KcB, TT)`. Confirmations are compared in constant time. Because the keys differ per role, a device's own confirmation sent back to it fails. `crates/portal-core/tests/spake2.rs` checks the implementation against all four RFC 9382 test vectors (`tests/fixtures/rfc9382-vectors.json`).

### 3.3 Messages

| message | from | fields |
|---|---|---|
| `pair_ask` | asker | |
| `pair_ready` | shower | (the code is on screen) |
| `pair_key` | both | `share`: 65-byte SPAKE2 share, hex |
| `pair_check` | both | `mac`: 32-byte confirmation, hex |
| `pair_wrong` | shower | `tries_left`: wrong codes still allowed (0: over) |
| `pair_done` | asker | (the shower's confirmation checked out) |
| `pair_stop` | either | (it's over). Optional `why`: `"expired"` (the code's time ran out) or `"cancelled"` (a person pressed Cancel); older versions ignore it and read a stop as before (Mission 10 §1.5) |

### 3.4 Flow

```
asker                                   shower
  ── pair_ask ──────────────────────────▶   asks its person: "Desk PC (192.168.1.20) wants to pair"
                                            Show code → new code, w
  ◀────────────────────────── pair_ready ─   (Ignore: nothing is sent, ever)
  person types the code → w, x
  ── pair_key {pA or pB} ──────────────▶   new secret, its share, the keys
  ◀──────────────────── pair_key {share} ─
  keys
  ── pair_check {own confirmation} ────▶   checks it
                     wrong: ◀── pair_wrong {tries_left} ─   (same code stays on screen;
                                                              the asker types again from pair_key)
                     right: ◀── pair_check {own confirmation} ─
  checks it; stores the shower's fingerprint
  ── pair_done ─────────────────────────▶   stores the asker's fingerprint
```

- Each try uses fresh SPAKE2 secrets on both sides; the code (so w) stays the same within one pairing.
- Any message out of order on the pairing's connection ends the pairing with `pair_stop`, as does an invalid share or a confirmation that doesn't check out at the asker (that only happens with an attacker in the middle).
- The asker's own confirmation is sent before the shower's, so the shower is the one that counts wrong codes.
- The old numeric-comparison messages of version 2 (`pair_request`, `pair_commit`, `pair_nonce`, `pair_reveal`, `pair_confirm`) don't exist in version 3: they decode as unknown and are ignored. There's no fallback to them.

### 3.5 Limits (shower)

- **Asks:** at most 3 `pair_ask` per requesting key and per address within 10 minutes; more are ignored silently. After Ignore, or a cancel, the same key and address can't raise a prompt for a minute (silently too). A shower that's already pairing answers another device's ask with `{"t":"error","code":"rate_limited"}`.
- **Ignore gives the asker no hint:** nothing is sent; the asker gives up after the timeout, exactly as if nobody had seen the question.
- **Tries:** 3 wrong codes per pairing; the third ends it (`pair_wrong {tries_left: 0}`, then `pair_stop`).
- **Across everyone:** after 10 wrong codes in all (any requesters, any keys, any addresses), pairing is **locked**: further asks get `rate_limited` until the person on the shower presses "Allow pairing again". A per-device or per-address limit alone isn't enough: keys cost nothing and IPv6 addresses change.
- **Time:** a pairing that isn't finished 2 minutes after the ask (and again 2 minutes after the code appears) ends with `pair_stop`.

### 3.6 After pairing

Both devices store the other's id, name, OS and fingerprint, and connect to each other from then on with the fingerprint pinned (§1). Pairing again (after one side removed the other) runs the same exchange. Pairings made by version 2 (numeric comparison) stay valid: they're the same stored fingerprints.

## 4. Discovery

Sightings are hints only: who a device is gets proven by TLS afterwards (§1). Three ways, all at once:

1. **mDNS / DNS-SD:** service `_seamdrop._tcp.local.`, instance name = the device id, host name `seamdrop-<id>.local.` (never the machine's own host name). TXT keys: `id` (32 hex), `name`, `os` (`macos`, `windows`, `linux`, `other`), `proto` (the protocol version), `port` (TCP).
2. **UDP announce** on port 47920 (the default; any port works), sent to every interface's directed broadcast address (including 169.254.255.255 on link-local interfaces), 255.255.255.255, and IPv6 `ff02::1` per interface. The datagram is `PORTAL1\n` followed by JSON (at most 1200 bytes in all):
   ```json
   {"proto":4,"id":"<32 hex>","name":"Desk PC","os":"windows","port":47920,"uport":47920,"reply":false}
   ```
   `port` is the TCP port to dial, `uport` the UDP port to answer to. A device that hears an announce from a device it hasn't seen recently answers by unicast at once, with `"reply": true` (never answering a reply).
3. **Sweep:** the same announce sent by unicast to every address of the local network (a /24 at most), at most 20 a second. **Only while a person is looking at "Looking for computers"**, only when 5 s of the first two brought nobody, once per opening of that screen ("Look again" allows one more), and it stops at the first answer. Never for a device that's paired, never in the background, never because the network changed or the computer woke (Mission 11 §2.3; before, it ran whenever every paired device was away).
4. **A question to a known address:** the same announce by unicast to the addresses a paired device is known by, beside each try to connect to it. A lost question costs nothing, and the answer starts a try at that address at once.

**When** (Mission 11; `node/effort.rs` has the whole table and is the only place that decides): an announce goes out 0, 1, 3 and 10 s after a change (Ithmo started, the network changed or came back, the computer woke), and every 10 s while a person looks for computers. An mDNS question goes out at 0, 1, 3, 7, 15, 30 and 60 s, then once a minute, only while a paired device is away or a person looks. After a wake nothing goes out for 3 s, so a computer that wakes for a moment sends nothing, unless a transfer waits.

A paired device's known addresses are dialled too (with its fingerprint pinned; §5 says which are kept), and a person can type an address ("Connect by IP"). A device seen with another protocol version (in its TXT record, its announce or its hello) is shown as needing an update.

## 5. After the hello

- `{"t":"welcome","paired":true|false}`: sent once, saying whether this side trusts the other (by its pinned key). A device that receives `paired: false` from a device it trusts knows it was removed there: it stops trusting it too and asks its person to pair again.
- `{"t":"status","role":"both","name":"Desk PC","accepts":"ask"|"always"|"never","system":"macOS 15.1 (24B83)"}`: the sender's name, what it does with files from the device it's telling ("Files from …" on that side), and the system it runs (optional, from 0.6.0-beta.5 on; it's only for "Report a problem"). `role` is always `both` (version 1 builds read it). Sent after the welcome and whenever either changes.
- **Liveness:** each side sends `{"t":"ping"}` every second, whatever else it's sending (answered with `{"t":"pong"}`). **Any bytes read count as alive** (a 1 MiB data frame takes over 3 s on a 300 KB/s link, so whole frames can't be the measure; file data is written in pieces of 64 KB, so a ping never waits behind more than one). Time a device spends waiting on its own disk doesn't count, and nor does a stall of its own (a watchdog over 1 s late counts the quiet only from when it woke).
- **A quiet link isn't a dead one** (Mission 11). A link is *quiet* when nothing was read for 2 s plus three times what answers usually take there (the 5th longest delay of the last 30 s, and at least the shortest round trip), 8 s at most. It is closed only when a better one has taken over, when the system says it's broken, when this device's own address on it is gone, or after 15 s without a word (20 s with nothing under way). To a device without `"move"` the old rule stays: closed after 2.5 s.
- **Two links to one device** (both dialled, or one was tried beside a quiet one). The device with the smaller id decides, from what both sides hear:
  - `{"t":"link_heard","about":3405691582,"ms":120,"spare":true}`, from the other device, on every link it can talk on: which link is in use *there*, and how long that one has been quiet there. `about` is what both ends call that link: the first 4 bytes (little-endian) of BLAKE3's `derive_key("Ithmo 2026-12 a link's name", …)` over the TLS exporter of its session (§1), so nothing has to be agreed. `spare`: the network is settling after an outage there, keep this one as the spare. Sent when a second link comes up, when this device takes one into use, after each `link_use`, and once a second while there are two.
  - `{"t":"link_use","quiet":true}`, from the deciding device, on the link that stays: "we talk here from now on". `quiet`: the one before had gone quiet. What was under way moves over as after any drop (§7), so a transfer never runs over two links.
  - **Only the deciding device closes a link that works**, never the one in use. The other one closes only what has gone silent, and stops what still ran on a link that isn't in use any more.
  - Links have no order between them, so words can cross. A report about another link than the one in use decides nothing about the one in use. What was said on a link that's closed by now decides nothing. A question about a transfer (§7) is answered only on the link in use; it's asked again there.
  - **Several programs with one key** (Mission 12): only a link's two ends know its name, so a word about a link counts only from the program at its other end. A link that answers is never given up because "we talk on this one" came in on another: the deciding device waits, and the other one obeys a `link_use` only if whoever says it has named the link it takes the place of (a `link_heard` about it, sent just before), or if that one doesn't answer any more. A link that has gone silent is replaced as ever.
  - `{"t":"link_quiet","ms":2400}`, from either side, on the link in use: "I have heard nothing from you for so long" (one direction of a connection can die on its own). `0`: heard again.
  - The one that's alive stays; of two that are, the better path (a direct cable, then wired, then Wi-Fi) unless a transfer runs on the other; of two as good as each other, the first.
  - After an outage a second link is kept beside the first for 10 s: a link that's quiet for 1 s while the spare answers is replaced by it.
- **Where to find me** (Mission 11): `{"t":"addrs","addrs":["192.168.1.40:47920","[fe80::1c2b]:47920"],"uport":47920}`, after the hello and whenever it changes, only to a paired device that says `"move"`: up to 8 addresses this device can be reached at now, as `address:port`, the ones of the interface this link uses first (no scope on a link-local one; the other side adds its own interface). `uport`: the port it answers announces at. The device that gets it takes only addresses that can be on a network of its own (private, link-local, or starting like one it has itself), so nobody can make it knock on doors elsewhere.
- **What each side keeps** of a paired device: for every network it has met it on, the addresses that were told and the ones that worked there. A network is known by its router (its address and hardware address, hashed; never sent). After a change only the addresses of the network this device is on now are dialled; where it can't be told which network it is, only the last one that worked.
- `{"t":"superseded"}`: "keep your other link to me; this one is closing". To a device without `"move"`: the device with the smaller id decides which of two links stays, the better path, the newer one on a tie, never one a transfer is running on unless that one has gone silent.
- `{"t":"bye"}`: closing on purpose. Optional `why` (Mission 11): `"asleep"` (the computer is going to sleep), `"closed"` (Ithmo was closed there). The device that gets it knows at once that nobody is there, instead of guessing. It may dial again in the same moment: a device that has said goodbye lets nobody in any more, and says `bye` to whoever was in the doorway. Versions before Mission 12 still let somebody in while they close, so a link that ends without a word within 3 s of a `bye` doesn't undo it.
- `{"t":"error","code":…,"msg":…}`: `incompatible_version`, `not_paired` (pair first, or again), `key_changed` (a different key than the one pinned for that id), `rate_limited` (pairing: busy or locked, §3.5), `protocol` (malformed or out of order), `disconnected` (still paired, but the person pressed Disconnect there: don't redial until they Connect).

Everything below (transfers, the clipboard) is accepted only on a link whose key is trusted; anything else from an unpaired device gets `not_paired` (an offer gets a decline with `not_paired`).

## 6. Transfers

One link carries at most one transfer at a time (its data frames belong to the transfer that's streaming). A computer runs at most one active transfer (offered, running, paused) per device, in either direction, and any number across devices.

1. **Offer** (sender → receiver):
   ```json
   {"t":"offer","tid":12345,"items":[{"name":"Photos","kind":"folder","bytes":640000000,"files":212}],
    "total_bytes":640000000,"file_count":212,"dir_count":4,
    "skipped":[{"path":["Photos","link"],"reason":"symlink"}],"sender_role":"both"}
   ```
   `tid` is a random 64-bit number chosen by the sender. `skipped` lists what the sender left out (`symlink`, `junk` such as `.DS_Store`, `unreadable`, `special`). Optional `chosen` (Mission 12): the places in `items` in the order the things were chosen in, `[1,0]`, because `items` goes smallest first. Only the first 1,000; what isn't in it follows by name, and a number that's no place in `items` is ignored. Absent when that's the order by name, and from an older version: both sides then take them by name. Both show the first of them when it's over.
2. The receiver answers `{"t":"accept","tid":…}` or `{"t":"decline","tid":…,"reason":{"why":…}}` with `why` = `user`, `role_send` (its "Files from …" is Never; the old name stays for version 1 builds), `busy` (another transfer with this device is running), `no_space` (`needed`, `available`: the offer plus a 64 MiB margin, counting every other incoming transfer's remaining bytes), `not_paired`, or anything else (`other`).
3. **Folders first:** `{"t":"dirs","tid":…,"entries":[{"path":["Photos","2026"],"mtime":{"s":…,"ns":…}}]}` (up to 500 per message), so empty folders arrive and folder times can be set at the end.
4. **Each file:** `{"t":"file","tid":…,"idx":0,"path":["Photos","é.jpg"],"size":7,"mtime":{"s":…,"ns":…},"from":0}`, then its bytes as data frames (kind 2, at most 1 MiB each, exactly `size − from` bytes in all), then `{"t":"file_end","tid":…,"idx":0,"blake3":"<64 hex>"}`, the BLAKE3 of the whole file. `path` is a list of names, never a joined string. The receiver refuses any component that is empty, `.` or `..`, or contains a `/` or NUL, and makes names safe for its own system (Windows' forbidden characters and reserved names, NFC, length), numbering a name that already exists ("Report (2).pdf"). A `\` and a `:` are letters like any other on a Mac ("A/B.pdf" in Finder is `A:B.pdf`), and become `_` on Windows. A version before Mission 11 refuses a `\` anywhere and a first name that begins like a drive (`A:`): a receiver whose hello doesn't say `can: ["grow"]` is offered `_` for those.
   **A file that changes while it's sent** (Mission 11 §13): before its `file_end` the sender looks at it once more. If it has changed, a receiver that says `can: ["grow"]` gets the same `file` again, from byte 0, and takes it from its start; if it can't be read to its end the second time, a `skip` in its place. If it has changed again, `file_end` carries `"changing":true`: what arrived stays, and both sides say so.
5. `{"t":"done","tid":…}`: everything was sent. The receiver checks every file's BLAKE3 as it arrives, moves the whole transfer from its hidden staging folder into place, sets the folders' times, and answers `{"t":"complete","tid":…,"summary":{"files":…,"bytes":…,"renamed":…,"skipped":…,"long_paths":…,"saved_in":"C:\\Users\\Sam\\Downloads\\SeamDrop","renames":[{"from":["Docs","a:b.txt"],"to":["Docs","a_b.txt"],"reason":"‘:’ isn’t allowed in Windows names"}]}}`. `renames` lists the first 50 names the receiver changed, so the sender can say which (absent when there are none; older senders ignore it). Mission 11 §13 adds `missing` and `changing`, each `{"count":…,"paths":[[…]]}` with the first 50 and absent when there are none: files that had arrived and were gone before they could be saved (not among `files`), and files that were still changing while they were sent. Mission 12 adds `taken_off`, of the same form: how many of the `skipped` files somebody took off the send again, and which things that were, by name; and of the 50 `skips` it names those first that somebody misses. An older receiver doesn't hand back a skip's `why` and `cloud`: the sender goes by its own list. A file whose hash doesn't match fails the transfer; nothing partial is left in the receive folder.
6. **Progress:** the receiver sends `{"t":"progress","tid":…,"bytes":…}` (bytes received so far) every 250 ms, at each file end and at the end. Senders show these confirmed bytes, not what they've queued. While a sender re-reads a partial file before resuming (§7), it sends `progress` too, so neither side takes the quiet for a stall.
7. **Cancel:** `{"t":"cancel","tid":…,"reason":{"why":"user"}}` or `{"why":"error","code":…,"msg":…}`, from either side, at any point. The receiver removes the partial files. A cancel counts until the last item is in its place: what had been moved there goes back. Because the sender's may cross the receiver's `complete`, a receiver with `can: ["move"]` answers a cancel once everything is gone, with a `cancel` of its own; a sender that cancels after its `done` waits up to 2 s for one of the two, so both sides always end the same way. A message about another `tid` than the one that's running never touches the running one.

8. **What goes next to a busy device:** `{"t":"queue_head","at":<unix ms>|null}` tells the other device when the earliest of what this one has waiting for it was queued (null: nothing). When the transfer between them ends, the one queued earliest offers first (the lower device id on a tie); the other waits for the next free slot. A device sends its new head only after its own offer is on the wire. Optional `after` (Mission 11): the `at` of the *other* device's head that this one's goes after. Only the device with the smaller id sends it, since it hears about both in one order of its own: so who goes first never depends on two clocks (in the owner's logs one computer's was 68.7 s ahead of the other's). Without it (an older version) the two `at`s are compared as before. An offer that still crosses and is declined as `busy` goes back to the front of its queue.

9. **Files that join a transfer** (Mission 11, both devices' `can` has `"grow"`): the sender may add to what it's sending.
   - `{"t":"more","tid":…,"items":3,"files":4,"bytes":3011500}` (sender → receiver, at any time, also while paused; every number is all of it): this much waits to join, or to follow. Only shown: the receiver counts it in.
   - `{"t":"grown",…}` carries a whole `offer` (the same `tid`), the new items at its end. It comes where everything offered before has been sent, instead of `done`, and once more at the start of every later run (it may not have been heard). The receiver answers `{"t":"takes","tid":…,"files":…}`: how many files its offer has from now on. The same number as in `grown`: they go on as with any others, with the next `idx`. A smaller one: it can't take the last ones (no room, or files from this device aren't taken without asking any more), and they go as a transfer of their own.
   - Otherwise (an older device, or one that asks its person each time) what was added is offered as the next transfer.

Mission 12 added four things to this, all of them left out where the other side hasn't said that it knows them (`can` in its hello), and ignored by older versions:

- **Why a file didn't go** (`skip`, and the `skipped` and `skips` lists): beside `reason`, `"why"` (`no_access`, `in_use`, `cloud_closed`, `cloud_signed_out`, `cloud_offline`, `cloud_silent`, `cloud_no_room`, `taken_off`) and `"cloud"` (`icloud`, `one_drive`, `google_drive`, `dropbox`, `other`), so that both computers say the same.
- **Files that are only in the cloud** (`can: ["cloud"]`): `{"t":"from_cloud","tid":…,"on":true,"place":"icloud","files":3,"of":27,"bytes":…,"total":…}`, sender → receiver, when it begins to get them, every few seconds while that lasts, and once with `"on":false` when it's over. `asks`: one didn't come and the person there is asked. `added`: only what was added is meant. An older receiver gets `progress` as its sign of life.
- **What was added, thing by thing** (`can: ["take_off"]`): `{"t":"added","tid":…,"things":[{"id":3,"name":…,"kind":"file","bytes":…,"files":1}],"more":0}`, sender → receiver, all of it each time it changes, and when the send begins (before the yes the receiver lets it go by; it keeps 65,536 things of a list, and as many numbers and names that were taken off); `{"t":"take_off","tid":…,"ids":[3]}` (without `ids`: all of it), receiver → sender, when a person there takes something off. The send goes on, and the next `added` answers. When the sender's person takes something off that has joined the send, it says so with the same message. What has joined the send by then and isn't out yet comes as a `skip` (`why: "taken_off"`) in its turn; of what is out, but not in place, a `skip` before `done` names the thing (`idx: 0`, `path: [its name]`), and the receiver puts nothing of it in place.
- **One folder** (`status`): `"one_folder":true` says that more than fifty loose things from the device it's sent to go into one folder there.

## 7. Resume

When a link drops mid-transfer, both sides keep the transfer for 24 hours (the receiver keeps what arrived in its staging folder, with a checkpoint of whole files and the bytes of the current one) and wait for the device to come back.

- When a trusted link comes back, the **sender** asks `{"t":"resume_ask","tid":…}` (again until answered).
- **Nothing is read again while Ithmo stayed open** (Mission 11): the receiver keeps the running BLAKE3 of the file it was in, and the sender keeps one at every 8 MiB of what isn't confirmed yet, so both carry on from memory. The bytes are read back only after the app itself was restarted, or when the file's size or date is no longer what it was. The BLAKE3 of the whole file at its end is checked as always.
- The **receiver** checks what it has and answers `{"t":"resume_from","tid":…,"dirs":…,"file":…,"offset":…,"bytes":…,"prefix":"<64 hex>"}`: folder entries already received, whole files done, bytes of the next file it already has, all bytes so far, and the BLAKE3 of those `offset` bytes.
- The **sender** compares `prefix` with the same bytes of its file: if they match, it continues from file `file` at `offset` (`"from": offset` in that file's `file` message); if not (the file changed while paused), it sends that file again from the start and says so on both done screens. Nothing already received is sent again.
- **After a quit, a crash or a restart** (Mission 11) a transfer is loaded from its journal and carries on in the same way: once the two are linked the sender asks (`resume_ask`), or answers a `resume_from`. An offer that nobody had answered is made again with the same `tid`; a device that still shows it as a question keeps the question, and an answer given meanwhile counts.
- **A file that is gone by then** is left out: `{"t":"skip","tid":…,"idx":…,"path":[…],"size":…,"reason":"gone"}` in its place, and the rest go on. From Mission 11 on (a device whose hello says `can: ["move"]`) this may also be the file the receiver holds a part of: the receiver then drops that part. An older receiver can't be told that, so there the sender asks its person instead.
- **What can't go on by itself asks a person** (`hold`, version 4): everything that's left to send is gone; the half-sent file, the only one left, changed while the app was closed; or the app closed unexpectedly twice in a row at the same place. Until that's answered the device sends `{"t":"hold","tid":…,"on":true}` instead of resuming (a sender instead of `resume_ask`; a receiver in answer to one), and a receiver adds `{"t":"kept","tid":…,"bytes":…}` (what it has checked and on disk). The other side shows that it waits for that device, stops asking, and keeps its own Cancel. The answer sends `{"t":"hold","tid":…,"on":false}` and the resume goes ahead as above. A sender that holds answers a `resume_from` with `hold`; a receiver that had already started again stops quietly (no `cancel`). A device that gets `hold` for a transfer that ended there answers with how it ended (below). Neither message is transfer traffic: both reach the device even while another transfer runs on the link. (Before Mission 11 every quit and crash held.)
- A `tid` that isn't under way any more is answered from how it ended: `complete` (with its summary) if it finished, `cancel` with `user` if it was cancelled, `cancel` with `{"why":"error","code":"expired"}` after 24 hours, `{"code":"unknown"}` otherwise. The transfer ends on the asking side too, but not at the first `unknown` (Mission 12: it can come from another program with the same key): that is asked again about once a second for 10 s, on every link to that computer, and a receiver that asks to go on in the meantime does. After that it ends with "no longer has this transfer"; what has arrived is kept for 24 hours and used if the transfer is asked for after all. Only `user` deletes it.

## 8. Clipboard

Clipboard contents travel on the control channel (no data frames), only between paired devices.

- **Contents** are encoded as consecutive parts, each `tag (1 byte) ‖ length (u64 big-endian) ‖ bytes`: `T` plain text (UTF-8), `R` RTF, `H` an HTML fragment (UTF-8), `P` a PNG image. Any of them may be missing. Limits: text, RTF and HTML together up to 8 MiB, images up to 25 MiB; anything bigger goes as an ordinary file transfer instead ("Clipboard text.txt", "Clipboard image.png").
- The encoded bytes are split into parts of 768 KiB, each sent as `{"t":"clip","id":…,"n":0,"of":3,"auto":false,"data":"<base64>"}` in order. `id` is chosen by the sender, unique per link. `auto` is true when automatic sync sent it (no notification on arrival). `"private":true` (absent otherwise) marks text sent as private on purpose from the Shelf's text box: the receiver puts it on its clipboard with the markers password managers use (macOS `org.nspasteboard.ConcealedType` and `TransientType`; Windows `ExcludeClipboardContentFromMonitorProcessing`, `CanIncludeInClipboardHistory` = 0 and `CanUploadToCloudClipboard` = 0), shows no preview of it, and so never sends it on. Private text over the clipboard limit is refused by the sender, never sent as a file.
- **Automatic sync is agreed per pair:** `{"t":"clip_sync","on":true|false,"at":<unix ms>}` says where this device stands with the one it's telling, sent when a trusted link comes up and whenever it changes. Copies flow automatically only when both have said `on`. `off` from either side turns it off for the pair on both (the newest `at` wins, and a device's own change is always stamped later than anything it has heard). A device that receives an automatic copy without having agreed drops it.
- **Never sent:** anything the copying app marked as private (macOS: the nspasteboard.org types such as `org.nspasteboard.ConcealedType`; Windows: `ExcludeClipboardContentFromMonitorProcessing`, `Clipboard Viewer Ignore`, or a DWORD 0 in `CanIncludeInClipboardHistory` / `CanUploadToCloudClipboard`). The content isn't read at all. Copied files go as a transfer, not as a clipboard.
- A device marks what it writes to its own clipboard (macOS type `com.seamdrop.desktop.received`, Windows format `SeamDropReceived`) and never sends that back automatically, so copies don't bounce between devices.

## 9. A relay later

Nothing here assumes a direct LAN connection beyond discovery (§4). The trust is the pinned key pair, and the TLS session between two devices is end to end. A relay ("SeamDrop Anywhere") would carry the same TLS byte stream between two devices that both connect out to it, without terminating TLS: it would see only encrypted bytes and which two devices are talking. The frames, the hello, pairing (§3: the exporter and both fingerprints are those of the end-to-end TLS session, so a relay can't sit in the middle), transfers, resume and the clipboard would be unchanged. What would change: how devices find each other (an account or a pairing-time rendezvous id instead of §4) and how they reach each other (a relay address instead of a LAN address). Not built.

## 10. Phones

`portal-core` checks for Android (`aarch64-linux-android`) and iOS (`aarch64-apple-ios`) in CI on `main`. What a phone app would change is in `docs/DECISIONS.md` (background limits, no global shortcut, the share sheet).

## 11. The Shelf (version 4)

Text a person keeps on purpose, shared with paired devices only when **both** agree: `{"t":"shelf_share","on":true|false,"at":<unix ms>}`, sent when a trusted link comes up and whenever it changes (the newest `at` wins). Records travel as `{"t":"shelf","items":[…]}`, each

```json
{"id":"<32 hex>","origin":"<device id>","name":"Vercel key","text":"…","private":true,"stamp":1763740000123,"by":"<device id>","added":1763740000123,"removed":false}
```

- `stamp` is `max(now, last + 1)` in ms (newer than anything the device has seen); the newest version of a record wins everywhere, the larger `by` on a tie. A removal is a version with `removed: true` and empty `name` and `text`; devices keep removal markers for 400 days (at most 4,000).
- **No relaying:** a device sends only records whose `origin` is itself or the device it's talking to (an edit of that device's item goes back to it). On a fresh link, all such records; then each change. A device refuses any record whose `origin` is neither the sender nor itself.
- **Checks:** id 32 lowercase hex, text up to 64 KiB, name up to 80 characters without line breaks, `stamp` and `added` at most a day ahead, removals without text. At most 200 live items: beyond that, records from other devices are refused.
- Unsharing (either side) or unpairing: each side forgets the other's records. Private items travel like the rest (inside TLS); a receiving device never shows their text in a preview or notification.

## 12. Device pictures (version 4)

`{"t":"picture","picture":null|{"kind":"photo","png":"<base64>"}|{"kind":"mark","color":<0xRRGGBB>,"icon":"laptop"|"desktop"|"phone"|"tablet"}}`, sent to trusted links when they come up and whenever it changes. A receiver checks a photo before using it: PNG signature, the IHDR dimensions (at most 256 × 256) and size (at most 64 KiB) before decoding, then one full decode; anything else falls back to the default (a colour from the device id and the system's icon).
