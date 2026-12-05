# Apple's peer-to-peer Wi-Fi (AWDL) for Ithmo

Mission 08 §3: investigate only. Could Ithmo use the link AirDrop uses, Mac to
Mac (and later iPhone), without a rewrite, and what would it gain? Nothing here
is built.

## What it is

AirDrop, AirPlay and Sidecar use **AWDL** (Apple Wireless Direct Link): the
Mac's Wi-Fi radio talks straight to the other device, with no router in
between. On a Mac it is the `awdl0` interface (and `llw0`, its low-latency
companion). It carries only IPv6 link-local addresses (`fe80::…%awdl0`), and it
is woken only while some app is browsing or advertising a Bonjour service with
peer-to-peer allowed. Windows has nothing compatible: Wi-Fi Direct isn't shared
between macOS and Windows, so **Mac ↔ PC always goes through the router**.

## How an app gets it

Apple's supported ways, from highest to lowest level:

1. **Network framework** (`NWListener`, `NWBrowser`, `NWConnection`) with
   `NWParameters.includePeerToPeer = true`. This is Apple's recommended path and
   the only one on iPhone.
2. **Bonjour through `dns_sd`** (`DNSServiceRegister` / `DNSServiceBrowse` /
   `DNSServiceResolve`) with `kDNSServiceFlagsIncludeP2P`, or the interface index
   `kDNSServiceInterfaceIndexP2P`. That makes mDNSResponder bring up AWDL and
   answer over it.
3. **BSD sockets** for the connection itself: the listening socket needs the
   `SO_RECV_ANYIF` option (without it, macOS doesn't deliver connections that
   arrive on `awdl0`), and the dialler connects to the peer's `fe80::…` address
   with `awdl0`'s scope id.

Ithmo today uses (3) for its connections and its own mDNS (the `mdns-sd`
crate) plus a UDP announce for discovery, and it deliberately **ignores**
Apple's peer-to-peer interfaces (`net::iface`, test
`apple_peer_to_peer_interfaces_are_ignored`), because a socket on them never
answers unless AWDL is up.

## Can a Tauri/Rust app use it without a rewrite?

Yes, for Mac ↔ Mac, in about **two to four days** plus testing on real Macs:

1. **Discovery:** register and browse Ithmo's Bonjour service through `dns_sd`
   (it's in libSystem; a small FFI, or the `astro-dnssd` crate) with
   `kDNSServiceFlagsIncludeP2P`, alongside the current discovery. Only while the
   window is open or a transfer is waiting: AWDL is woken for as long as a
   browse is running.
2. **Listener:** set `SO_RECV_ANYIF` on the IPv6 listener (one `setsockopt`,
   via `libc`).
3. **Dialling:** accept `fe80::…%awdl0` addresses from `dns_sd`'s resolve, keep
   the scope id, and stop filtering out `awdl0` for these. The TLS, pairing,
   protocol and transfer code stay as they are: AWDL is just another route to a
   paired computer, tried beside the router's.
4. **Choosing the route:** when both the router and AWDL reach a peer, measure
   and keep the faster (Ithmo already tries a peer's known addresses in
   turn when it reconnects, `node/reach.rs`).

The alternative, a Swift or Objective-C shim over Network framework, is larger:
it would replace Ithmo's own TCP and TLS path for that route, so it only pays
off together with an iPhone app, which has to use Network framework anyway.

## What it would gain

- **Works where the router keeps devices apart.** School, guest and office
  Wi-Fi often isolate clients; the owner's school Mac is on such a network. Over
  AWDL two Macs in the same room find each other with no network at all, as
  AirDrop does. This is the bigger win.
- **Speed: possibly, not certainly.** AWDL skips the router hop, which helps
  when the router is far away, busy or slow. But AWDL time-shares the radio with
  the normal Wi-Fi connection (it hops between channels), so on a good network it
  may be no faster than the router path, and it slows the Mac's normal Wi-Fi
  while it is busy. Only a measurement on the owner's Macs settles it: the speed
  test (§3, should) is the tool for that.
- **iPhone later:** the same Bonjour service with peer-to-peer on is what an
  iPhone app would browse for.

## Costs and risks

- More battery and radio time while AWDL is up: browse only while needed.
- AWDL can disturb the normal Wi-Fi connection's throughput while active.
- Apple can change AWDL's behaviour; the `dns_sd` flag and `SO_RECV_ANYIF` are
  documented in Apple's headers and developer forums, but the recommended,
  long-term path is Network framework.
- The Local Network permission (already asked) covers it.

## Recommendation

Not now. After this mission's fixes, measure the router path on the owner's
three computers. If a common case is "both Macs on a network that keeps them
apart" or "the router is the bottleneck", build steps 1–4 above as a Mac-only
second route (a few days), and leave Network framework for the iPhone app.
