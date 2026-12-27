import { useContext, useEffect, useId, useRef, useState } from 'react'
import type { KeyboardEvent as ReactKeyboardEvent, ReactNode } from 'react'
import { DotsThreeIcon, DownloadSimpleIcon, FolderOpenIcon, PlusIcon } from '@phosphor-icons/react'
import { Choice } from '../../components/Choice/Choice'
import { Key } from '../../components/Key/Key'
import { Places } from '../../components/Places/Places'
import { opensSheet } from '../../components/Sheet/opensSheet'
import { Switch } from '../../components/Switch/Switch'
import { TextField } from '../../components/TextField/TextField'
import { composing } from '../../engine/composing'
import { usePortal } from '../../engine/context'
import type { Appearance, ClipboardInfo, Incoming, Peer, SettingsState, SettingsTab, UpdateInfo } from '../../engine/types'
import { acceleratorFrom, shortcutLabel } from '../../engine/shortcut'
import { restartLabel, updateLine } from '../../engine/updates'
import { APP_NAME } from '../../platform'
import { useSide } from '../WindowContext'
import { KindSheet } from '../KindSheet'
import { RestartAnswers, notKept } from '../RestartAsk'
import { useRestart } from '../useRestart'
import { DeviceIcon } from '../PortalWindow'
import { presenceOf, statusWord } from '../deviceWords'
import { KeptContext } from './KeptContext'
import s from './Stage.module.css'
import { receiveWays, shortFolder } from './where'
import { PairingLocked } from './Connection'
import { LOG_HOLDS } from './Feedback'
import { ClearShelf } from './Shelf'
import { OpenAtLoginRow } from './OpenAtLoginRow'
import { useAsk } from './useAsk'

/* Settings (board 11, Mission 07 §3.2): "Settings" and Done above a tab
   switch, General · Devices · Received files · Clipboard, in the main
   switch's raised-tray style; under it, white cards straight on the window
   (no stage card). About and Advanced (from General's foot) use the same
   cards, with Back. */

// The owner's rule (Mission 08): the Clipboard tab held one row, the
// shortcut; it's in General now
const TABS: { id: SettingsTab; label: string }[] = [
  { id: 'general', label: 'General' },
  { id: 'devices', label: 'Devices' },
  { id: 'received', label: 'Received files' },
]

/** The tab last shown, while the app runs: About, Advanced or Pair another
    computer and back land where you were */
const remembered: { tab: SettingsTab } = { tab: 'general' }

