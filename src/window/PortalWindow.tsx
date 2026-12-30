import { useCallback, useEffect, useLayoutEffect, useRef, useState } from 'react'
import type { ReactNode } from 'react'
import {
  ArchiveIcon,
  ArrowRightIcon,
  CaretLeftIcon,
  CheckIcon,
  ClipboardIcon,
  DesktopIcon,
  GearSixIcon,
  LaptopIcon,
  MagnifyingGlassIcon,
  PlusIcon,
} from '@phosphor-icons/react'
import { EdgeGlow } from '../components/EdgeGlow/EdgeGlow'
import { Key } from '../components/Key/Key'
import { ModeSwitch } from '../components/ModeSwitch/ModeSwitch'
import { core } from '../core/bridge'
import { usePortal } from '../engine/context'
import { bringBack, keepDrafts, tellWriting } from '../engine/shelfNote'
import type { Device, Panel, Peer, Side, World } from '../engine/types'
import { shorter } from '../engine/transferState'
import { arrivalFor, busyWith, canGet as canGetNow, glowFor, viewFor } from '../engine/views'
import { AppWindow } from './AppWindow'
import { Welcome } from './Welcome'
import { Foot } from './Details'
import { QuitAsk } from './QuitAsk'
import { ReportSheet } from './ReportSheet'
import { Stage } from './stage/Stage'
import { ClipSyncAsk } from './ClipSyncAsk'
import { ClipSyncSwitch } from './ClipSyncSwitch'
import { UpdateNotice } from './UpdateNotice'
import { PairingLocked } from './stage/Connection'
import { WindowContext } from './WindowContext'
import { WindowNote } from './WindowNote'
import { useArrivals } from './useArrivals'
import { isLaptop, peerState } from './deviceWords'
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
  useTellWriting()
  useArrivals()
  const page = world.panel ? pages[world.panel] : undefined
  const view = viewFor(world)
  // The share card at the clipboard switch: its own key opens it, and the Clipboard tip's
  const [choosing, setChoosing] = useState(false)
  const standalone = view === 'pairing' || view === 'owner' || view === 'add'
  // Mission 07 §4.6: an update waiting to be installed is a dot on the gear, not a banner
  const updateReady = world.update?.state === 'ready' || world.update?.state === 'available'

  // Mission 09 §2.1: the welcome, once, before the window's own content;
  // a pairing asked from the other computer meanwhile shows over it
  if (world.firstRun === 'welcome' && !world.pairing)
    return (
      <WindowContext value={side}>
        <AppWindow side={side} native={native} bare>
          <Welcome />
          <WindowNote />
          <QuitAsk />
        </AppWindow>
      </WindowContext>
    )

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
                title={updateReady ? 'Settings · an update is ready (General)' : 'Settings'}
                aria-pressed={false}
                onClick={() => dispatch({ type: 'openPanel', panel: 'settings' })}
              />
            </span>
          )
        }
        glow={
          <EdgeGlow
            mode={world.settings.edgeLight ? glowFor(world) : 'off'}
            link={world.sessions.find((x) => x.phase === 'transfer')?.linkAtEnd ?? 'wifi'}
            arrival={world.settings.edgeLight ? arrivalFor(world) : null}
          />
        }
      >
        {page ? <PageHeader title={page.title} back={page.back} /> : <DeviceHeader />}
        {/* Pairing, "Is this your computer?" and the pairing list stand alone
            (the owner's boards 1 and 6): no places switch over them */}
        {!page && !standalone && <Places side={side} choosing={choosing} setChoosing={setChoosing} />}
        {!page && standalone && <div className={s.noPlaces} />}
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
          </div>
        )}
        <Stage />
        <WindowNote onChoose={() => setChoosing(true)} />
        <Foot />
        {/* Over whatever is there, which stays where it is (Mission 11 §11.2) */}
        <ReportSheet />
        <QuitAsk />
      </AppWindow>
    </WindowContext>
  )
}

/** The app hears whether something typed here would be lost: Quit asks first then, and so does a restart for an
    update (quit.rs, updates.rs). What isn't private is written down while it's typed, and it's back after a start.
    From this window only: the small accept window has a memory of its own, and nothing is typed there. */
