import { useCallback, useEffect, useRef, useState } from 'react'
import type { KeyboardEvent as ReactKeyboardEvent, ReactNode, RefObject } from 'react'
import { AnimatePresence, motion } from 'motion/react'
import {
  ArchiveIcon,
  ArrowRightIcon,
  ArrowsLeftRightIcon,
  CaretDownIcon,
  CaretLeftIcon,
  CheckIcon,
  ClipboardIcon,
  DesktopIcon,
  GearSixIcon,
  LaptopIcon,
  MagnifyingGlassIcon,
  NetworkIcon,
  PlusIcon,
  WifiHighIcon,
} from '@phosphor-icons/react'
import { EdgeGlow } from '../components/EdgeGlow/EdgeGlow'
import { Key } from '../components/Key/Key'
import { ModeSwitch } from '../components/ModeSwitch/ModeSwitch'
import { usePortal } from '../engine/context'
import { linkLabel } from '../engine/format'
import type { Device, Link, Panel, Peer, Side, World } from '../engine/types'
import { arrivalFor, glowFor } from '../engine/views'
import { names } from '../engine/words'
import { spring } from '../styles/motion'
import { AppWindow } from './AppWindow'
import { Foot } from './Details'
import { Stage } from './stage/Stage'
import { ClipSyncAsk } from './ClipSyncAsk'
import { UpdateNotice } from './UpdateNotice'
import { ClipNoticeCard } from './stage/Clipboard'
import { PairingLocked } from './stage/Connection'
import { WindowContext } from './WindowContext'
import { presenceOf, statusWords } from './deviceWords'
import type { Presence } from './deviceWords'
import s from './PortalWindow.module.css'

/** Settings and its two pages: a title and Done (or Back) take the device
    header's place, as on the board (07-settings) */
const pages: Partial<Record<Panel, { title: string; back?: Panel }>> = {
  settings: { title: 'Settings' },
  about: { title: 'About', back: 'settings' },
  advanced: { title: 'Advanced', back: 'settings' },
}

/** Everything inside the app window. `side` is the OS it runs on (its chrome).
    Top to bottom (the restyle boards): the title bar with Settings, the
    device header, the Send · Clipboard · Shelf switch, the stage card, the
    Details bar. */
export function PortalWindow({ side, native = false }: { side: Side; native?: boolean }) {
  const { world, dispatch } = usePortal()
  const page = world.panel ? pages[world.panel] : undefined
  // Mission 07 §4.6: an update waiting to be installed is a dot on the gear, not a banner
  const updateReady = world.update?.state === 'ready' || world.update?.state === 'available'

  return (
    <WindowContext value={side}>
      <AppWindow
        side={side}
        native={native}
        accessory={
          // Settings has its own Done: no gear while it's open (board 07)
          !page && (
            <span className={s.gear} data-badge={updateReady ? '' : undefined}>
              <Key
                size="sm"
                icon={<GearSixIcon />}
                aria-label="Settings"
                title={updateReady ? 'Settings · an update is ready (About)' : 'Settings'}
                aria-pressed={false}
                onClick={() => dispatch({ type: 'openPanel', panel: 'settings' })}
              />
            </span>
          )
        }
        glow={
          <EdgeGlow
            mode={glowFor(world)}
            link={world.sessions.find((x) => x.phase === 'transfer')?.linkAtEnd ?? 'wifi'}
            arrival={arrivalFor(world)}
          />
        }
      >
        {page ? <PageHeader title={page.title} back={page.back} /> : <DeviceHeader />}
        {!page && <Places side={side} />}
        {/* Anything that asks for a decision, between the switch and the
            stage. When the window is short this part scrolls, so the
            stage keeps room to work in (Mission 04 §1.5). */}
        {/* Mission 07 §4.6: nothing pending shows inside Settings */}
        {!page && (
          <div className={s.top}>
            {/* Someone may be guessing codes: said where it's seen (Settings and Pair another show it themselves) */}
            {world.panel !== 'add' && <PairingLocked />}
            <UpdateNotice />
            <ClipSyncAsk />
            {/* A copy that wasn't synced, said in the window, not only in Clipboard (review 05) */}
            {world.panel !== 'clipboard' && <ClipNoticeCard />}
          </div>
        )}
        <Stage />
        <Foot />
      </AppWindow>
    </WindowContext>
  )
}

