import { useEffect, useState } from 'react'
import { FolderOpenIcon, GlobeSimpleIcon, PlusIcon } from '@phosphor-icons/react'
import { Choice } from '../../components/Choice/Choice'
import { Key } from '../../components/Key/Key'
import { Switch } from '../../components/Switch/Switch'
import { TextField } from '../../components/TextField/TextField'
import { usePortal } from '../../engine/context'
import { syncWord } from '../../engine/clipboard'
import type { ClipboardInfo, Incoming, Peer, UpdateInfo } from '../../engine/types'
import { names } from '../../engine/words'
import { acceleratorFrom, shortcutLabel } from '../../engine/shortcut'
import { restartLabel, updateLine } from '../../engine/updates'
import { APP_NAME } from '../../platform'
import { useSide } from '../WindowContext'
import s from './Stage.module.css'
import { Pane, Section } from './parts'
import { shortFolder } from './where'
import { PairingLocked } from './Connection'
import { FeedbackKeys } from './Feedback'
import { LINKS, websiteLink } from '../../links'

/** Settings (board 07): grouped rows with small labels; this computer, each
    paired device, received files, the clipboard shortcut, updates; Help ·
    About · Advanced at the foot. The title and Done sit above the card.
    Removed by the owner: the device picture and colour (pictures aren't
    shown; their data stays for Mission 07) and Appearance (light only;
    its stored value stays). Connect by IP, the connection check and this
    computer's addresses are in Advanced. */
export function SettingsView() {
  const { world, dispatch } = usePortal()
  const st = world.settings
  const paired = world.peers.filter((p) => p.paired)

  return (
    <Pane onClose={() => dispatch({ type: 'openPanel', panel: null })} closeKey={false}>
      <Section title="This computer">
        <NameRow key={st.deviceName} saved={st.deviceName} />
        <Switch checked={st.openAtLogin} onChange={(value) => dispatch({ type: 'setOpenAtLogin', value })}>
          Open at login
        </Switch>
        <Switch checked={st.skipJunk} onChange={(skipJunk) => dispatch({ type: 'saveSettings', patch: { skipJunk } })}>
          Skip system files like .DS_Store and Thumbs.db
        </Switch>
        {/* Appearance was here: hidden (light only), its stored value kept */}
      </Section>

      {paired.map((d) => (
        <DeviceGroup key={d.id} device={d} shelved={world.shelf.filter((i) => i.from === d.id).length} />
      ))}
      {paired.length === 0 ? (
        <Section title="Paired devices">
          <PairingLocked />
          <p className={s.aside}>None yet. Devices appear here once you pair them.</p>
          <div className={s.setRow}>
            <Key size="sm" icon={<PlusIcon />} onClick={() => dispatch({ type: 'openPanel', panel: 'add' })}>
              Pair another computer
            </Key>
          </div>
        </Section>
      ) : (
        <>
          <PairingLocked />
          <div className={s.setRow}>
            <Key size="sm" icon={<PlusIcon />} onClick={() => dispatch({ type: 'openPanel', panel: 'add' })}>
              Pair another computer
            </Key>
          </div>
        </>
      )}

      <ReceivedFiles />

      {world.clipboard && <ClipboardSection clip={world.clipboard} />}

      {world.update && (
        <Section title="Updates">
          <Switch checked={world.update.auto} onChange={(autoUpdate) => dispatch({ type: 'saveSettings', patch: { autoUpdate } })}>
            Install updates automatically
          </Switch>
          <Switch checked={world.update.testBuilds} onChange={(testBuilds) => dispatch({ type: 'saveSettings', patch: { testBuilds } })}>
            Get test builds
          </Switch>
        </Section>
      )}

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
    </Pane>
  )
}

/** Name ........ Office PC: edited in place */
function NameRow({ saved }: { saved: string }) {
  const { dispatch } = usePortal()
  const [name, setName] = useState(saved)
  const save = () => {
    const next = name.trim()
    if (!next) setName(saved)
    else if (next !== saved) dispatch({ type: 'saveSettings', patch: { deviceName: next } })
  }
  return (
    <div className={s.setRow}>
      <label className={s.setLabel} htmlFor="device-name">
        Name
      </label>
      <input
        id="device-name"
        className={s.inlineField}
        value={name}
        maxLength={63}
        spellCheck={false}
        autoComplete="off"
        title={`Every computer nearby running ${APP_NAME} sees it.`}
        onChange={(e) => setName(e.target.value)}
        onBlur={save}
        onKeyDown={(e) => {
          if (e.key === 'Enter') {
            e.preventDefault()
            save()
            e.currentTarget.blur()
          }
          if (e.key === 'Escape') {
            e.preventDefault()
            e.stopPropagation()
            setName(saved)
            e.currentTarget.blur()
          }
        }}
      />
    </div>
  )
}