function useTellWriting() {
  useEffect(() => tellWriting((on) => void core.writing(on).catch((e: unknown) => console.error('writing', e))), [])
  useEffect(() => {
    let stop: (() => void) | null = null
    let gone = false
    void core
      .draft()
      .then(
        (had) => (bringBack(had), had),
        (e: unknown) => void console.error('draft', e),
      )
      // (not before: an empty box would be taken for an emptied one)
      .then((had) => {
        if (!gone) stop = keepDrafts(core.keepDraft, had)
      })
    return () => {
      gone = true
      stop?.()
    }
  }, [])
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
function Places({ side, choosing, setChoosing }: { side: Side; choosing: boolean; setChoosing: (open: boolean) => void }) {
  const { world, dispatch } = usePortal()
  const paired = world.peers.filter((p) => p.paired)
  const here = !world.panel ? 'send' : world.panel === 'clipboard' ? 'clipboard' : world.panel === 'shelf' ? 'shelf' : null
  const go = (panel: Panel | null) => dispatch({ type: 'openPanel', panel })
  // Mission 08 §6.5: offers waiting for an answer, the same count as the
  // Dock or taskbar badge, where they're answered
  const waiting = world.sessions.filter((x) => x.phase === 'offer' && x.direction === 'in').length
  return (
    <div className={s.places}>
      <div className={s.tray} role="group" aria-label="Places">
        <button type="button" className={s.seg} aria-pressed={here === 'send'} onClick={() => go(null)}>
          <ArrowRightIcon weight="bold" aria-hidden />
          Send
          {waiting > 0 && (
            <span className={s.badge} role="status" aria-label={`${waiting} waiting for your answer`}>
              {waiting}
            </span>
          )}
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
      {/* Mission 10 §3.1: the clipboard switch, on every tab, at the right end */}
      <ClipSyncSwitch open={choosing} setOpen={setChoosing} />
      {world.dev.projectTab && (
        <ModeSwitch
          id={side}
          value={world.mode}
          onChange={(mode) => dispatch({ type: 'setMode', mode })}
          locked={world.sessions.some((x) => x.phase === 'transfer' || x.phase === 'offer')}
        />
      )}
    </div>
  )
}


/* ---- The device header --------------------------------------------------- */


/** A device's system icon, everywhere (Mission 07 §4.1: no pictures): a
    laptop or a desktop, by what the computer says it is (Mission 09 §2.3),
    else by its name */
export function DeviceIcon({
  device,
  ...rest
}: {
  device?: Pick<Device, 'kind' | 'form'> & { name?: string }
  weight?: 'light' | 'regular'
}) {
  const laptop = device ? isLaptop(device) : false
  return laptop ? <LaptopIcon weight="light" {...rest} /> : <DesktopIcon weight="light" {...rest} />
}

/** The device panel. One paired computer (or one being paired with, or
    none): the big header, its name and one line (board 09; the owner's Send
    review, board 5). Several: one tile per paired computer to choose where
    files and copies go, and + to pair another (the owner's Send review,
    boards 1 to 4). */
function DeviceHeader() {
  const { world, dispatch } = usePortal()
  const paired = world.peers.filter((p) => p.paired)
  // "Send with Ithmo" asked for the choice of where: the tiles are always
  // in view, so the request is only forgotten
  useEffect(() => {
    if (world.ready && world.chooseAt) dispatch({ type: 'chooseTargetShown' })
  }, [world.ready, world.chooseAt, dispatch])
  // Pairing: that computer's own panel, until it's paired; then, with others
  // paired too, the tiles with it "Just paired" (board 1)
  if (world.pairing && world.focus && !(world.pairing.step === 'paired' && paired.length > 1)) return <Header {...peerLook(world, world.focus)} />
  // Nothing paired: no computer singled out (Mission 05 §1.8), unless one
  // is being paired with or was removed
  if (paired.length < 2) return <Header {...peerLook(world, paired.length || world.focus?.status === 'revoked' ? world.focus : undefined)} />
  return <DevicePicker paired={paired} />
}

interface Look {
  icon: ReactNode
  name: string
  meta: string
  presence: Presence
}

/** One device: its system icon, its name, "Windows · Connected" */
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
  const state = pairing ? (world.pairing?.step === 'paired' ? 'Paired' : world.pairing?.failed ? 'Not paired' : 'Pairing') : undefined
  const now = peerState(world, peer)
  return {
    icon: <DeviceIcon device={peer} />,
    name: peer.name,
    meta: `${peer.os} · ${state ?? now.word}`,
    presence: pairing ? (world.pairing?.step === 'paired' ? 'on' : 'off') : now.presence,
  }
}

/** The big panel: the tile, the name, its line with the dot */
function Header({ icon, name, meta, presence }: Look) {
  return (
    <div className={s.headerWrap}>
      <div className={s.header}>
        <span className={s.tile} aria-hidden>
          {icon}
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
        {/* No Wi-Fi pill on the header (the owner's rule, review 08): how it's
            connected is in Details and the connection check */}
      </div>
    </div>
  )
}

/** One device's header (the design lab) */
export function PeerHeader({ peer }: { peer?: Peer }) {
  const { world } = usePortal()
  return <Header {...peerLook(world, peer)} />
}

/** How it goes with a computer, on its tile: the whole word wherever there's room for it, else its shorter form
    (`shorter`); never cut (Mission 12 §12). Decided before it's painted, and again whenever the tile gets another width
    or the word does (its letters can come later than the tile) */
