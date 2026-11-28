import { AnimatePresence, motion } from 'motion/react'
import {
  ArchiveIcon,
  ArrowRightIcon,
  ArrowsLeftRightIcon,
  ClipboardIcon,
  DesktopIcon,
  GearSixIcon,
  LaptopIcon,
  NetworkIcon,
  PlusIcon,
  WifiHighIcon,
} from '@phosphor-icons/react'
import type { ReactNode } from 'react'
import { EdgeGlow } from '../components/EdgeGlow/EdgeGlow'
import { Lockup } from '../components/Lockup/Lockup'
import { ModeSwitch } from '../components/ModeSwitch/ModeSwitch'
import { usePortal } from '../engine/context'
import { linkLabel } from '../engine/format'
import type { Device, Link, Peer, Side, World } from '../engine/types'
import { arrivalFor, glowFor, shownSessions, viewFor } from '../engine/views'
import { names } from '../engine/words'
import { APP_NAME } from '../platform'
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

/** The soft light behind a screen (Mission 06): Home, a transfer either
    way, and an offer have their own; everything else is plain cream */
export type Ground = 'plain' | 'home' | 'send' | 'land' | 'offer'

function groundFor(w: World): Ground {
  if (w.panel || w.pairing) return 'plain'
  const sessions = shownSessions(w)
  const view = viewFor(w)
  if (view === 'idle') return 'home'
  if (view !== 'session' || !sessions[0]) return 'plain'
  const x = sessions[0]
  if (x.phase === 'offer') return x.direction === 'in' ? 'offer' : 'send'
  if (x.phase === 'transfer' || x.phase === 'paused') return x.direction === 'in' ? 'land' : 'send'
  return 'plain'
}