/* Board 07 shows the shorter "Ask" */
const incomingOptions: { value: Incoming; label: string }[] = [
  { value: 'ask', label: 'Ask' },
  { value: 'always', label: 'Always accept' },
  { value: 'never', label: 'Never' },
]

const statusWords: Record<Peer['status'], string> = {
  connected: 'Connected',
  connecting: 'Connecting…',
  unreachable: 'Not reachable',
  disconnected: 'Disconnected',
  nearby: 'Not paired',
  incompatible: 'Runs another version',
  revoked: 'Removed this computer',
}

/** One paired device: incoming files, clipboard sync, Shelf sharing, then
    Rename · Disconnect · Remove */
function DeviceGroup({ device, shelved }: { device: Peer; shelved: number }) {
  const { world, dispatch } = usePortal()
  const [mode, setMode] = useState<'view' | 'rename' | 'remove'>('view')
  const [name, setName] = useState(device.name)
  const rename = () => {
    const next = name.trim()
    if (next && next !== device.name) dispatch({ type: 'renamePeer', id: device.id, name: next })
    setMode('view')
  }
  const disconnected = device.status === 'disconnected'
  const paused = world.clipboard?.paused !== undefined
  const clipWord = syncWord(device.clip, device.name, paused)

  return (
    <Section title={device.name} aside={`${device.os} · ${statusWords[device.status]}`}>
      <div className={s.setRow}>
        <span className={s.setLabel} id={`incoming-label-${device.id}`}>
          Incoming files
        </span>
        <Choice
          id={`incoming-${device.id}`}
          label={`Files from ${device.name}`}
          size="sm"
          value={device.incoming}
          options={incomingOptions}
          onChange={(value) => dispatch({ type: 'setPeerIncoming', id: device.id, value })}
        />
      </div>
      <Switch
        checked={!!device.clip?.mine}
        onChange={(on) => dispatch({ type: 'setClipSync', id: device.id, on })}
        sub={device.clip?.mine && clipWord !== 'On' ? clipWord : device.clip?.asks && !device.clip.mine ? clipWord : undefined}
      >
        Clipboard sync
      </Switch>
      <Switch
        checked={!!device.shelf?.mine}
        onChange={(on) => dispatch({ type: 'setShelfShare', id: device.id, on })}
        sub={device.shelf?.mine && !device.shelf.theirs ? `Waiting for ${device.name} to agree.` : undefined}
      >
        Shelf sharing
      </Switch>
      {mode === 'view' && (
        <div className={s.setRow} data-keys="">
          <Key size="sm" onClick={() => setMode('rename')}>
            Rename
          </Key>
          <Key size="sm" onClick={() => dispatch({ type: 'setConnected', id: device.id, value: disconnected })}>
            {disconnected ? 'Connect' : 'Disconnect'}
          </Key>
          <Key size="sm" onClick={() => setMode('remove')}>
            Remove
          </Key>
        </div>
      )}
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
          <Key size="sm" variant="ink" onClick={() => dispatch({ type: 'removePeer', id: device.id })}>
            Remove
          </Key>
          <Key size="sm" onClick={() => setMode('view')}>
            Keep
          </Key>
        </div>
      )}
    </Section>
  )
}

const receiveOptions: { value: 'loose' | 'app_folder' | 'numbered'; label: string }[] = [
  { value: 'loose', label: 'Straight in' },
  { value: 'app_folder', label: 'SeamDrop folder' },
  { value: 'numbered', label: 'New folder each time' },
]

/** Received files (Mission 05 §4): how they arrive, the folder with Change…,
    and the two switches */
function ReceivedFiles() {
  const side = useSide()
  const { world, dispatch } = usePortal()
  const st = world.settings
  const folder = shortFolder(st.receiveDir, side)
  const example =
    st.receiveMode === 'loose'
      ? `Files and folders go straight into ${folder}.`
      : st.receiveMode === 'numbered'
        ? `Each delivery gets its own folder in ${folder}, like “SeamDrop 012 – from Desk PC”.`
        : st.folderPerDevice
          ? `In ${folder}, one folder for each computer.`
          : `Everything goes into ${folder}.`
  return (
    <Section title="Received files">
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
        <Choice
          id="receive-mode"
          label="Received files"
          size="sm"
          value={st.receiveMode}
          options={receiveOptions}
          onChange={(receiveMode) => dispatch({ type: 'saveSettings', patch: { receiveMode } })}
        />
      </div>
      {st.receiveMode === 'app_folder' && (
        <Switch checked={st.folderPerDevice} onChange={(folderPerDevice) => dispatch({ type: 'saveSettings', patch: { folderPerDevice } })}>
          A folder for each computer
        </Switch>
      )}
      <Switch checked={st.keepDates} onChange={(keepDates) => dispatch({ type: 'saveSettings', patch: { keepDates } })}>
        Keep original dates
      </Switch>
    </Section>
  )
}