/** A Settings page: Esc closes it (like Done or Back) */
function SetPage({ onClose, children }: { onClose: () => void; children: ReactNode }) {
  const kept = useContext(KeptContext)
  useEffect(() => {
    if (kept) return
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape' && !e.defaultPrevented && !composing(e)) onClose()
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [onClose, kept])
  return <div className={s.setPage}>{children}</div>
}

/** A white card of rows, a hairline between them; an optional small title */
function SetCard({ title, children, label }: { title?: string; children: ReactNode; label?: string }) {
  return (
    <section className={s.setCard} aria-label={title ? undefined : label}>
      {title && <h3 className={s.setCardTitle}>{title}</h3>}
      {children}
    </section>
  )
}

export function SettingsView() {
  const { world, dispatch } = usePortal()
  // (a key that sends somebody here can say which tab it means: `topic`)
  const meant = TABS.find((t) => t.id === world.helpTopic)?.id
  const [tab, setTab] = useState<SettingsTab>(meant ?? remembered.tab)
  // …also while Settings is open already
  const [asked, setAsked] = useState(world.topicAt)
  if (world.topicAt !== asked) {
    setAsked(world.topicAt)
    if (meant) setTab(meant)
  }
  const id = useId()
  useEffect(() => {
    remembered.tab = tab
  }, [tab])
  const shown = TABS
  const current = shown.some((t) => t.id === tab) ? tab : 'general'
  // Left and right arrows move between the tabs (and select them)
  const onTabKey = (e: ReactKeyboardEvent<HTMLDivElement>) => {
    if (e.key !== 'ArrowRight' && e.key !== 'ArrowLeft') return
    e.preventDefault()
    const at = shown.findIndex((t) => t.id === current)
    const next = shown[(at + (e.key === 'ArrowRight' ? 1 : -1) + shown.length) % shown.length]
    setTab(next.id)
    document.getElementById(`${id}-${next.id}`)?.focus()
  }

  return (
    <SetPage onClose={() => dispatch({ type: 'openPanel', panel: null })}>
      <div className={s.setTabs}>
        <div className={s.tabTray} role="tablist" aria-label="Settings" onKeyDown={onTabKey}>
          {shown.map((t) => (
            <button
              key={t.id}
              id={`${id}-${t.id}`}
              type="button"
              role="tab"
              className={s.tab}
              aria-selected={current === t.id}
              aria-controls={`${id}-panel`}
              tabIndex={current === t.id ? 0 : -1}
              onClick={() => setTab(t.id)}
            >
              {t.label}
            </button>
          ))}
        </div>
      </div>
      <div className={s.setScroll} data-note-room="" id={`${id}-panel`} role="tabpanel" aria-labelledby={`${id}-${current}`}>
        {current === 'general' && <General />}
        {current === 'devices' && <Devices />}
        {current === 'received' && <ReceivedFiles />}
      </div>
    </SetPage>
  )
}

/* ---- General ------------------------------------------------------------- */

/** Updates and the version first, then this computer (name, appearance, Open at
    login …); Help · About · Advanced */
function General() {
  const { world, dispatch } = usePortal()
  const st = world.settings
  return (
    <>
      {/* Mission 10 §8: Check for updates at the top, where the owner looks first (he couldn't
          find it on the PC in beta.2) */}
      {world.update && <Version update={world.update} />}
      <SetCard label="This computer">
        <ShowsAsRow />
        {/* Mission 09 §8.1: System follows the computer, default System */}
        <div className={s.setRow}>
          <span className={s.setLabel}>Appearance</span>
          <Choice
            id="appearance"
            label="Appearance"
            size="sm"
            value={world.appearance}
            options={appearanceOptions}
            onChange={(value) => dispatch({ type: 'setAppearance', value })}
          />
        </div>
        <OpenAtLoginRow on={st.openAtLogin} available={st.openAtLoginAvailable} onChange={(value) => dispatch({ type: 'setOpenAtLogin', value })} />
        <Switch checked={st.bringForward} onChange={(bringForward) => dispatch({ type: 'saveSettings', patch: { bringForward } })}>
          Bring {APP_NAME} forward when something arrives
        </Switch>
        {/* Ithmo's own pop-up, and the one for a private copy (Mission 11 §7.1). Off, only somebody who wants to
            send or to pair still shows there */}
        <Switch
          checked={st.showPopups}
          onChange={(showPopups) => dispatch({ type: 'saveSettings', patch: { showPopups } })}
          sub={`Small messages at the bottom of the screen while ${APP_NAME}’s window isn’t in front`}
        >
          Show pop-ups
        </Switch>
        <Switch checked={st.sayNotShared} onChange={(sayNotShared) => dispatch({ type: 'saveSettings', patch: { sayNotShared } })}>
          Say when a copy isn’t shared
        </Switch>
        {world.clipboard && <ShortcutRow clip={world.clipboard} />}
      </SetCard>
      <div className={s.setFoot}>
        <Key size="sm" onClick={() => dispatch({ type: 'openPanel', panel: 'help' })}>
          Help
        </Key>
        <Key size="sm" onClick={() => dispatch({ type: 'openPanel', panel: 'about' })}>
          About
        </Key>
        <Key size="sm" onClick={() => dispatch({ type: 'openPanel', panel: 'advanced' })}>
          Advanced
        </Key>
      </div>
    </>
  )
}

/** Clear history: red, asks first (Mission 07 §4.4.2) */
function ClearHistory({ count }: { count: number }) {
  const { dispatch } = usePortal()
  const { asking, ask, keep, sure, askKey, keepKey } = useAsk()
  // Mission 08 §6.4: what it clears, and how many
  if (!asking)
    return (
      <Key ref={askKey} size="sm" variant="danger" onClick={ask}>
        Clear transfer history ({count})…
      </Key>
    )
  return (
    <div className={s.rowKeys}>
      <Key ref={keepKey} size="sm" onClick={keep}>
        Keep
      </Key>
      <Key
        size="sm"
        variant="danger"
        onClick={sure(() => {
          keep()
          dispatch({ type: 'clearHistory' })
        })}
      >
        Clear history
      </Key>
    </div>
  )
}

/** Name ........ Office PC: edited in place */
/** "Shows as <name> · Laptop" with Change (Mission 09 §2.4): the name and the
    kind, in the same sheet as the welcome's */
function ShowsAsRow() {
  const { world } = usePortal()
  const side = useSide()
  const [open, setOpen] = useState(false)
  const form = world.settings.shownAs.form ?? (side === 'mac' ? 'laptop' : 'desktop')
  return (
    <div className={s.setRow}>
      <span className={s.setText}>
        <span className={s.setLabel}>Shows as</span>
        <span className={s.setSub}>
          {world.settings.deviceName} · {form === 'laptop' ? 'Laptop' : 'Desktop'}
        </span>
      </span>
      <Key size="sm" onClick={opensSheet(() => setOpen(true))}>
        Change
      </Key>
      {open && <KindSheet onClose={() => setOpen(false)} />}
    </div>
  )
}

/* ---- Devices --------------------------------------------------------------- */

/** One card per paired computer, then Pair another computer */
function Devices() {
  const { world, dispatch } = usePortal()
  const paired = world.peers.filter((p) => p.paired)
  return (
    <>
      <PairingLocked />
      {paired.length === 0 && (
        <SetCard label="Paired computers">
          <p className={s.setEmpty}>None yet. Computers appear here once you pair them.</p>
        </SetCard>
      )}
      {paired.map((d) => (
        <DeviceCard key={d.id} device={d} shelved={world.shelf.filter((i) => i.from === d.id).length} />
      ))}
      <div className={s.setFoot}>
        <Key size="sm" icon={<PlusIcon weight="bold" />} onClick={() => dispatch({ type: 'openPanel', panel: 'add' })}>
          Pair another computer
        </Key>
      </div>
    </>
  )
}

const whoseOptions: { value: 'yours' | 'theirs'; label: string }[] = [
  { value: 'yours', label: 'Your computer' },
  { value: 'theirs', label: 'Someone else’s' },
]

/* Board 07 shows the shorter "Ask" */
const appearanceOptions: { value: Appearance; label: string }[] = [
  { value: 'system', label: 'System' },
  { value: 'light', label: 'Light' },
  { value: 'dark', label: 'Dark' },
]

const incomingOptions: { value: Incoming; label: string }[] = [
  { value: 'ask', label: 'Ask' },
  { value: 'always', label: 'Always accept' },
  { value: 'never', label: 'Never' },
]

/** One paired computer (board 11): its tile, name and state with a ⋯ key
    (Rename, Disconnect, Remove), then its own rows: incoming files and
    Shelf sharing (its clipboard switch is on the Clipboard place only) */
function DeviceCard({ device, shelved }: { device: Peer; shelved: number }) {
  const { dispatch } = usePortal()
  const [mode, setMode] = useState<'view' | 'rename' | 'remove'>('view')
  const [name, setName] = useState(device.name)
  const rename = () => {
    const next = name.trim()
    if (next && next !== device.name) dispatch({ type: 'renamePeer', id: device.id, name: next })
    setMode('view')
  }
  const disconnected = device.status === 'disconnected'

  return (
    <section className={s.setCard} aria-label={device.name}>
      <div className={s.devHead}>
        <span className={s.devTile} aria-hidden>
          <DeviceIcon device={device} />
        </span>
        <div className={s.devText}>
          <h3 className={s.devName}>{device.name}</h3>
          <p className={s.devMeta}>
            <span className={s.devDot} data-presence={presenceOf(device.status)} aria-hidden />
            {device.os} · {statusWord(device)}
          </p>
        </div>
        <MoreMenu
          label={`More for ${device.name}`}
          items={[
            { label: 'Rename…', onSelect: () => setMode('rename') },
            {
              label: disconnected ? 'Connect' : 'Disconnect',
              note: disconnected ? undefined : 'Stays paired; Connect brings it back',
              onSelect: () => dispatch({ type: 'setConnected', id: device.id, value: disconnected }),
            },
            { label: 'Remove…', note: 'Unpair; you’d pair again with a code', onSelect: () => setMode('remove') },
          ]}
        />
      </div>
      {mode === 'rename' && (
        <div className={s.fieldRow}>
          <TextField label="New name" value={name} onChange={setName} onSubmit={rename} maxLength={63} autoFocus />
          <Key size="sm" variant="ink" onClick={rename}>
            Save
          </Key>
          <Key size="sm" onClick={() => setMode('view')}>
            Cancel
          </Key>
        </div>
      )}
      {mode === 'remove' && (
        <div className={s.fieldRow}>
          <p className={s.deviceMeta}>
            {`Remove ${device.name}? Nothing more goes either way${shelved ? `, and its Shelf items leave` : ''}. Received files stay.`}
          </p>
          <Key size="sm" variant="danger" onClick={() => dispatch({ type: 'removePeer', id: device.id })}>
            Remove
          </Key>
          <Key size="sm" onClick={() => setMode('view')}>
            Keep
          </Key>
        </div>
      )}
      <div className={s.setRow}>
        <span className={s.setLabel}>Incoming files</span>
        <Choice
          id={`incoming-${device.id}`}
          label={`Files from ${device.name}`}
          size="sm"
          value={device.incoming}
          options={incomingOptions}
          onChange={(value) => dispatch({ type: 'setPeerIncoming', id: device.id, value })}
        />
      </div>
      {/* The owner's round: yours gets the clipboard and the Shelf; someone
          else's files only (and is asked to let go of this one's Shelf) */}
      <div className={s.setRow}>
        <Choice
          id={`yours-${device.id}`}
          label={`Is ${device.name} your computer?`}
          size="sm"
          value={device.yours === true ? 'yours' : 'theirs'}
          options={whoseOptions}
          onChange={(v) => dispatch({ type: 'setYours', id: device.id, yours: v === 'yours' })}
        />
      </div>
    </section>
  )
}

/** ⋯: a small keycap that opens a short menu under it. Esc or a click
    outside closes it; arrow keys move between its items. */
function MoreMenu({ label, items }: { label: string; items: { label: string; note?: string; onSelect: () => void }[] }) {
  const [open, setOpen] = useState(false)
  const key = useRef<HTMLButtonElement>(null)
  const menu = useRef<HTMLDivElement>(null)
  useEffect(() => {
    if (!open) return
    menu.current?.querySelector<HTMLElement>('[role="menuitem"]')?.focus()
    const onDown = (e: PointerEvent) => {
      const t = e.target as Node
      if (!menu.current?.contains(t) && !key.current?.contains(t)) setOpen(false)
    }
    window.addEventListener('pointerdown', onDown)
    return () => window.removeEventListener('pointerdown', onDown)
  }, [open])
  const close = () => {
    setOpen(false)
    key.current?.focus()
  }
  const onKey = (e: ReactKeyboardEvent) => {
    const all = [...(menu.current?.querySelectorAll<HTMLElement>('[role="menuitem"]') ?? [])]
    const at = all.indexOf(document.activeElement as HTMLElement)
    if (e.key === 'Escape') {
      e.preventDefault()
      e.stopPropagation()
      close()
    } else if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault()
      all[(at + (e.key === 'ArrowDown' ? 1 : -1) + all.length) % all.length]?.focus()
    } else if (e.key === 'Tab') {
      setOpen(false)
    }
  }
  return (
    <span className={s.more}>
      <Key
        ref={key}
        size="sm"
        icon={<DotsThreeIcon weight="bold" />}
        aria-label={label}
        title={label}
        aria-haspopup="menu"
        aria-expanded={open}
        onClick={() => setOpen((o) => !o)}
      />
      {open && (
        <div ref={menu} className={s.moreMenu} role="menu" aria-label={label} data-menu={label} onKeyDown={onKey}>
          {items.map((i) => (
            <button
              key={i.label}
              type="button"
              role="menuitem"
              className={s.moreItem}
              onClick={() => {
                setOpen(false)
                i.onSelect()
              }}
            >
              {i.label}
              {i.note && <span className={s.moreNote}>{i.note}</span>}
            </button>
          ))}
        </div>
      )}
    </span>
  )
}