/** "Settings" and Done; on its pages, the page's name and Back */
function PageHeader({ title, back }: { title: string; back?: Panel }) {
  const { dispatch } = usePortal()
  return (
    <div className={s.pageHead}>
      <h2 className={s.pageTitle}>{title}</h2>
      {back ? (
        <Key size="sm" icon={<CaretLeftIcon />} onClick={() => dispatch({ type: 'openPanel', panel: back })}>
          Back
        </Key>
      ) : (
        <Key size="sm" onClick={() => dispatch({ type: 'openPanel', panel: null })}>
          Done
        </Key>
      )}
    </div>
  )
}

/* ---- Places: Send · Clipboard · Shelf ------------------------------------ */

/** The segmented switch: a sunken tray, the place you're in a raised white
    cap. It replaces the title bar's Clipboard and Shelf keys. */
function Places({ side }: { side: Side }) {
  const { world, dispatch } = usePortal()
  const paired = world.peers.filter((p) => p.paired)
  const syncing = paired.filter((p) => p.clip?.mine)
  const here = !world.panel ? 'send' : world.panel === 'clipboard' ? 'clipboard' : world.panel === 'shelf' ? 'shelf' : null
  const go = (panel: Panel | null) => dispatch({ type: 'openPanel', panel })
  return (
    <div className={s.places}>
      <div className={s.tray} role="group" aria-label="Places">
        <button type="button" className={s.seg} aria-pressed={here === 'send'} onClick={() => go(null)}>
          <ArrowRightIcon weight="bold" aria-hidden />
          Send
        </button>
        {/* One job per place (Mission 05 §3): Clipboard needs a paired computer */}
        {paired.length > 0 && (
          <button type="button" className={s.seg} aria-pressed={here === 'clipboard'} onClick={() => go('clipboard')}>
            <ClipboardIcon aria-hidden />
            Clipboard
          </button>
        )}
        <button type="button" className={s.seg} aria-pressed={here === 'shelf'} onClick={() => go('shelf')}>
          <ArchiveIcon aria-hidden />
          Shelf
        </button>
      </div>
      {world.dev.projectTab && (
        <ModeSwitch
          id={side}
          value={world.mode}
          onChange={(mode) => dispatch({ type: 'setMode', mode })}
          locked={world.sessions.some((x) => x.phase === 'transfer' || x.phase === 'offer')}
        />
      )}
      {syncing.length > 0 && <SyncChip peers={paired} syncing={syncing} />}
    </div>
  )
}

/** Clipboard sync is never silent: a chip beside the switch while it's on */
function SyncChip({ peers, syncing }: { peers: Peer[]; syncing: Peer[] }) {
  const { world, dispatch } = usePortal()
  const active = syncing.filter((p) => p.clip?.theirs).map((p) => p.name)
  // Mission 07 §4.6: a computer that's away shows as its grey dot, not as
  // "sync waits"
  const words =
    world.clipboard?.paused !== undefined
      ? 'Clipboard sync paused'
      : active.length
          ? peers.length > 1
            ? `Clipboard sync: ${active.length === 1 ? active[0] : `${active.length} devices`}`
            : 'Clipboard sync on'
          : `Sync: waiting for ${names(syncing.map((p) => p.name))}`
  return (
    <button
      type="button"
      className={s.chip}
      data-sync=""
      title={
        active.length
          ? `Copies sync with ${names(active)}. Open the clipboard to pause or turn it off.`
          : 'Turned on here. Nothing syncs until the other side turns it on too.'
      }
      onClick={() => dispatch({ type: 'openPanel', panel: 'clipboard' })}
    >
      <ArrowsLeftRightIcon weight="bold" aria-hidden />
      <span className={s.chipWords}>{words}</span>
    </button>
  )
}

/* ---- The device header --------------------------------------------------- */


/** A device's system icon, everywhere (Mission 07 §4.1: no pictures) */
/** A laptop or a desktop. The system only says Mac or Windows, so a name
    that says which wins ("Studio iMac", "Old Laptop", Review 07) */
export function DeviceIcon({ device, ...rest }: { device?: Pick<Device, 'kind'> & { name?: string }; weight?: 'light' | 'regular' }) {
  const name = device?.name ?? ''
  const laptop = /book|laptop|notebook|surface|thinkpad/i.test(name)
    ? true
    : /imac|mac ?mini|mac ?studio|mac ?pro\b|desktop|tower|\bpc\b/i.test(name)
      ? false
      : device?.kind === 'mac'
  return laptop ? <LaptopIcon weight="light" {...rest} /> : <DesktopIcon weight="light" {...rest} />
}