/** The Send clipboard shortcut, and where Send clipboard goes */
function ClipboardSection({ clip }: { clip: ClipboardInfo }) {
  const side = useSide()
  const { world, dispatch } = usePortal()
  const to = world.peers.filter((p) => p.paired && world.target.includes(p.id)).map((p) => p.name)
  const several = world.peers.filter((p) => p.paired).length > 1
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
    <Section title="Clipboard">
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
      {to.length > 0 && <p className={s.aside}>Sends to {several ? 'the ticked computers' : names(to)}.</p>}
      <div className={s.setRow}>
        <Key size="sm" onClick={() => dispatch({ type: 'openPanel', panel: 'clipboard' })}>
          Automatic sync…
        </Key>
      </div>
    </Section>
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

/* ---- About: the version, updates, the website, feedback ---------------- */

/** About (Settings' foot): version and updates (Mission 03 §6), the website, feedback */
export function AboutView() {
  const { world, dispatch } = usePortal()
  const u = world.update
  return (
    <Pane onClose={() => dispatch({ type: 'openPanel', panel: 'settings' })} closeKey={false}>
      {u && <Version update={u} />}
      <Section title="Website">
        <Website />
      </Section>
      <Section title="Feedback">
        <FeedbackKeys />
      </Section>
    </Pane>
  )
}

function Version({ update: u }: { update: UpdateInfo }) {
  const { dispatch } = usePortal()
  const busy = ['checking', 'downloading', 'installing'].includes(u.state)
  const offer = u.state === 'ready' || u.state === 'available'
  return (
    <Section title={APP_NAME}>
      <div className={s.setRow}>
        <div className={s.setText}>
          <p className={s.setLabel}>
            {APP_NAME} {u.current}
          </p>
          <p className={s.setSub} aria-live="polite">
            {updateLine(u)}
          </p>
        </div>
        {offer ? (
          <Key size="sm" variant="ink" onClick={() => dispatch({ type: 'restartToUpdate' })}>
            {restartLabel(u)}
          </Key>
        ) : (
          <Key size="sm" disabled={busy} onClick={() => dispatch({ type: 'checkUpdates' })}>
            Check for updates
          </Key>
        )}
      </div>
      {/* What the check does, in one line (beta.2: it's about trust) */}
      <p className={s.aside}>
        {`Checks for updates when ${APP_NAME} opens and every 4 hours, sending nothing about you; installs only updates signed by ${APP_NAME}.`}
        {!u.auto && ' With this off, it asks before downloading.'}
      </p>
    </Section>
  )
}

/** The website: a link once confirmed; until then the address as text,
    marked "not live yet" (we don't own it; Mission 04 §5) */
function Website() {
  const { dispatch } = usePortal()
  const url = websiteLink()
  const shown = LINKS.website.replace(/^https:\/\//, '')
  if (!url) {
    return <p className={s.aside}>Website: {shown} (not live yet)</p>
  }
  return (
    <div className={s.setRow}>
      <Key size="sm" icon={<GlobeSimpleIcon />} onClick={() => dispatch({ type: 'openUrl', url })}>
        {shown}
      </Key>
    </div>
  )
}

/* ---- Advanced: tucked away, not removed ---------------------------------- */

/** Advanced (Settings' foot): the connection check, Connect by IP, and this
    computer's addresses (for networks that hide devices from each other) */
export function AdvancedView() {
  const { world, dispatch } = usePortal()
  const st = world.settings
  return (
    <Pane onClose={() => dispatch({ type: 'openPanel', panel: 'settings' })} closeKey={false}>
      <Section title="Connection">
        <div className={s.setRow} data-keys="">
          <Key size="sm" onClick={() => dispatch({ type: 'openPanel', panel: 'doctor' })}>
            Connection check
          </Key>
          <Key size="sm" onClick={() => dispatch({ type: 'openPanel', panel: 'connect' })}>
            Connect by IP
          </Key>
        </div>
      </Section>
      {st.addresses.length > 0 && (
        <Section title="This computer’s addresses">
          <dl className={s.addresses}>
            {st.addresses.map((a) => (
              <div key={a.address} style={{ display: 'contents' }}>
                <dt>{a.label}</dt>
                <dd>{a.address}</dd>
              </div>
            ))}
          </dl>
        </Section>
      )}
    </Pane>
  )
}
