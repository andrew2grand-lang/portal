# Laptop or desktop: how Ithmo tells (Mission 09 §2.3)

Ithmo shows each computer as a laptop or a desktop on the other computers. It
asks the system once, when the app starts (`FormFactor::detect` in
`crates/portal-core/src/model.rs`, calling `portal_sys::form::form_factor` in
`crates/portal-sys/src/form.rs`). The person can change it (Settings → General,
and the welcome's Change sheet); their pick is stored as `device_kind` (`auto`,
`laptop`, `desktop`) and wins.

The decisions are plain functions (`mac_form`, `win_form`, `smbios_chassis`)
tested on made-up inputs. No test calls the real APIs, and nothing here runs a
system command: the app asks through the APIs below when it runs.

## macOS: is there a built-in battery?

- **API:** IOKit's power-source calls, `IOPSCopyPowerSourcesInfo()`, then
  `IOPSCopyPowerSourcesList()`, then `IOPSGetPowerSourceDescription()` for each
  source. A source's `kIOPSTypeKey` (`"Type"`) is `kIOPSInternalBatteryType`
  (`"InternalBattery"`) for a laptop's battery, `kIOPSUPSType` (`"UPS"`) for a
  connected UPS. (Apple: IOKit, `IOPowerSources.h` and `IOPSKeys.h`.)
- **Rule:** any `InternalBattery` → laptop ("because this Mac has a battery");
  none → desktop ("because this Mac has no battery").
- **Not used:** the model identifier. Newer Macs have generic ones (`Mac15,3`,
  `Mac14,2`) that don't say laptop or desktop.
- **Limits:** a desktop Mac with a UPS lists a `UPS` source, not an
  `InternalBattery`, so it stays a desktop. A Mac in a virtual machine has no
  battery and shows as a desktop. If IOKit returns nothing, Ithmo can't tell and
  guesses laptop for a Mac ("Ithmo couldn't tell, so it guessed").
- **Linking:** IOKit and CoreFoundation are system frameworks; no extra crate.

## Windows: what kind of case, then is there a battery?

- **API, first:** the SMBIOS table, read with
  `GetSystemFirmwareTable('RSMB', 0, …)` (two calls: the size, then the table).
  It starts with an 8-byte header (its last four bytes the table length), then
  structures. Type 3 (System Enclosure) holds the chassis type at offset 05h,
  bits 6:0 (bit 7 is the lock flag). This is the same value WMI shows as
  `Win32_SystemEnclosure.ChassisTypes`; reading the table directly needs no WMI
  or COM. (DMTF DSP0134, System Management BIOS Reference Specification,
  §7.4.1 "System Enclosure or Chassis Types".)
  - Laptop: 8 Portable, 9 Laptop, 10 Notebook, 11 Hand Held, 14 Sub Notebook,
    30 Tablet, 31 Convertible, 32 Detachable.
  - Desktop: 3 Desktop, 4 Low Profile Desktop, 5 Pizza Box, 6 Mini Tower,
    7 Tower, 13 All in One, 15 Space-saving, 16 Lunch Box, 17 Main Server
    Chassis, 23 Rack Mount, 24 Sealed-case PC, 25 Multi-system, 28 Blade
    Enclosure, 35 Mini PC, 36 Stick PC.
  - Anything else (1 Other, 2 Unknown, docking stations, …) says nothing useful.
- **API, fallback:** `GetSystemPowerStatus`: `BatteryFlag` 128 means no system
  battery, 255 means unknown, anything else a battery.
- **Order:** the chassis type wins. A desktop on a UPS can report a battery, so
  the battery is only asked when the chassis type says nothing.
- **Limits:** some machines (virtual machines, home-built PCs, a few cheap
  laptops) report Other or Unknown; then the battery decides. If neither can be
  read, Ithmo guesses desktop for a PC ("Ithmo couldn't tell, so it guessed").

## Linux and anything else

No detection yet: Ithmo guesses desktop. (Linux isn't a released target.)

## On the wire

The kind travels as an optional field that older versions ignore, so
`PROTOCOL_VERSION` stays 6:

- the UDP announcement's `kind` and the mDNS TXT record's `kind` (seen before
  pairing: the pairing list says "Mac laptop · nearby");
- the `Status` message (sent on every connection, after pairing, and when the
  kind changes), kept with the paired computer so it keeps its icon while it's
  asleep. The hello is unchanged.

A computer that sends no kind (0.6.0-beta.2 and older) keeps today's icon,
guessed from its name and system. A kind this version doesn't know (a phone or
tablet later) reads as unknown and gets the same guess.