/* ---- Received files ---------------------------------------------------------- */

const manyOptions: { value: SettingsState['many']; label: string }[] = [
  { value: 'ask', label: 'Ask me' },
  { value: 'folder', label: 'One folder' },
  { value: 'loose', label: 'Loose' },
]

/** The folder with Change…, and the three ways to receive (Mission 05 §4), as
    the pictures the first delivery asks with (Mission 11 §8.2) */
function ReceivedFiles() {
  const side = useSide()
  const { world, dispatch } = usePortal()
  const st = world.settings
  const folder = shortFolder(st.receiveDir, side)
  const into = shortFolder(st.receiveDir, side, 1)
  // Mission 08 §4.10: each option with an example of where a file lands
  const other = world.peers.find((p) => p.paired)?.name ?? 'MacBook Air'
  const sep = side === 'win' ? '\\' : '/'
  const example =
    st.receiveMode === 'loose'
      ? `Straight into the folder: ${folder}${sep}photo.jpg`
      : st.receiveMode === 'numbered'
        ? `A new folder for each delivery: ${folder}${sep}${APP_NAME} 002 – from ${other}`
        : st.folderPerDevice
          ? `A folder for each computer: ${folder}${sep}From ${other}${sep}photo.jpg`
          : `All in one folder: ${folder}${sep}photo.jpg`
  return (
    <SetCard label="Received files">
      <div className={s.setRow}>
        <div className={s.setText}>
          <p className={s.setLabel}>{folder}</p>
          <p className={s.setSub}>{example}</p>
        </div>
        <Key size="sm" icon={<FolderOpenIcon />} aria-label="Open" title="Open the folder" onClick={() => dispatch({ type: 'openReceived' })} />
        <Key size="sm" onClick={() => dispatch({ type: 'chooseReceiveDir' })}>
          Change…
        </Key>
      </div>
      <div className={s.setRow}>
        <Places label="Received files" value={st.receiveMode} options={receiveWays(into)} onChange={(receiveMode) => dispatch({ type: 'saveSettings', patch: { receiveMode } })} />
      </div>
      {st.receiveMode === 'loose' && (
        <div className={s.setRow}>
          <div className={s.setText}>
            <p className={s.setLabel}>More than 50 at once</p>
            <p className={s.setSub}>So a big delivery doesn’t fill {into === 'Downloads' ? 'your Downloads' : into}</p>
          </div>
          <Choice id="many" label="More than 50 at once" size="sm" value={st.many} options={manyOptions} onChange={(many) => dispatch({ type: 'saveSettings', patch: { many } })} />
        </div>
      )}
      {st.receiveMode === 'app_folder' && (
        <Switch
          checked={st.folderPerDevice}
          onChange={(folderPerDevice) => dispatch({ type: 'saveSettings', patch: { folderPerDevice } })}
          sub={`Like ${folder}${sep}From ${other}${sep}…`}
        >
          A folder for each computer
        </Switch>
      )}
    </SetCard>
  )
}

