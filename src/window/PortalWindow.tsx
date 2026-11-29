import { useEffect, useRef, useState } from 'react'
import type { KeyboardEvent as ReactKeyboardEvent, ReactNode } from 'react'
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
  DevicesIcon,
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
import { ClipSyncAsk, ReceiveNote, ShelfShareAsk } from './ClipSyncAsk'
import { UpdateNotice } from './UpdateNotice'
import { MiniStage } from './MiniWindow'
import { useMini } from './useMini'
import { ClipNoticeCard } from './stage/Clipboard'
import { PairingLocked } from './stage/Connection'
import { WindowContext } from './WindowContext'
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
  const mini = useMini()

  return (
    <WindowContext value={side}>
      <AppWindow
        side={side}
        native={native}
        accessory={
          // Settings has its own Done: no gear while it's open (board 07)
          !page && (
            <Key
              size="sm"
              icon={<GearSixIcon />}
              aria-label="Settings"
              title="Settings"
              aria-pressed={false}
              onClick={() => dispatch({ type: 'openPanel', panel: 'settings' })}
            />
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
        {/* Mission 05 §5: a really small window is just the drop icon */}
        {mini ? (
          <MiniStage />
        ) : (
          <>
            {page ? <PageHeader title={page.title} back={page.back} /> : <DeviceHeader />}
            {!page && <Places side={side} />}
            {/* Anything that asks for a decision, between the switch and the
                stage. When the window is short this part scrolls, so the
                stage keeps room to work in (Mission 04 §1.5). */}
            <div className={s.top}>
              {/* Someone may be guessing codes: said where it's seen (Settings and Pair another show it themselves) */}
              {world.panel !== 'settings' && world.panel !== 'add' && <PairingLocked />}
              <UpdateNotice />
              <ClipSyncAsk />
              <ShelfShareAsk />
              <ReceiveNote />
              {/* A copy that wasn't synced, said in the window, not only in Clipboard (review 05) */}
              {world.panel !== 'clipboard' && <ClipNoticeCard />}
            </div>
            <Stage />
            <Foot />
          </>
        )}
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
  // Agreed, but none of them is here: copies made now aren't sent
  const allAway = active.length > 0 && syncing.filter((p) => p.clip?.theirs).every((p) => p.status !== 'connected')
  const words =
    world.clipboard?.paused !== undefined
      ? 'Clipboard sync paused'
      : allAway
        ? 'Clipboard sync waits'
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

const statusWords: Record<Peer['status'], string> = {
  connected: 'Connected',
  connecting: 'Connecting…',
  unreachable: 'Not reachable',
  disconnected: 'Disconnected',
  nearby: 'Not paired',
  incompatible: 'Older version',
  revoked: 'Removed this computer',
}

/** A device's system icon, everywhere (the restyle: pictures aren't shown;
    their data stays for Mission 07) */
export function DeviceIcon({ device, ...rest }: { device?: Pick<Device, 'kind'> & Partial<Pick<Device, 'id' | 'picture'>>; weight?: 'light' | 'regular' }) {
  return device?.kind === 'mac' ? <LaptopIcon weight="light" {...rest} /> : <DesktopIcon weight="light" {...rest} />
}

/** What a computer is doing with this one right now, in a word or two:
    "Sending", "Receiving", "Paused", "Wants to send" */
function activity(w: World, id: string): string | undefined {
  const x = w.sessions.find((s) => s.peer === id && (s.phase === 'transfer' || s.phase === 'paused' || s.phase === 'offer'))
  if (!x) return undefined
  if (x.phase === 'paused') return 'Paused'
  if (x.phase === 'offer') return x.direction === 'in' ? 'Wants to send' : 'Asked to accept'
  if (x.linkNote === 'stalled') return 'Reconnecting…'
  return x.direction === 'out' ? 'Sending' : 'Receiving'
}

/** The dot's colour: connected green, trying hollow, trouble orange, else grey */
type Presence = 'on' | 'trying' | 'warn' | 'off'
function presenceOf(status: Peer['status'] | 'searching'): Presence {
  if (status === 'connected') return 'on'
  if (status === 'connecting') return 'trying'
  if (status === 'unreachable' || status === 'incompatible') return 'warn'
  return 'off'
}

/** Which header: the computer being paired with; the one you send to; with
    several ticked, how many ("3 computers"); with nothing paired, searching.
    One component in every case, so the ▾ menu stays open while you tick. */
function DeviceHeader() {
  const { world } = usePortal()
  const paired = world.peers.filter((p) => p.paired)
  const several = paired.length > 1
  if (world.pairing && world.focus) return <Header {...peerLook(world, world.focus)} chooser={several} />
  if (!several) {
    // Nothing paired: no computer singled out (Mission 05 §1.8), unless one
    // is being paired with or was removed
    return <Header {...peerLook(world, paired.length || world.focus?.status === 'revoked' ? world.focus : undefined)} />
  }
  const chosen = paired.filter((p) => world.target.includes(p.id))
  if (chosen.length === 1) return <Header {...peerLook(world, chosen[0])} chooser />
  return <Header {...groupLook(chosen.length ? chosen : paired)} chooser />
}

interface Look {
  icon: ReactNode
  name: string
  meta: string
  presence: Presence
  link?: Link
}

/** One device: its system icon, its name, "Windows · Connected", its link */
function peerLook(world: World, peer?: Peer): Look {
  const nearby = world.peers.filter((p) => !p.paired).length
  if (!peer) {
    return {
      icon: <MagnifyingGlassIcon weight="light" />,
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
  const presence: Presence = pairing ? (world.pairing?.step === 'paired' ? 'on' : 'off') : doing === 'Reconnecting…' ? 'trying' : presenceOf(peer.status)
  return {
    icon: <DeviceIcon device={peer} />,
    name: peer.name,
    meta: `${peer.os} · ${state}`,
    presence,
    link: peer.status === 'connected' && doing !== 'Reconnecting…' ? peer.link : undefined,
  }
}

/** Several computers ticked: how many, and how they stand */
function groupLook(peers: Peer[]): Look {
  const connected = peers.filter((p) => p.status === 'connected').length
  const connecting = peers.filter((p) => p.status === 'connecting').length
  const parts = [
    `${connected} connected`,
    connecting ? `${connecting} connecting` : '',
    peers.length - connected - connecting ? `${peers.length - connected - connecting} not reachable` : '',
  ].filter(Boolean)
  const links = new Set(peers.map((p) => p.link))
  const [link] = [...links]
  return {
    icon: <DevicesIcon weight="light" />,
    name: `${peers.length} computers`,
    meta: parts.join(' · '),
    presence: connected ? 'on' : connecting ? 'trying' : 'off',
    link: connected === peers.length && links.size === 1 ? link : undefined,
  }
}

/** The header itself: the keycap tile, the name big with ▾, its line with the dot, the chip */
function Header({ icon, name, meta, presence, link, chooser = false }: Look & { chooser?: boolean }) {
  return (
    <div className={s.header}>
      <span className={s.tile} aria-hidden>
        <span className={s.tileFace}>{icon}</span>
      </span>
      <div className={s.headText}>
        <div className={s.nameRow}>
          <p className={s.name}>{name}</p>
          {chooser && <Chooser />}
        </div>
        <p className={s.meta}>
          <span className={s.dot} data-presence={presence} aria-hidden />
          {meta}
        </p>
      </div>
      {link && <LinkPill link={link} />}
    </div>
  )
}

/** One device's header (also used by the design lab) */
export function PeerHeader({ peer, chooser = false }: { peer?: Peer; chooser?: boolean }) {
  const { world } = usePortal()
  return <Header {...peerLook(world, peer)} chooser={chooser} />
}

/** ▾: every paired computer, ticked where files and the clipboard go (the
    selection works as before: at least one stays ticked), then Pair
    another computer */
function Chooser() {
  const { world, dispatch } = usePortal()
  const [open, setOpen] = useState(false)
  const button = useRef<HTMLButtonElement>(null)
  const menu = useRef<HTMLDivElement>(null)
  const paired = world.peers.filter((p) => p.paired)

  // Outside click closes; focus goes into the menu when it opens
  useEffect(() => {
    if (!open) return
    menu.current?.querySelector<HTMLElement>('[role^="menuitem"]')?.focus()
    const onDown = (e: PointerEvent) => {
      if (!menu.current?.contains(e.target as Node) && !button.current?.contains(e.target as Node)) setOpen(false)
    }
    window.addEventListener('pointerdown', onDown)
    return () => window.removeEventListener('pointerdown', onDown)
  }, [open])

  const close = () => {
    setOpen(false)
    button.current?.focus()
  }
  const toggle = (id: string) => {
    const on = world.target.includes(id)
    const next = on ? world.target.filter((t) => t !== id) : [...world.target, id]
    if (next.length) dispatch({ type: 'setTarget', ids: next })
  }
  const onKey = (e: ReactKeyboardEvent) => {
    const items = [...(menu.current?.querySelectorAll<HTMLElement>('[role^="menuitem"]') ?? [])]
    const at = items.indexOf(document.activeElement as HTMLElement)
    if (e.key === 'Escape') {
      e.preventDefault()
      e.stopPropagation()
      close()
    } else if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault()
      items[(at + (e.key === 'ArrowDown' ? 1 : -1) + items.length) % items.length]?.focus()
    } else if (e.key === 'Tab') {
      setOpen(false)
    }
  }

  return (
    <span className={s.chooser}>
      <button
        ref={button}
        type="button"
        className={s.caret}
        aria-label="Choose where files go"
        title="Choose where files go"
        aria-haspopup="menu"
        aria-expanded={open}
        onClick={() => setOpen((o) => !o)}
      >
        <CaretDownIcon weight="bold" aria-hidden />
      </button>
      <AnimatePresence>
        {open && (
          <motion.div
            ref={menu}
            className={s.menu}
            role="menu"
            aria-label="Where files and the clipboard go"
            initial={{ opacity: 0, y: -4 }}
            animate={{ opacity: 1, y: 0 }}
            exit={{ opacity: 0, y: -4 }}
            transition={{ duration: 0.16 }}
            onKeyDown={onKey}
          >
            {paired.map((p) => {
              const on = world.target.includes(p.id)
              // What it's doing, when it's busy; else how it's connected
              const how = activity(world, p.id) ?? (p.status === 'connected' && p.link ? linkLabel[p.link] : statusWords[p.status])
              return (
                <button
                  key={p.id}
                  type="button"
                  role="menuitemcheckbox"
                  aria-checked={on}
                  className={s.menuItem}
                  title={on ? 'Files and the clipboard go there. Click to leave it out.' : 'Click to send there too.'}
                  onClick={() => toggle(p.id)}
                >
                  <span className={s.tick} data-on={on ? '' : undefined} aria-hidden>
                    {on && <CheckIcon weight="bold" />}
                  </span>
                  <span className={s.menuIcon} aria-hidden>
                    <DeviceIcon device={p} />
                  </span>
                  <span className={s.menuText}>
                    <span className={s.menuName}>{p.name}</span>
                    <span className={s.menuMeta}>
                      <span className={s.dot} data-presence={presenceOf(p.status)} aria-hidden />
                      {how}
                    </span>
                  </span>
                </button>
              )
            })}
            <span className={s.menuRule} role="separator" />
            <button
              type="button"
              role="menuitem"
              className={s.menuItem}
              onClick={() => {
                setOpen(false)
                dispatch({ type: 'openPanel', panel: 'add' })
              }}
            >
              <span className={s.tick} data-add="" aria-hidden>
                <PlusIcon weight="bold" />
              </span>
              <span className={s.menuName}>Pair another computer</span>
            </button>
          </motion.div>
        )}
      </AnimatePresence>
    </span>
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