/** What a computer is doing with this one right now, in a word or two:
    "Sending", "Receiving", "Paused", "Wants to send" */
function activity(w: World, id: string): string | undefined {
  const x = w.sessions.find((s) => s.peer === id && (s.phase === 'transfer' || s.phase === 'paused' || s.phase === 'offer'))
  if (!x) return undefined
  if (x.phase === 'paused') return x.resuming ? 'Resuming…' : 'Paused'
  if (x.phase === 'offer') return x.direction === 'in' ? 'Wants to send' : 'Asked to accept'
  if (x.linkNote === 'stalled') return 'Reconnecting…'
  return x.direction === 'out' ? 'Sending' : 'Receiving'
}


/** The device panel (boards 09, 10): the computer being paired with; the
    one files go to; with several ticked, their tiles and "3 computers"; with
    nothing paired, searching. One component in every case, so the chooser
    stays open while you tick. */
function DeviceHeader() {
  const { world } = usePortal()
  const paired = world.peers.filter((p) => p.paired)
  // Mission 07 §4.2: a choice only when there is one
  const several = paired.length > 1
  if (world.pairing && world.focus) return <Header {...peerLook(world, world.focus)} />
  if (!several) {
    // Nothing paired: no computer singled out (Mission 05 §1.8), unless one
    // is being paired with or was removed
    return <Header {...peerLook(world, paired.length || world.focus?.status === 'revoked' ? world.focus : undefined)} />
  }
  const chosen = paired.filter((p) => world.target.includes(p.id))
  // Mission 08 §4.6: where files go is chosen on Send ("Send to"), not here
  if (chosen.length === 1) return <Header {...peerLook(world, chosen[0])} />
  return <Header {...groupLook(world, chosen.length ? chosen : paired)} />
}

interface Look {
  /** One tile per computer (several: overlapping, at most 4 then "+N") */
  tiles: { key: string; icon: ReactNode }[]
  more?: number
  name: string
  meta: string
  presence: Presence
  link?: Link
}

/** At most this many tiles side by side; the rest is a "+N" tile */
const MAX_TILES = 4

/** One device: its system icon, its name, "Windows · Connected", its link */
function peerLook(world: World, peer?: Peer): Look {
  const nearby = world.peers.filter((p) => !p.paired).length
  if (!peer) {
    return {
      tiles: [{ key: 'search', icon: <MagnifyingGlassIcon weight="light" /> }],
      name: nearby ? 'Nothing paired yet' : 'No computer yet',
      meta: nearby ? `${nearby} nearby` : 'Searching this network',
      presence: 'off',
    }
  }
  const pairing = world.pairing && world.pairing.peer === peer.id
  const doing = activity(world, peer.id)
  const state = pairing
    ? world.pairing?.step === 'paired'
      ? 'Paired'
      : world.pairing?.failed
        ? 'Not paired'
        : 'Pairing'
    : (doing ?? (peer.status === 'incompatible' && peer.outdated === 'self' ? 'Newer version' : statusWords[peer.status]))
  // One colour per state (Review 07): paused is orange whoever paused it,
  // on its way back is hollow
  const presence: Presence = pairing
    ? world.pairing?.step === 'paired'
      ? 'on'
      : 'off'
    : doing === 'Reconnecting…' || doing === 'Resuming…'
      ? 'trying'
      : doing === 'Paused'
        ? 'warn'
        : presenceOf(peer.status)
  return {
    tiles: [{ key: peer.id, icon: <DeviceIcon device={peer} /> }],
    name: peer.name,
    meta: `${peer.os} · ${state}`,
    presence,
    link: peer.status === 'connected' && doing !== 'Reconnecting…' ? peer.link : undefined,
  }
}

/** Several computers ticked: their tiles, how many, their names; the dot is
    green only when every one is connected, else the most honest state */