/* ---- Clipboard -------------------------------------------------------------- */

/** The Send clipboard shortcut and its Change… */
function ShortcutRow({ clip }: { clip: ClipboardInfo }) {
  const side = useSide()
  const { dispatch } = usePortal()
  const [recording, setRecording] = useState(false)
  useEffect(() => {
    if (!recording) return
    const onKey = (e: KeyboardEvent) => {
      e.preventDefault()
      e.stopPropagation()
      if (e.key === 'Escape') return setRecording(false)
      const shortcut = acceleratorFrom(e, side)
      if (shortcut) {
        setRecording(false)
        dispatch({ type: 'setShortcut', shortcut })
      }
    }
    window.addEventListener('keydown', onKey, true)
    return () => window.removeEventListener('keydown', onKey, true)
  }, [recording, side, dispatch])
  return (
    <>
      <div className={s.setRow}>
        <div className={s.setText}>
          <p className={s.setLabel}>Send clipboard shortcut</p>
          <p className={s.setSub} aria-live="polite">
            {recording ? 'Press the new shortcut (Esc keeps this one)…' : shortcutLabel(clip.shortcut, side)}
            {!recording && side === 'mac' && ` · ${spelledOut(clip.shortcut)}`}
          </p>
        </div>
        <Key size="sm" onClick={() => setRecording((r) => !r)}>
          {recording ? 'Cancel' : 'Change…'}
        </Key>
        {!recording && clip.defaultShortcut && clip.shortcut !== clip.defaultShortcut && (
          <Key size="sm" onClick={() => dispatch({ type: 'setShortcut', shortcut: '' })}>
            Use {shortcutLabel(clip.defaultShortcut, side)}
          </Key>
        )}
      </div>
      {clip.shortcutError && (
        <p className={s.clipResult} data-tone="warn" role="status">
          {clip.shortcutError}
        </p>
      )}
    </>
  )
}