/** Everything inside the app window. `side` is the OS it runs on (its chrome). */
export function PortalWindow({ side, native = false }: { side: Side; native?: boolean }) {
  const { world } = usePortal()
  const paired = world.peers.filter((p) => p.paired)
  const mini = useMini()
  const view = viewFor(world)
  // "Your devices": Home and its other states, and wherever today's strip
  // chose where things go (Clipboard with several). A transfer's own screen
  // says who it's with (Mission 06 board 02).
  const single = paired.length === 1
  const showDevices =
    paired.length > 0 &&
    !world.pairing &&
    (!world.panel || (world.panel === 'clipboard' && !single)) &&
    !(single && (view === 'session' || view === 'sessions'))

  return (
    <WindowContext value={side}>
      <AppWindow
        side={side}
        native={native}
        ground={mini ? 'plain' : groundFor(world)}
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
            <TopBar />
            {showDevices && <Devices peers={paired} />}
            {/* Anything that asks for a decision, between the top and the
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
            <Foot>
              <Nav />
            </Foot>
          </>
        )}
      </AppWindow>
    </WindowContext>
  )
}

/** The lockup, and Settings: round, top right (Mission 06 §3.1) */
function TopBar() {
  const { world, dispatch } = usePortal()
  const open = world.panel === 'settings'
  return (
    <div className={s.topBar}>
      <span className={s.lockup}>
        <Lockup />
      </span>
      <button
        type="button"
        className={s.round}
        aria-label="Settings"
        aria-pressed={open}
        title="Settings"
        onClick={() => dispatch({ type: 'openPanel', panel: open ? null : 'settings' })}
      >
        <GearSixIcon aria-hidden />
      </button>
    </div>
  )
}

/** The floating nav: Send · Clipboard · Shelf. The one you're on is black,
    named and glowing; the others are grey circles. The same three places
    as the title bar's keys before (Mission 06 §3.1). */
function Nav() {
  const { world, dispatch } = usePortal()
  const paired = world.peers.filter((p) => p.paired)
  const panel = world.panel
  // Send is Home: everything that isn't a panel
  const here = panel === 'clipboard' ? 'clipboard' : panel === 'shelf' ? 'shelf' : panel ? null : 'send'
  const go = (to: 'send' | 'clipboard' | 'shelf') =>
    dispatch({ type: 'openPanel', panel: to === 'send' ? null : here === to ? null : to })
  const items: { id: 'send' | 'clipboard' | 'shelf'; label: string; name: string; title: string; icon: ReactNode }[] = [
    { id: 'send', label: 'Send', name: 'Send files', title: 'Send files and folders', icon: <ArrowRightIcon weight="bold" /> },
    // Clipboard needs a paired computer, as before
    ...(paired.length > 0
      ? [{ id: 'clipboard' as const, label: 'Clipboard', name: 'Clipboard', title: 'Clipboard: send it, sync it, what arrived', icon: <ClipboardIcon /> }]
      : []),
    { id: 'shelf', label: 'Shelf', name: 'Shelf', title: 'Shelf: things you keep', icon: <ArchiveIcon /> },
  ]
  return (
    <nav className={s.nav} aria-label="Places">
      {items.map((it) => {
        const on = here === it.id
        return (
          <button
            key={it.id}
            type="button"
            className={s.navPill}
            data-on={on ? '' : undefined}
            aria-label={it.name}
            aria-pressed={on}
            title={it.title}
            onClick={() => go(it.id)}
          >
            {it.icon}
            {on && <span className={s.navLabel}>{it.label}</span>}
          </button>
        )
      })}
    </nav>
  )
}

const statusWords: Record<Peer['status'], string> = {
  connected: 'Connected',
  connecting: 'Connecting…',
  unreachable: 'Not reachable',
  disconnected: 'Disconnected',
  nearby: 'Not paired yet',
  incompatible: 'Older version',
  revoked: 'Removed this computer',
}

/** A device as it's shown everywhere: its system's icon. Pictures are
    stored but not shown in the calm look (Mission 06 §3.2; cut in 07). */
export function DeviceIcon({ device, ...rest }: { device?: Pick<Device, 'kind'> & Partial<Pick<Device, 'id' | 'picture'>>; weight?: 'light' | 'regular' }) {
  return device?.kind === 'mac' ? <LaptopIcon weight="light" {...rest} /> : <DesktopIcon weight="light" {...rest} />
}

/** A tile's second line while it's busy, always what that computer is
    doing (review 05): "Getting your files", "Sending you files", "Wants to
    send", "Asked to accept", "Paused" */
function activity(w: World, id: string): string | undefined {
  const x = w.sessions.find((s) => s.peer === id && (s.phase === 'transfer' || s.phase === 'paused' || s.phase === 'offer'))
  if (!x) return undefined
  if (x.phase === 'paused') return 'Paused'
  if (x.phase === 'offer') return x.direction === 'in' ? 'Wants to send' : 'Asked to accept'
  return x.direction === 'out' ? 'Getting your files' : 'Sending you files'
}

/** What a tile says under the name: honest, in grey unless it's simply
    "Connected" (the one green dot) */
function stateOf(w: World, p: Peer): { words: string; ok: boolean } {
  const busy = activity(w, p.id)
  if (busy) return { words: busy, ok: false }
  const stalled = p.status === 'connected' && w.sessions.some((x) => x.peer === p.id && x.phase === 'transfer' && x.linkNote === 'stalled')
  if (stalled) return { words: 'Reconnecting…', ok: false }
  if (p.status === 'incompatible' && p.outdated === 'self') return { words: 'Newer version', ok: false }
  return { words: statusWords[p.status], ok: p.status === 'connected' }
}

/** "Your devices": a tile each, the ones files and the clipboard go to
    outlined (remembered; the shortcut and the menu bar use it too), and a
    dashed Add that opens pairing (Mission 06 §3.2) */
function Devices({ peers }: { peers: Peer[] }) {
  const { world, dispatch } = usePortal()
  const syncing = peers.filter((p) => p.clip?.mine)
  const away = peers.filter((p) => p.status === 'unreachable')
  const several = peers.length > 1
  // Three or more: compact tiles, and Add beside the title
  const many = peers.length > 2
  const toggle = (id: string) => {
    const on = world.target.includes(id)
    const next = on ? world.target.filter((t) => t !== id) : [...world.target, id]
    if (next.length) dispatch({ type: 'setTarget', ids: next })
  }
  return (
    <section className={s.devices} aria-labelledby="your-devices">
      <div className={s.devicesHead}>
        <h2 id="your-devices" className={s.devicesTitle}>
          Your devices
        </h2>
        {world.dev.projectTab && (
          <ModeSwitch
            id="mode"
            value={world.mode}
            onChange={(mode) => dispatch({ type: 'setMode', mode })}
            locked={world.sessions.some((x) => x.phase === 'transfer' || x.phase === 'offer')}
          />
        )}
        <span className={s.devicesKeys}>
          {syncing.length > 0 && <SyncPill peers={peers} syncing={syncing} />}
          {many && (
            <button type="button" className={s.addPill} aria-label="Pair another computer" title="Pair another computer" onClick={() => dispatch({ type: 'openPanel', panel: 'add' })}>
              <PlusIcon weight="bold" aria-hidden />
              Add
            </button>
          )}
        </span>
      </div>
      <div className={s.tiles} data-many={many ? '' : undefined} role={several ? 'group' : undefined} aria-label={several ? 'Where files and the clipboard go' : undefined}>
        {peers.map((p) => {
          const on = world.target.includes(p.id) || !several
          const { words, ok } = stateOf(world, p)
          const how = p.status === 'connected' && p.link ? ` over ${linkLabel[p.link]}` : ''
          const inner = (
            <>
              <span className={s.tileIcon} aria-hidden>
                <DeviceIcon device={p} />
              </span>
              <span className={s.tileText}>
                <span className={s.tileName}>{p.name}</span>
                <span className={s.tileState} data-ok={ok ? '' : undefined} data-status={p.status}>
                  <span className={s.dot} aria-hidden />
                  <span className={s.tileWords}>{words}</span>
                </span>
              </span>
            </>
          )
          // One computer: nothing to choose, so not a control
          return several ? (
            <button
              key={p.id}
              type="button"
              role="checkbox"
              aria-checked={on}
              className={s.tile}
              data-on={on ? '' : undefined}
              title={`${p.name}: ${words}${how}. ${on ? 'Files and the clipboard go there. Click to leave it out.' : 'Click to send there too.'}`}
              onClick={() => toggle(p.id)}
            >
              {inner}
            </button>
          ) : (
            <div key={p.id} className={s.tile} data-on="" title={`${p.name}: ${words}${how}`}>
              {inner}
            </div>
          )
        })}
        {!many && (
          <button type="button" className={s.addTile} aria-label="Pair another computer" title="Pair another computer" onClick={() => dispatch({ type: 'openPanel', panel: 'add' })}>
            <PlusIcon weight="bold" aria-hidden />
            <span>Add</span>
          </button>
        )}
      </div>
      {away.length > 0 && (
        <p className={s.devicesNote}>
          {names(away.map((p) => p.name))} {away.length > 1 ? 'aren’t' : 'isn’t'} reachable. Is it on and awake, with {APP_NAME} open? It connects by itself.
        </p>
      )}
    </section>
  )
}

/** The clipboard sync indicator: a quiet pill that opens Clipboard (never silent) */
function SyncPill({ peers, syncing }: { peers: Peer[]; syncing: Peer[] }) {
  const { world, dispatch } = usePortal()
  const active = syncing.filter((p) => p.clip?.theirs).map((p) => p.name)
  // Agreed, but none of them is here: copies made now aren't sent
  const allAway = active.length > 0 && syncing.filter((p) => p.clip?.theirs).every((p) => p.status !== 'connected')
  return (
    <button
      type="button"
      className={s.pill}
      title={
        active.length
          ? `Copies sync with ${names(active)}. Open the clipboard to pause or turn it off.`
          : 'Turned on here. Nothing syncs until the other side turns it on too.'
      }
      onClick={() => dispatch({ type: 'openPanel', panel: 'clipboard' })}
    >
      <ArrowsLeftRightIcon weight="bold" aria-hidden />
      {world.clipboard?.paused !== undefined
        ? 'Clipboard sync paused'
        : allAway
          ? 'Clipboard sync waits'
          : active.length
            ? peers.length > 1
              ? `Clipboard sync: ${active.length === 1 ? active[0] : `${active.length} devices`}`
              : 'Clipboard sync on'
            : `Sync: waiting for ${names(syncing.map((p) => p.name))}`}
    </button>
  )
}

/** One device on a line (the design lab's header): its icon, name and
    state, as a Home tile says them */
export function PeerHeader({ peer }: { peer?: Peer }) {
  const { world } = usePortal()
  const state = peer ? stateOf(world, peer) : { words: 'Searching this network', ok: false }
  return (
    <div className={s.peer}>
      <span className={s.tileIcon} aria-hidden>
        <DeviceIcon device={peer} />
      </span>
      <span className={s.tileText} data-start="">
        <span className={s.peerName}>{peer?.name ?? 'No computer yet'}</span>
        <span className={s.tileState} data-ok={state.ok ? '' : undefined} data-status={peer?.status}>
          <span className={s.dot} aria-hidden />
          {state.words}
        </span>
      </span>
    </div>
  )
}

/** "Wi-Fi", "Ethernet": how a transfer's two ends are connected */
export function LinkPill({ link }: { link: Link }) {
  return (
    <motion.span layout transition={spring.ui} className={s.linkChip} data-link={link}>
      <AnimatePresence mode="popLayout" initial={false}>
        <motion.span
          key={link}
          className={s.linkInner}
          initial={{ opacity: 0, y: 6 }}
          animate={{ opacity: 1, y: 0 }}
          exit={{ opacity: 0, y: -6 }}
          transition={spring.ui}
        >
          {link === 'cable' || link === 'ethernet' ? <NetworkIcon aria-hidden /> : <WifiHighIcon aria-hidden />}
          {linkLabel[link]}
        </motion.span>
      </AnimatePresence>
    </motion.span>
  )
}