function groupLook(world: World, peers: Peer[]): Look {
  const all = peers.map((p) => (activity(world, p.id) === 'Reconnecting…' ? 'connecting' : p.status))
  const presence: Presence = all.every((x) => x === 'connected')
    ? 'on'
    : all.some((x) => x === 'unreachable' || x === 'incompatible')
      ? 'warn'
      : all.some((x) => x === 'connecting')
        ? 'trying'
        : 'off'
  const shown = peers.length > MAX_TILES ? peers.slice(0, MAX_TILES) : peers
  return {
    tiles: shown.map((p) => ({ key: p.id, icon: <DeviceIcon device={p} /> })),
    more: peers.length - shown.length || undefined,
    name: `${peers.length} computers`,
    meta: peers.map((p) => p.name).join(', '),
    presence,
  }
}

/** The panel itself: the tiles, the name, its line with the dot; Change ▾
    (several paired) or the Wi-Fi / Ethernet chip (one) */
function Header({ tiles, more, name, meta, presence, link, chooser = false }: Look & { chooser?: boolean }) {
  const { world, dispatch } = usePortal()
  const [open, setOpen] = useState(false)
  const change = useRef<HTMLButtonElement>(null)
  // "Send with Ithmo" staged files: with a choice of where, the chooser
  // opens (once the devices are known); then the request is forgotten
  const [seen, setSeen] = useState<number | undefined>(undefined)
  if (chooser && world.ready && world.chooseAt && world.chooseAt !== seen) {
    setSeen(world.chooseAt)
    setOpen(true)
  }
  useEffect(() => {
    if (world.ready && world.chooseAt) dispatch({ type: 'chooseTargetShown' })
  }, [world.ready, world.chooseAt, dispatch])
  const close = useCallback((refocus: boolean) => {
    setOpen(false)
    if (refocus) change.current?.focus()
  }, [])
  return (
    <div className={s.headerWrap}>
      <div className={s.header} data-open={open ? '' : undefined}>
        <span className={s.tiles} aria-hidden>
          {tiles.map((t, i) => (
            <span key={t.key} className={s.tile} style={{ zIndex: tiles.length + 1 - i }} data-behind={i < tiles.length - 1 || more ? '' : undefined}>
              {t.icon}
            </span>
          ))}
          {more && (
            <span className={s.tile} data-more="">
              +{more}
            </span>
          )}
        </span>
        <div className={s.headText}>
          <p className={s.name}>{name}</p>
          <p className={s.meta}>
            <span className={s.dot} data-presence={presence} aria-hidden />
            <span className={s.metaText} data-ellipsis="" title={meta}>
              {meta}
            </span>
          </p>
        </div>
        {chooser ? (
          <Key
            ref={change}
            size="sm"
            className={s.change}
            aria-haspopup="dialog"
            aria-expanded={open}
            onClick={() => setOpen((o) => !o)}
          >
            Change
            <CaretDownIcon weight="bold" className={s.caret} aria-hidden />
          </Key>
        ) : (
          link && <LinkPill link={link} />
        )}
      </div>
      <AnimatePresence>
        {open && (
          <Chooser onClose={close} change={change} />
        )}
      </AnimatePresence>
    </div>
  )
}

/** One device's header (also used by the design lab) */
export function PeerHeader({ peer, chooser = false }: { peer?: Peer; chooser?: boolean }) {
  const { world } = usePortal()
  return <Header {...peerLook(world, peer)} chooser={chooser} />
}

/** A computer can be ticked while it's connected or on its way back */
// Mission 08 §1.9: only a connected computer can be ticked (a connecting
// one showed as tickable for a few seconds, then greyed out)
const tickable = (p: Peer) => p.status === 'connected'

/** The chooser (board 10): a card under the panel, the rest of the window
    dimmed. "Send to" and Select all; a row per paired computer with a tick
    box (unreachable ones greyed, not tickable; at least one stays ticked);
    Pair another computer and Done. Esc, a click outside or Done close it. */