/** "Control + Option + Command + C": for anyone who doesn't read ⌃⌥⌘ */
function spelledOut(accelerator: string): string {
  const names: Record<string, string> = { Control: 'Control', Alt: 'Option', Shift: 'Shift', Super: 'Command' }
  return accelerator
    .split('+')
    .map((p) => names[p] ?? p.replace(/^(Key|Digit)/, ''))
    .join(' + ')
}

/* ---- About: what this is, and what to do when it doesn't work ------------------ */

export function AboutView() {
  const { world, dispatch } = usePortal()
  const { appVersion, osVersion } = world.settings
  return (
    <SetPage onClose={() => dispatch({ type: 'openPanel', panel: 'settings' })}>
      <div className={s.setScroll} data-page="" data-note-room="">
        {/* (updates are in General: the owner's round) */}
        <SetCard label={`About ${APP_NAME}`}>
          <div className={s.setRow}>
            <div className={s.setText}>
              <p className={s.setLabel}>
                {APP_NAME} {appVersion}
              </p>
              <p className={s.setSub}>{osVersion}</p>
            </div>
            <Key size="sm" onClick={opensSheet(() => dispatch({ type: 'openReport' }))}>
              Report a problem
            </Key>
          </div>
        </SetCard>
      </div>
    </SetPage>
  )
}