function TileWord({ word }: { word: string }) {
  const el = useRef<HTMLSpanElement>(null)
  const whole = useRef<HTMLSpanElement>(null)
  const [tight, setTight] = useState(false)
  const short = shorter(word)
  useLayoutEffect(() => {
    const [box, words] = [el.current, whole.current]
    const row = box?.parentElement
    if (!box || !words || !row) return
    const look = () => setTight(words.getBoundingClientRect().width > row.getBoundingClientRect().right - box.getBoundingClientRect().left)
    look()
    const ro = new ResizeObserver(look)
    ro.observe(row)
    ro.observe(words)
    return () => ro.disconnect()
  }, [word])
  const cut = tight && short !== word
  return (
    <span ref={el} className={s.metaText} data-state-word="">
      <span ref={whole} className={s.wholeWord} data-hidden={cut ? '' : undefined}>
        {word}
      </span>
      {cut && short}
    </span>
  )
}

/** Several paired computers (the owner's Send review): a tile each, its
    icon, name and one status line. A connected one is chosen with a tap
    (white, a dark outline, a tick on its icon) and another tap adds the
    next; one always stays chosen. One that isn't connected is greyed with
    its reason and can't be chosen; if it was chosen it's chosen again when
    it's back. One with a transfer under way stays as it is while it's away:
    what's added now goes there too, once it's back (Mission 11 §3.2). The tiles scroll sideways when they don't fit; + pairs another. */
export function DevicePicker({ paired }: { paired: Peer[] }) {
  const { world, dispatch } = usePortal()
  const row = useRef<HTMLDivElement>(null)
  const [fade, setFade] = useState<{ start: boolean; end: boolean }>({ start: false, end: false })
  // Fade an edge only where there's more to scroll to
  const measure = useCallback(() => {
    const el = row.current
    if (!el) return
    const start = el.scrollLeft > 1
    const end = el.scrollLeft + el.clientWidth < el.scrollWidth - 1
    setFade((f) => (f.start === start && f.end === end ? f : { start, end }))
  }, [])
  useEffect(() => {
    const el = row.current
    if (!el) return
    measure()
    const ro = new ResizeObserver(measure)
    ro.observe(el)
    for (const child of el.children) ro.observe(child)
    return () => ro.disconnect()
  }, [measure, paired.length])
  // As it's shown (item 21: a computer that has just come back is grey until it has stayed, and can be ticked)
  const canGet = (p: Peer) => p.status === 'connected' || !!busyWith(world, p.id)
  const chosen = paired.filter((p) => canGet(p) && world.target.includes(p.id))
  const toggle = (p: Peer) => {
    if (!canGet(p) && !canGetNow(p)) return
    // (without its tick on the screen, a press gives it one)
    const on = canGet(p) && world.target.includes(p.id)
    if (!on && world.target.includes(p.id)) return
    // One always stays chosen
    if (on && chosen.length === 1 && chosen[0].id === p.id) return
    dispatch({ type: 'setTarget', ids: on ? world.target.filter((t) => t !== p.id) : [...world.target, p.id] })
  }
  return (
    <div className={s.headerWrap}>
      <div className={s.header} data-picker="">
        <div
          ref={row}
          className={s.picks}
          role="group"
          aria-label="Send to"
          data-scroll-x=""
          data-fade-start={fade.start ? '' : undefined}
          data-fade-end={fade.end ? '' : undefined}
          onScroll={measure}
        >
          {paired.map((p) => {
            const can = canGet(p)
            const on = can && world.target.includes(p.id)
            const { word, presence } = peerState(world, p)
            return (
              <button
                key={p.id}
                type="button"
                role="checkbox"
                aria-checked={on}
                aria-disabled={can || canGetNow(p) ? undefined : true}
                aria-label={`${p.name}, ${word}`}
                title={`${p.name}, ${word}`}
                className={s.pick}
                data-on={on ? '' : undefined}
                data-off={can ? undefined : ''}
                onClick={() => toggle(p)}
              >
                <span className={s.pickTile} aria-hidden>
                  <DeviceIcon device={p} />
                  {on && (
                    <span className={s.pickTick}>
                      <CheckIcon weight="bold" />
                    </span>
                  )}
                </span>
                <span className={s.pickText} aria-hidden>
                  <span className={s.pickName}>{p.name}</span>
                  <span className={s.pickMeta}>
                    <span className={s.dot} data-presence={presence} />
                    <TileWord word={word} />
                  </span>
                </span>
              </button>
            )
          })}
        </div>
        <button
          type="button"
          className={s.pickAdd}
          aria-label="Pair another computer"
          title="Pair another computer"
          onClick={() => dispatch({ type: 'openPanel', panel: 'add' })}
        >
          <PlusIcon aria-hidden />
        </button>
      </div>
    </div>
  )
}