function Chooser({ onClose, change }: { onClose: (refocus: boolean) => void; change: RefObject<HTMLButtonElement | null> }) {
  const { world, dispatch } = usePortal()
  const card = useRef<HTMLDivElement>(null)
  const paired = world.peers.filter((p) => p.paired)
  const reachable = paired.filter(tickable)

  // Focus goes into the card; a click outside it (not on Change) closes it
  useEffect(() => {
    card.current?.querySelector<HTMLElement>('[role="checkbox"]:not([aria-disabled="true"]), button')?.focus()
    const onDown = (e: PointerEvent) => {
      const t = e.target as Node
      if (!card.current?.contains(t) && !change.current?.contains(t)) onClose(false)
    }
    window.addEventListener('pointerdown', onDown)
    return () => window.removeEventListener('pointerdown', onDown)
  }, [onClose, change])

  const toggle = (p: Peer) => {
    const on = world.target.includes(p.id)
    if (!on && !tickable(p)) return
    const next = on ? world.target.filter((t) => t !== p.id) : [...world.target, p.id]
    if (next.length) dispatch({ type: 'setTarget', ids: next })
  }
  const allOn = reachable.length > 0 && reachable.every((p) => world.target.includes(p.id))
  const onKey = (e: ReactKeyboardEvent) => {
    if (e.key === 'Escape') {
      e.preventDefault()
      e.stopPropagation()
      onClose(true)
    }
  }

  return (
    <>
      <motion.div
        className={s.scrim}
        aria-hidden
        initial={{ opacity: 0 }}
        animate={{ opacity: 1 }}
        exit={{ opacity: 0 }}
        transition={{ duration: 0.16 }}
      />
      <motion.div
        ref={card}
        className={s.chooserCard}
        role="dialog"
        aria-label="Send to"
        initial={{ opacity: 0, y: -6 }}
        animate={{ opacity: 1, y: 0 }}
        exit={{ opacity: 0, y: -6 }}
        transition={{ duration: 0.16 }}
        onKeyDown={onKey}
      >
        <div className={s.chooserHead}>
          <span className={s.chooserLabel}>Send to</span>
          {/* Only offered when it would tick something (Review 07) */}
          {!allOn && (
            <button
              type="button"
              className={s.selectAll}
              onClick={() => dispatch({ type: 'setTarget', ids: [...new Set([...world.target.filter((id) => paired.some((p) => p.id === id)), ...reachable.map((p) => p.id)])] })}
            >
              Select all
            </button>
          )}
        </div>
        <div className={s.rows}>
          {paired.map((p) => {
            const on = world.target.includes(p.id)
            const can = tickable(p)
            // What it's doing, when it's busy; else its system and how it's connected
            const how = activity(world, p.id) ?? (p.status === 'connected' ? (p.link ? `${p.os} · ${linkLabel[p.link]}` : p.os) : statusWords[p.status])
            return (
              <button
                key={p.id}
                type="button"
                role="checkbox"
                aria-checked={on}
                aria-disabled={!on && !can ? true : undefined}
                className={s.row}
                data-on={on ? '' : undefined}
                data-off={can ? undefined : ''}
                onClick={() => toggle(p)}
              >
                <span className={s.rowTile} aria-hidden>
                  <DeviceIcon device={p} />
                </span>
                <span className={s.rowText}>
                  <span className={s.rowName}>{p.name}</span>
                  <span className={s.rowMeta}>
                    <span className={s.dot} data-presence={presenceOf(p.status)} aria-hidden />
                    {how}
                  </span>
                </span>
                <span className={s.tickBox} data-on={on ? '' : undefined} aria-hidden>
                  {on && <CheckIcon weight="bold" />}
                </span>
              </button>
            )
          })}
        </div>
        <span className={s.chooserRule} role="separator" />
        <div className={s.chooserFoot}>
          <Key
            size="sm"
            icon={<PlusIcon weight="bold" />}
            onClick={() => {
              onClose(false)
              dispatch({ type: 'openPanel', panel: 'add' })
            }}
          >
            Pair another computer
          </Key>
          <Key size="sm" variant="ink" onClick={() => onClose(true)}>
            Done
          </Key>
        </div>
      </motion.div>
    </>
  )
}

/** Wi-Fi or Ethernet, only once the app knows which */
export function LinkPill({ link }: { link: Link }) {
  return (
    <motion.span layout transition={spring.ui} className={s.chip} data-link={link}>
      <AnimatePresence mode="popLayout" initial={false}>
        <motion.span
          key={link}
          className={s.chipInner}
          initial={{ opacity: 0, y: 6 }}
          animate={{ opacity: 1, y: 0 }}
          exit={{ opacity: 0, y: -6 }}
          transition={spring.ui}
        >
          {link === 'cable' || link === 'ethernet' ? <NetworkIcon weight="bold" aria-hidden /> : <WifiHighIcon weight="bold" aria-hidden />}
          {linkLabel[link]}
        </motion.span>
      </AnimatePresence>
    </motion.span>
  )
}