function Version({ update: u }: { update: UpdateInfo }) {
  const { dispatch } = usePortal()
  const { asks, restart, answered } = useRestart()
  const busy = ['checking', 'downloading', 'installing'].includes(u.state)
  const offer = u.state === 'ready' || u.state === 'available'
  return (
    <SetCard title="Updates">
      <div className={s.setRow}>
        <div className={s.setText}>
          <p className={s.setLabel}>
            {APP_NAME} {u.current}
          </p>
          {/* (not each percent of a download) */}
          <p className={s.setSub} aria-live={u.state === 'downloading' ? 'off' : 'polite'}>
            {updateLine(u)}
          </p>
        </div>
        {offer && asks ? (
          <div className={s.shelfAsk}>
            <p role="alert">{notKept()}</p>
            <div className={s.rowKeys}>
              <RestartAnswers onAnswered={answered} />
            </div>
          </div>
        ) : offer ? (
          <Key size="sm" variant="ink" onClick={restart}>
            {restartLabel(u)}
          </Key>
        ) : (
          <Key size="sm" disabled={busy} onClick={() => dispatch({ type: 'checkUpdates' })}>
            Check for updates
          </Key>
        )}
      </div>
      {/* Mission 10 §8: no "Get test builds" switch while every release is a beta (the core
          checks the beta feed in a beta build); docs/RELEASING.md says what happens at the
          first stable release. */}
    </SetCard>
  )
}

/* ---- Advanced: tucked away, not removed ---------------------------------- */

/** The connection check, Type its address, this computer's addresses (for
    networks that hide devices from each other), the technical log */
export function AdvancedView() {
  const { world, dispatch } = usePortal()
  const st = world.settings
  return (
    <SetPage onClose={() => dispatch({ type: 'openPanel', panel: 'settings' })}>
      <div className={s.setScroll} data-page="" data-note-room="">
        <SetCard title="Connection">
          <div className={s.setRow} data-keys="">
            <Key size="sm" onClick={() => dispatch({ type: 'openPanel', panel: 'doctor' })}>
              Connection check
            </Key>
            <Key size="sm" onClick={() => dispatch({ type: 'openPanel', panel: 'connect' })}>
              Type its address
            </Key>
          </div>
        </SetCard>
        {/* Mission 10 §2 (our addition): the way back to the welcome for a fresh first run
            (the owner's test rounds, support). It clears the tips too and starts from a clean window. */}
        <SetCard title="First run">
          <div className={s.setRow} data-keys="">
            <Key size="sm" onClick={() => dispatch({ type: 'showWelcomeAgain' })}>
              Show the welcome again
            </Key>
          </div>
        </SetCard>
        {st.addresses.length > 0 && (
          <SetCard title="This computer’s addresses">
            <dl className={s.addresses}>
              {st.addresses.map((a) => (
                <div key={a.address} style={{ display: 'contents' }}>
                  <dt>{a.label}</dt>
                  <dd>{a.address}</dd>
                </div>
              ))}
            </dl>
          </SetCard>
        )}
        {/* Rarely changed, and easy to flip by accident on a main tab (the owner's round) */}
        <SetCard title="Files">
          <Switch
            checked={st.skipJunk}
            onChange={(skipJunk) => dispatch({ type: 'saveSettings', patch: { skipJunk } })}
            sub="Like .DS_Store and Thumbs.db, which Macs and PCs make for themselves."
          >
            Leave out hidden system files
          </Switch>
          <Switch
            checked={st.keepDates}
            onChange={(keepDates) => dispatch({ type: 'saveSettings', patch: { keepDates } })}
            sub="When each file was made and last changed, not the day it arrived."
          >
            Keep each file’s original dates
          </Switch>
        </SetCard>
        {world.update && (
          <SetCard title="Updates">
            <Switch
              checked={world.update.auto}
              onChange={(autoUpdate) => dispatch({ type: 'saveSettings', patch: { autoUpdate } })}
              sub={`Checks when ${APP_NAME} opens and every 4 hours; installs only updates signed by ${APP_NAME}.`}
            >
              Install updates automatically
            </Switch>
          </SetCard>
        )}
        <SetCard title="Window">
          <Switch checked={st.edgeLight} onChange={(edgeLight) => dispatch({ type: 'saveSettings', patch: { edgeLight } })}>
            Light around the window while files move
          </Switch>
        </SetCard>
        {(world.shelf.length > 0 || world.historyCount > 0) && (
          <SetCard title="Clear">
            {world.historyCount > 0 && (
              <div className={s.setRow}>
                <span className={s.setLabel}>Transfer history</span>
                <ClearHistory count={world.historyCount} />
              </div>
            )}
            {world.shelf.length > 0 && (
              <div className={s.setRow}>
                <span className={s.setLabel}>Shelf</span>
                <ClearShelf shared={world.peers.filter((p) => p.paired && p.shelf?.mine && p.shelf.theirs)} />
              </div>
            )}
          </SetCard>
        )}
        <SetCard title="Technical log">
          <div className={s.setRow} data-keys="">
            <Key size="sm" icon={<DownloadSimpleIcon />} onClick={() => dispatch({ type: 'saveTechnicalLog' })}>
              Save technical log
            </Key>
          </div>
          <p className={s.aside}>{LOG_HOLDS} It’s saved in Downloads.</p>
        </SetCard>
      </div>
    </SetPage>
  )
}

