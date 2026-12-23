import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import type { ReactNode } from 'react'
import { animate, motionValue, MotionConfig } from 'motion/react'
import { listen } from '@tauri-apps/api/event'
import { getCurrentWebview } from '@tauri-apps/api/webview'
import { open } from '@tauri-apps/plugin-dialog'
import { openUrl, revealItemInDir } from '@tauri-apps/plugin-opener'
import { disable, enable, isEnabled } from '@tauri-apps/plugin-autostart'
import { PortalContext } from '../engine/context'
import type { Live } from '../engine/context'
import { loadDev, saveDev } from '../engine/devPrefs'
import { themeFor, useThemeEffect } from '../engine/theme'
import { resetTips } from '../engine/tips'
import type { Action, QueuedItem } from '../engine/types'
import { shortcutLabel } from '../engine/shortcut'
import { etaWords } from '../engine/format'
import { isImageName } from '../engine/fileKinds'
import type { TransferId } from '../engine/ids'
import { names } from '../engine/words'
import { looksForComputers, targets } from '../engine/views'
import { hostSide } from '../platform'
import { readyLayout } from '../brand'
import { feedbackMail, LINKS } from '../links'
import { core, EVENT, STAGED_EVENT, UPDATE_EVENT } from './bridge'
import type { CoreEvent, CoreSnapshot, CoreTransfer, CoreUpdate } from './bridge'
import { appendLog, buildWorld, defaultUi, historyEntry, RECENT_AFTER_KEY, RECENT_HIDDEN_KEY, takeOffRecent } from './buildWorld'
import type { CoreUi, LogRun } from './buildWorld'
import { moment, startClock, MOMENT_MS } from './moment'
import type { Shown } from './moment'

const MAX_LOG = 300
/** Images previewed per drop or pick: the first this many (the rest keep the image icon) */
const PREVIEWS_AT_ONCE = 50

/** What the window says when an action fails: short, plain, what to do */
const SETTING = 'Couldn’t save that setting. Try again.'
const failWords: Partial<Record<Action['type'], string>> = {
  clearHistory: 'Couldn’t clear the history. Try again.',
  saveSettings: SETTING,
  setTarget: SETTING,
  setAppearance: SETTING,
  setOpenAtLogin: 'Couldn’t change Open at login. Try again.',
  setPeerIncoming: SETTING,
  setConnected: SETTING,
  renamePeer: 'Couldn’t rename that computer. Try again.',
  removePeer: 'Couldn’t remove that computer. Try again.',
  setShortcut: SETTING,
  setClipTo: SETTING,
  setClipSync: SETTING,
  clipSyncOff: SETTING,
  pauseClipSync: SETTING,
  resumeClipSync: SETTING,
  setShelfShare: SETTING,
  chooseReceiveDir: 'Couldn’t change the folder. Try again.',
  openReceived: 'Couldn’t open the folder. Try again.',
  openFile: 'Couldn’t open that file. Try again.',
  reveal: 'Couldn’t show that in its folder. Try again.',
  openUrl: 'Couldn’t open the link.',
  pickFiles: 'Couldn’t open the file picker. Try again.',
  historyRemove: 'Couldn’t change the history. Try again.',
  historyUndo: 'Couldn’t bring the history back.',
  checkUpdates: 'Couldn’t check for updates. Try again.',
  restartToUpdate: 'Couldn’t start the update. Try again.',
  updateLater: 'Couldn’t put the update off. Try again.',
  pair: 'Couldn’t start pairing. Try again.',
  pairing: 'Pairing didn’t go through. Try again.',
  pairCode: 'Pairing didn’t go through. Try again.',
  retrySearch: 'Couldn’t look again. Try again.',
  shelfAdd: 'Couldn’t change the Shelf. Try again.',
  shelfRename: 'Couldn’t change the Shelf. Try again.',
  shelfRemove: 'Couldn’t change the Shelf. Try again.',
  clearClips: 'Couldn’t clear that. Try again.',
  removeClip: 'Couldn’t remove that. Try again.',
  dismissClipNotice: 'Couldn’t dismiss that. Try again.',
  copyTechnicalLog: 'Couldn’t copy the technical log. Try again.',
  saveTechnicalLog: 'Couldn’t save the technical log. Try again.',
  sendFeedback: 'Couldn’t save the technical log. Try again.',
  fixFirewall: 'Couldn’t fix the firewall rule. Try again.',
}
const errText = (e: unknown) => (e instanceof Error ? e.message : typeof e === 'string' ? e : JSON.stringify(e))
const WORKING_OUT = etaWords({ kind: 'working_out' })

function systemTheme(): 'light' | 'dark' {
  return window.matchMedia?.('(prefers-color-scheme: dark)').matches ? 'dark' : 'light'
}

const newLive = (): Live => ({ progress: motionValue(0), rate: motionValue(0), eta: motionValue(WORKING_OUT) })

/** Mission 08 §4.2: the bar and the % glide toward what the core says, never
    jump, and take at least `MOMENT_MS` from 0 to 100 % (only the animation:
    the file is saved at once). Backwards (a resume) and reduced motion: at once. */
function glide(l: Live, target: number, reduced: boolean, running: Map<Live, { stop: () => void }>) {
  running.get(l)?.stop()
  const from = l.progress.get()
  if (reduced || target <= from) {
    l.progress.set(target)
    return
  }
  const duration = Math.max(0.35, ((target - from) * MOMENT_MS) / 1000)
  running.set(l, animate(l.progress, target, { duration, ease: [0.25, 0.1, 0.25, 1] }))
}

/** The real app: the world comes from the Rust core; actions become commands. */
export function CoreProvider({ children }: { children: ReactNode }) {
  const [snap, setSnap] = useState<{ value: CoreSnapshot; at: number } | null>(null)
  /** The newest clipboard item seen (null: no snapshot yet) */
  const lastClip = useRef<number | null>(null)
  const [logs, setLogs] = useState<LogRun[]>([])
  const [ui, setUi] = useState<CoreUi>(() => {
    // The app follows the system appearance; the dev panel can override it for this session
    const base = defaultUi()
    return { ...base, dev: { ...base.dev, ...loadDev(), theme: systemTheme() } }
  })
  const [mountedAt] = useState(() => Date.now())
  // The arrival moment, per transfer: a near-instant one still shows the
  // light and the landing
  const [shown, setShown] = useState<Record<TransferId, Shown>>({})
  const lives = useRef(new Map<TransferId, Live>())
  const glides = useRef(new Map<Live, { stop: () => void }>())
  const reducedRef = useRef(false)
  const live = useCallback((id: TransferId) => {
    let l = lives.current.get(id)
    if (!l) {
      l = newLive()
      lives.current.set(id, l)
    }
    return l
  }, [])
  const searchAnchor = useRef(0)
  const patchUi = useCallback((p: Partial<CoreUi>) => setUi((u) => ({ ...u, ...p })), [])
  // What Send clipboard said, shown for a few seconds
  const clipTimer = useRef(0)
  /** A failure, said where it's seen: the window's foot line, a line in
      Details (with the technical reason), and the console (beta.2: Settings
      failed only in the console in beta.1) */
  const fail = useCallback((text: string, what: string, e: unknown) => {
    console.error(what, e)
    const at = Date.now()
    patchUi({ clipResult: { ok: false, text, at } })
    window.clearTimeout(clipTimer.current)
    clipTimer.current = window.setTimeout(() => setUi((u) => (u.clipResult?.at === at ? { ...u, clipResult: undefined } : u)), 8000)
    setLogs((l) => appendLog(l, { atMs: at, tag: 'error', text, detail: `${what}: ${errText(e)}`, tone: 'err' }, MAX_LOG))
  }, [patchUi])
  const sayClip = useCallback(
    (ok: boolean, text: string, files?: string[]) => {
      const at = Date.now()
      patchUi({ clipResult: { ok, text, at, files } })
      window.clearTimeout(clipTimer.current)
      // An offer stays longer than a message: it asks for a press
      const shown = files?.length ? 20_000 : 6000
      clipTimer.current = window.setTimeout(() => setUi((u) => (u.clipResult?.at === at ? { ...u, clipResult: undefined } : u)), shown)
    },
    [patchUi],
  )

  // Snapshot + history first, then live events
  useEffect(() => {
    let alive = true
    const seen = new Map<string, CoreTransfer['phase']>()
    const accept = (value: CoreSnapshot) => {
      const now = Date.now()
      setShown((prev) => {
        const next: Record<string, Shown> = {}
        for (const t of value.transfers) next[t.id] = moment({ id: t.id, phase: t.phase }, prev[t.id]?.clock ?? startClock(), now)
        return next
      })
      for (const t of value.transfers) {
        const l = live(t.id)
        // A new transfer starts the bar where the core says it is; a paused
        // or resumed one shows what's kept, and works time left out again
        const was = seen.get(t.id)
        if (was === undefined || t.phase === 'paused' || (was !== 'running' && t.phase === 'running')) {
          l.progress.set(t.totalBytes ? t.bytes / t.totalBytes : 0)
          l.rate.set(0)
          l.eta.set(WORKING_OUT)
        }
        // Done before (or without) a last progress report: glide to the end
        if (t.phase === 'done' && was !== 'done' && was !== undefined) glide(l, 1, reducedRef.current, glides.current)
        seen.set(t.id, t.phase)
      }
      for (const id of [...lives.current.keys()]) {
        if (!value.transfers.some((t) => t.id === id)) {
          lives.current.delete(id)
          seen.delete(id)
        }
      }
      // A clipboard that just arrived: said briefly in the window (Mission 05
      // §3.1). Not on the first snapshot (that's history, not news).
      const newest = value.clips[0]
      if (newest && lastClip.current !== null && newest.id > lastClip.current) {
        sayClip(true, `${newest.private ? 'Private text' : 'Clipboard'} from ${newest.from}: ready to paste.`)
      }
      lastClip.current = newest?.id ?? lastClip.current ?? 0
      // Keep the search clock steady across snapshots (it only moves on "Try again")
      const start = now - value.searchMs
      if (Math.abs(start - searchAnchor.current) > 1500) searchAnchor.current = start
      setSnap({ value, at: searchAnchor.current + value.searchMs })
    }
    const unlisten = listen<CoreEvent>(EVENT, ({ payload }) => {
      if (!alive) return
      if (payload.type === 'snapshot') accept(payload)
      else if (payload.type === 'log') setLogs((l) => appendLog(l, payload, MAX_LOG))
      else if (payload.type === 'progress') {
        const l = live(payload.id)
        glide(l, payload.total ? payload.bytes / payload.total : 0, reducedRef.current, glides.current)
        l.rate.set(payload.speed ?? 0)
        // Everything has crossed: the other side is checking and saving the last of it
        l.eta.set(payload.total && payload.bytes >= payload.total ? 'Finishing…' : etaWords(payload.eta))
        setUi((u) => (u.currentFile[payload.id] === payload.file ? u : { ...u, currentFile: { ...u.currentFile, [payload.id]: payload.file } }))
      } else if (payload.type === 'notice' && payload.kind === 'clipboard') {
        // Also in the window: where it is, and how to paste it
        const paste = hostSide === 'mac' ? '⌘V' : 'Ctrl+V'
        sayClip(true, `${payload.title}: ${payload.body.replace(/ready to paste\.$/, `ready to paste with ${paste}.`)}`)
      }
    })
    const unlistenUpdate = listen<CoreUpdate>(UPDATE_EVENT, ({ payload }) => alive && patchUi({ update: payload }))
    core.updateStatus().then((u) => alive && u && patchUi({ update: u }), (e) => fail('Couldn’t read the update state.', 'updateStatus', e))
    core.shortcut().then((k) => alive && patchUi({ shortcut: k }), (e) => fail('Couldn’t read the clipboard shortcut.', 'shortcut', e))
    core.snapshot().then((s) => alive && accept(s), (e) => fail('Ithmo couldn’t start properly. Quit and open it again.', 'snapshot', e))
    core.logs().then(
      (history) => alive && setLogs((cur) => [...history.reduce((runs: LogRun[], l) => appendLog(runs, l, MAX_LOG), []), ...cur].slice(-MAX_LOG)),
      (e) => fail('Couldn’t read what happened so far.', 'logs', e),
    )
    // Only a build made on GitHub's computers has a login item to read (CLAUDE.md, "This Mac")
    core.loginItemAvailable().then(
      (ok) => {
        if (!alive) return
        patchUi({ openAtLoginAvailable: ok })
        if (ok) isEnabled().then((v) => alive && patchUi({ openAtLogin: v }), (e) => fail('Couldn’t read Open at login.', 'openAtLogin', e))
      },
      (e) => fail('Couldn’t read Open at login.', 'openAtLogin', e),
    )
    return () => {
      alive = false
      void unlisten.then((f) => f())
      void unlistenUpdate.then((f) => f())
    }
  }, [patchUi, sayClip, live, fail])

  // Follow the system appearance unless the dev panel picks one
  useEffect(() => {
    const mq = window.matchMedia?.('(prefers-color-scheme: dark)')
    if (!mq) return
    const onChange = () => setUi((u) => ({ ...u, dev: { ...u.dev, theme: systemTheme() } }))
    mq.addEventListener('change', onChange)
    return () => mq.removeEventListener('change', onChange)
  }, [])
  // Settings → Appearance (Mission 09 §8.1): System follows the computer
  // live (ui.dev.theme tracks it, or the dev panel's pick); Light and Dark stay
  useThemeEffect(themeFor(snap?.value.me.appearance, ui.dev.theme))

  // The arrival moments' clock also moves when a moment's time is up
  const transfers = snap?.value.transfers
  useEffect(() => {
    const untils = Object.values(shown)
      .map((x) => x.until)
      .filter((u): u is number => u !== null)
    if (!untils.length || !transfers) return
    const until = Math.min(...untils)
    // Never earlier than the deadline: the wall clock can step back, or a timer fire a little early
    const id = window.setTimeout(() => {
      const now = Math.max(Date.now(), until)
      setShown((prev) => {
        const next: Record<string, Shown> = {}
        for (const t of transfers) next[t.id] = moment({ id: t.id, phase: t.phase }, prev[t.id]?.clock ?? startClock(), now)
        return next
      })
    }, Math.max(0, until - Date.now()))
    return () => window.clearTimeout(id)
  }, [shown, transfers])
  // Landing without a bar: the receiving edge fills quickly, then the flash
  const landing = transfers?.find((t) => t.phase === 'done' && shown[t.id]?.phase === 'running' && !shown[t.id]?.bar)?.id ?? null
  const reducedMotion = ui.dev.reducedMotion
  useEffect(() => {
    reducedRef.current = reducedMotion || !!window.matchMedia?.('(prefers-reduced-motion: reduce)').matches
  }, [reducedMotion])
  useEffect(() => {
    if (!landing) return
    const progress = live(landing).progress
    if (reducedMotion || window.matchMedia?.('(prefers-reduced-motion: reduce)').matches) {
      progress.set(1)
      return
    }
    const controls = animate(progress, [0, 1], { duration: 0.6, ease: [0.16, 1, 0.3, 1] })
    return () => controls.stop()
  }, [landing, reducedMotion, live])

  const world = useMemo(() => {
    const value = snap?.value ?? null
    const held = (t: CoreTransfer) => shown[t.id]?.phase && shown[t.id].phase !== t.phase
    const patched = value && {
      ...value,
      transfers: value.transfers.map((t) => (held(t) ? { ...t, phase: shown[t.id].phase! } : t)),
    }
    const w = buildWorld(patched, logs, ui, snap?.at ?? mountedAt)
    return {
      ...w,
      sessions: w.sessions.map((s) => {
        const t = value?.transfers.find((x) => x.id === s.id)
        const sh = shown[s.id]
        const isHeld = !!t && !!sh?.phase && sh.phase !== t.phase
        const brief = !!sh && sh.phase === 'running' && !sh.bar
        return isHeld || brief ? { ...s, brief, held: isHeld } : s
      }),
    }
  }, [snap, logs, ui, mountedAt, shown])
  const latest = useRef(world)
  useEffect(() => {
    latest.current = world
  })
  const looking = looksForComputers(world)
  useEffect(() => {
    core.looking(looking).catch((e: unknown) => console.error('looking', e))
  }, [looking])

  /** Sends the paths to the chosen devices: one transfer each. Says per
      device what didn't start; true if any did. */
  const sendPaths = useCallback(
    (paths: string[]) => {
      // Ticked and connected; a busy one gets them next (the core queues it)
      const { to: ready, busy, away } = targets(latest.current)
      const to = [...ready, ...busy].map((p) => p.id)
      if (paths.length === 0) return Promise.resolve(false)
      if (!to.length) {
        const why = away.length
            ? `Not sent: ${names(away.map((p) => p.name))} ${away.length > 1 ? 'aren’t' : 'isn’t'} connected right now.`
            : 'Not sent: tick a computer to send to first.'
        patchUi({ sendErrors: [why] })
        return Promise.resolve(false)
      }
      // The core decides whether sending is allowed (pairing, Files from, busy)
      return core.send(to, paths).then(
        (results) => {
          const errors = results.filter((r) => r.error).map((r) => r.error!)
          patchUi({ sendErrors: errors })
          return results.some((r) => !r.error)
        },
        (e: unknown) => {
          patchUi({ sendErrors: [String(e)] })
          return false
        },
      )
    },
    [patchUi],
  )

  /** Adds paths to the send list (once each), then asks the core what they hold */
  const queuePaths = useCallback((paths: string[]) => {
    const fresh = [...new Set(paths)].filter((p) => !latest.current.queue.some((q) => q.path === p))
    if (!fresh.length) return
    const added: QueuedItem[] = fresh.map((path) => ({ path, name: path.split(/[\\/]/).filter(Boolean).pop() ?? path, kind: null }))
    setUi((u) => ({ ...u, queue: [...u.queue, ...added] }))
    core.describe(fresh).then(
      (found) => {
        setUi((u) => ({
          ...u,
          queue: u.queue.map((q) => {
            const i = fresh.indexOf(q.path)
            if (i < 0) return q
            const d = found[i]
            return d
              ? { ...q, name: d.name, kind: d.folder ? 'folder' : 'file', bytes: d.bytes, count: d.folder ? d.files : undefined }
              : { ...q, kind: 'file', unusable: true }
          }),
        }))
        // The owner's Send review: a small picture of each image, one at a
        // time (a big photo takes a moment), while it's still on the list
        // The grid (Mission 10 §10) asks for its own thumbnails, only for the tiles in view
        // (stage/useThumb.ts); only the list's rows are given a picture here
        const images =
          readyLayout === 'list'
            ? fresh.filter((_, i) => found[i] && !found[i]!.folder && isImageName(found[i]!.name)).slice(0, PREVIEWS_AT_ONCE)
            : []
        void (async () => {
          for (const path of images) {
            if (!latest.current.queue.some((q) => q.path === path)) continue
            const url = await core.preview(path).catch(() => null)
            if (url) setUi((u) => ({ ...u, queue: u.queue.map((q) => (q.path === path ? { ...q, preview: url } : q)) }))
          }
        })()
      },
      (e: unknown) => fail('Couldn’t read what was added. Try again.', 'describe', e),
    )
  }, [fail])

  const dispatch = useCallback(
    (a: Action) => {
      const report = (e: unknown) => fail(failWords[a.type] ?? 'That didn’t work. Try again.', a.type, e)
      switch (a.type) {
        case 'setMode':
          patchUi({ mode: a.mode })
          return
        case 'setTarget':
          patchUi({ target: a.ids })
          void core.saveSettings({ sendTo: a.ids }).catch(report)
          return
        case 'openPanel':
          patchUi({ panel: a.panel, helpTopic: a.topic, connect: { busy: false } })
          // History: its whole list, from the core (Send shows the newest few)
          if (a.panel === 'history') core.history().then((list) => patchUi({ history: list.map(historyEntry) }), report)
          // Pair another computer: look again, so every computer nearby shows (Mission 05 §1.8)
          if (a.panel === 'add') void core.retry().catch(report)
          return
        case 'connect':
          patchUi({ connect: { busy: true } })
          core.connect(a.address).then(
            (found) => {
              const host = found.addr?.replace(/:\d+$/, '') ?? a.address
              if (found.paired) {
                // Nothing to pair: say so, so nobody wonders whether pairing was lost
                patchUi({ panel: null, connect: { busy: false } })
                sayClip(true, `Reached ${found.name} at ${host}. It’s already paired.`)
              } else {
                // With other devices paired, the list of nearby computers has its Pair key
                const others = latest.current.peers.some((p) => p.paired)
                patchUi({ panel: others ? 'add' : null, connect: { busy: false } })
              }
            },
            (e: unknown) => patchUi({ connect: { busy: false, error: String(e) } }),
          )
          return
        case 'retrySearch':
          void core.retry().catch(report)
          return
        case 'pair':
          patchUi({ panel: null })
          void core.pair(a.id).catch(report)
          return
        case 'pairing': {
          const pr = latest.current.pairing
          const who = pr && latest.current.peers.find((p) => p.id === pr.peer)
          void core.pairing({ type: a.action }).then(() => {
            if (a.action === 'ignore' && pr) {
              // Say what Ignore did, and remember it so the next screen doesn't push Pair
              setUi((u) => ({ ...u, ignored: [...(u.ignored ?? []), pr.peer] }))
              sayClip(true, `Ignored ${who?.name ?? 'the request'} (${pr.peerAddr}). Nothing was paired.`)
            } else if (a.action === 'allowAgain') {
              sayClip(true, 'Pairing requests are allowed again.')
            }
          }, report)
          return
        }
        case 'pairCode':
          void core.pairing({ type: 'code', code: a.code }).catch(report)
          return
        case 'setPeerIncoming':
          void core.setIncoming(a.id, a.value).catch(report)
          return
        case 'setConnected':
          void core.setConnected(a.id, a.value).catch(report)
          return
        case 'renamePeer':
          void core.renamePeer(a.id, a.name).catch(report)
          return
        case 'removePeer':
          void core.removePeer(a.id).catch(report)
          return
        case 'saveSettings':
          // Test builds on: look at the beta feed now, not in four hours
          void core
            .saveSettings(a.patch)
            .then(() => (a.patch.testBuilds ? core.checkUpdates() : undefined))
            .catch(report)
          return
        case 'chooseReceiveDir':
          void open({ directory: true, multiple: false, defaultPath: latest.current.settings.receiveDir || undefined })
            .then((dir) => (typeof dir === 'string' ? core.saveSettings({ receiveDir: dir }) : undefined))
            .catch(report)
          return
        case 'setOpenAtLogin':
          // Never asks the system for a login item unless this build can have one (the switch is
          // greyed out otherwise; CLAUDE.md, "This Mac")
          if (latest.current.settings.openAtLoginAvailable) {
            void (a.value ? enable() : disable())
              .then(() => isEnabled())
              .then((v) => patchUi({ openAtLogin: v }))
              .catch(report)
          }
          return
        // Mission 10 §2: no tour. The welcome ends with Get started or Skip; only
        // "seen" is stored. Pairing is the normal pairing screen: with nothing
        // paired the window shows it by itself.
        case 'endWelcome':
          patchUi({ welcomeDone: true })
          core.saveSettings({ firstRun: 'done' }).catch(report)
          return
        case 'showWelcomeAgain':
          resetTips()
          patchUi({ panel: null, welcomeDone: false })
          core.saveSettings({ firstRun: 'welcome' }).catch(report)
          return
        case 'setAppearance':
          core.saveSettings({ appearance: a.value }).catch(report)
          return
        case 'pickFiles':
          void open({ multiple: true, directory: !!a.folders })
            .then((picked) => queuePaths(picked === null ? [] : Array.isArray(picked) ? picked : [picked]))
            .catch(report)
          return
        case 'queuePaths':
          queuePaths(a.paths)
          return
        case 'unqueue':
          setUi((u) => ({ ...u, queue: u.queue.filter((q) => q.path !== a.path) }))
          return
        case 'clearQueue':
          patchUi({ queue: [] })
          return
        case 'sendQueue': {
          const paths = latest.current.queue.filter((q) => !q.unusable).map((q) => q.path)
          // One transfer per chosen device; the list empties once any has
          // started, with what can't be sent (already said to be left out)
          void sendPaths(paths).then((ok) => ok && setUi((u) => ({ ...u, queue: u.queue.filter((q) => !paths.includes(q.path) && !q.unusable) })))
          return
        }
        case 'dismissErrors':
          patchUi({ sendErrors: [] })
          return
        case 'openReceived':
          void core.openReceived().catch(report)
          return
        case 'openFile':
          void core.openFile(a.path).catch(report)
          return
        case 'reveal':
          if (a.path) void revealItemInDir(a.path).catch(report)
          return
        case 'openUrl':
          void openUrl(a.url).catch(report)
          return
        case 'checkUpdates':
          void core.checkUpdates().catch(report)
          return
        case 'sendClipboard':
          core.sendClipboard(a.ids).then(
            (sent) => sayClip(true, sent.said, sent.files.length ? sent.files : undefined),
            (text) => sayClip(false, String(text)),
          )
          return
        case 'sendText':
          core.sendText(a.ids, a.text, a.private ?? false).then(
            (said) => sayClip(true, said),
            (e) => sayClip(false, String(e)),
          )
          return
        case 'sendPaths':
          patchUi({ clipResult: undefined })
          void sendPaths(a.paths)
          return
        case 'copyTechnicalLog':
          core.copyTechnicalLog().then(
            () => sayClip(true, 'Technical log copied. Paste it into a message for support.'),
            (e) => sayClip(false, `The technical log wasn’t copied: ${String(e)}`),
          )
          return
        case 'sendFeedback': {
          // The log as a file to attach (a mailto link can't attach it), shown
          // in Finder / Explorer; then the mail, once the address is confirmed
          const me = latest.current.settings
          const mail = feedbackMail({ version: me.appVersion, os: me.osVersion, withLog: a.withLog })
          const saved = a.withLog || !mail ? core.saveTechnicalLog() : Promise.resolve('')
          saved.then(
            (path) => {
              if (path) void revealItemInDir(path).catch(report)
              if (mail) void openUrl(mail).catch(report)
              else sayClip(true, `Feedback by email isn’t set up yet. The technical log is saved in Downloads${path ? `: ${path.split(/[\\/]/).pop()}` : ''}.`)
            },
            (e) => sayClip(false, `The technical log wasn’t saved: ${String(e)}`),
          )
          return
        }
        case 'saveTechnicalLog':
          core.saveTechnicalLog().then(
            (path) => revealItemInDir(path).catch(() => sayClip(true, `Technical log saved: ${path}`)),
            (e) => sayClip(false, `The technical log wasn’t saved: ${String(e)}`),
          )
          return
        case 'copyClip': {
          const priv = latest.current.clipboard?.items.some((c) => c.id === a.id && c.private)
          core.copyClip(a.id).then(
            () => sayClip(true, priv ? 'On the clipboard again, kept out of clipboard history.' : 'On the clipboard again, ready to paste.'),
            (text) => sayClip(false, String(text)),
          )
          return
        }
        case 'clearClips': {
          const n = latest.current.clipboard?.items.length ?? 0
          core.clearClips().then(
            () => sayClip(true, `Shelf cleared (${n === 1 ? '1 item' : `${n} items`}). Your clipboard is as it was.`),
            report,
          )
          return
        }
        case 'removeClip':
          void core.removeClip(a.id).catch(report)
          return
        // The Shelf (Mission 05 §3.2); its messages share the clipboard's line
        case 'shelfAdd':
          core.shelfAdd(a.name, a.text, a.private).then(
            () => sayClip(true, a.private ? 'Kept on the Shelf, private.' : 'Kept on the Shelf.'),
            (e) => sayClip(false, String(e)),
          )
          return
        case 'shelfEdit':
          core.shelfEdit(a.id, null, a.text, a.private).then(
            () => sayClip(true, 'Saved on the Shelf.'),
            (e: unknown) => sayClip(false, String(e)),
          )
          return
        case 'shelfRename':
          core.shelfEdit(a.id, a.name, null).catch((e) => sayClip(false, String(e)))
          return
        // Mission 10 §5: no "Removed · Undo" row (it made the list jump); the Shelf's × is a
        // double press, Clear Shelf asks first
        case 'shelfRemove':
          void core.shelfRemove(a.ids).catch(report)
          return
        case 'shelfCopy': {
          const priv = latest.current.shelf.some((i) => i.id === a.id && i.private)
          core.shelfCopy(a.id).then(
            () => sayClip(true, priv ? 'Copied, kept out of clipboard history.' : 'Copied. Paste it anywhere.'),
            (e) => sayClip(false, String(e)),
          )
          return
        }
        case 'shelfReveal':
          core.shelfReveal(a.id).then((text) => {
            if (text === null) return
            patchUi({ revealed: { id: a.id, text } })
            // Hidden again after a few seconds; never kept anywhere else
            window.setTimeout(() => setUi((u) => (u.revealed?.id === a.id ? { ...u, revealed: undefined } : u)), 6000)
          }, report)
          return
        case 'setShelfShare':
          void core.setShelfShare(a.id, a.on).catch(report)
          return
        case 'setYours':
          void core.setYours(a.id, a.yours).catch(report)
          return
        case 'ownerSkip':
          setUi((u) => ((u.ownerSkipped ?? []).includes(a.id) ? u : { ...u, ownerSkipped: [...(u.ownerSkipped ?? []), a.id] }))
          return
        case 'recentRemove': {
          // Only this delivery goes, and no older one slides up into its place (DECISIONS 578)
          setUi((u) => {
            const next = takeOffRecent(u, a.id, a.oldest)
            try {
              localStorage.setItem(RECENT_AFTER_KEY, String(next.recentAfter))
              localStorage.setItem(RECENT_HIDDEN_KEY, JSON.stringify(next.recentHidden))
            } catch {
              // Storage refused: it holds until Ithmo quits
            }
            return { ...u, ...next }
          })
          return
        }
        case 'copyDownloadLink':
          core.copyText(LINKS.download).then(() => sayClip(true, 'Download link copied. Paste it in a message to the other computer.'), report)
          return
        case 'shelfPutReceived': {
          const priv = latest.current.clipboard?.items.some((c) => c.id === a.id && c.private)
          core.shelfPutReceived(a.id).then(
            () => sayClip(true, priv ? 'Kept on the Shelf, private.' : 'Kept on the Shelf.'),
            (e) => sayClip(false, String(e)),
          )
          return
        }
        case 'saveClipImage': {
          const d = new Date()
          const p2 = (n: number) => String(n).padStart(2, '0')
          const name = `Clipboard image ${d.getFullYear()}-${p2(d.getMonth() + 1)}-${p2(d.getDate())} ${p2(d.getHours())}.${p2(d.getMinutes())}.${p2(d.getSeconds())}`
          core.saveClipImage(a.id, name).then(
            (path) => {
              sayClip(true, `Saved as ${path.split(/[\\/]/).pop()} in your received files folder.`)
              void revealItemInDir(path).catch(report)
            },
            (e) => sayClip(false, String(e)),
          )
          return
        }
        case 'dismissClipNotice':
          void core.dismissClipNotice().catch(report)
          return
        case 'setClipSync':
          void core.setClipSync(a.id, a.on).catch(report)
          return
        case 'clipSyncOff':
          void core.clipSyncOff().catch(report)
          return
        case 'pauseClipSync':
          void core.pauseClipSync(a.minutes).catch(report)
          return
        case 'resumeClipSync':
          void core.resumeClipSync().catch(report)
          return
        case 'setClipTo':
          void core.setClipTo(a.id, a.to).catch(report)
          return
        case 'setShortcut':
          core.setShortcut(a.shortcut).then(
            (k) => patchUi({ shortcut: k }),
            // Name the one that was refused, and the one that still works
            () =>
              setUi((u) => {
                if (!u.shortcut) return u
                const tried = shortcutLabel(a.shortcut, hostSide)
                const kept = shortcutLabel(u.shortcut.shortcut, hostSide)
                const error = `${tried} can’t be used: another app has it, or the system keeps it. ${kept} still works.`
                return { ...u, shortcut: { ...u.shortcut, error } }
              }),
          )
          return
        case 'restartToUpdate':
          void core.restartToUpdate().catch(report)
          return
        case 'updateLater':
          void core.updateLater().catch(report)
          return
        case 'accept':
          void core.accept(a.id, !!a.always).catch(report)
          return
        case 'decline':
          void core.decline(a.id).catch(report)
          return
        case 'fixFirewall':
          patchUi({ fix: { busy: true } })
          core.fixFirewall().then(
            (text) => patchUi({ fix: { busy: false, ok: true, text } }),
            (text) => patchUi({ fix: { busy: false, ok: false, text: String(text) } }),
          )
          return
        case 'sendAgain':
          core.sendAgain(a.id).catch((e: unknown) => patchUi({ sendErrors: [String(e)] }))
          return
        case 'cancel':
          void core.cancel(a.id).catch(report)
          return
        case 'historySendAgain':
          core.historySendAgain(a.id).then(
            () => patchUi({ panel: null }),
            (e: unknown) => patchUi({ sendErrors: [String(e)] }),
          )
          return
        case 'copyReceived':
          // Answered where it was pressed: the key says "Copied" for a moment,
          // and what isn't there any more is said under the delivery's name
          core.copyReceived(a.id).then(
            (left) => {
              const at = Date.now()
              patchUi({ copied: { id: a.id, at, fresh: true, said: left ?? undefined } })
              window.setTimeout(() => setUi((u) => (u.copied?.at === at ? { ...u, copied: { ...u.copied, fresh: false } } : u)), 1500)
            },
            (e: unknown) => patchUi({ copied: { id: a.id, at: Date.now(), fresh: false, said: String(e) } }),
          )
          return
        case 'clipNotNow':
          void core.clipNotNow(a.id).catch(report)
          return
        case 'shelfHide':
          patchUi({ revealed: undefined })
          return
        case 'chooseTargetShown':
          patchUi({ chooseAt: undefined })
          return
        case 'clearHistory':
          core.clearHistory().then(() => patchUi({ history: [] }), report)
          return
        case 'historyRemove': {
          // Off the list at once; the core's list follows (the files stay)
          setUi((u) => ({ ...u, history: a.ids ? u.history?.filter((e) => !a.ids!.includes(e.id)) : [] }))
          core
            .historyRemove(a.ids)
            .then(() => core.history())
            .then((list) => patchUi({ history: list.map(historyEntry) }), report)
          // Clear all can be undone for a few seconds, as on the Shelf
          if (a.ids === null) {
            const until = Date.now() + 8000
            patchUi({ historyUndoUntil: until })
            window.setTimeout(() => setUi((u) => (u.historyUndoUntil === until ? { ...u, historyUndoUntil: undefined } : u)), 8000)
          }
          return
        }
        case 'historyUndo':
          patchUi({ historyUndoUntil: undefined })
          core
            .historyUndo()
            .then(() => core.history())
            .then((list) => patchUi({ history: list.map(historyEntry) }), report)
          return
        case 'preview': {
          // Asked once per file ('' while it's being made, or if it can't be)
          if (latest.current.previews?.[a.path] !== undefined) return
          setUi((u) => ({ ...u, previews: { ...u.previews, [a.path]: '' } }))
          core.preview(a.path).then(
            (url) => url && setUi((u) => ({ ...u, previews: { ...u.previews, [a.path]: url } })),
            () => {},
          )
          return
        }
        case 'pause':
          void core.pause(a.id).catch(report)
          return
        case 'resume':
          void core.resume(a.id).catch(report)
          return
        case 'continue':
          void core.continueTransfer(a.id).catch(report)
          return
        case 'unqueueNext':
          void core.unqueueNext(a.id).catch(report)
          return
        case 'dismiss':
          void core.dismiss(a.id).catch(report)
          return
        case 'dev':
          setUi((u) => {
            const dev = { ...u.dev, ...a.patch }
            saveDev(dev)
            return { ...u, dev }
          })
          return
      }
    },
    [patchUi, sendPaths, queuePaths, sayClip, fail],
  )

  // "Send with Ithmo" (Finder's Services, Explorer's context menu) and drops
  // on the Dock icon: the shell stages paths and says so; they join the send
  // list for the current target, and with a choice of where, the chooser
  // opens (Mission 07 §4.4.3). Nothing is sent until Send is pressed.
  useEffect(() => {
    // Taken paths are handed over once: always used, even if this effect
    // has been torn down meanwhile (React runs it twice in development)
    const take = () =>
      core.takeStaged().then((paths) => {
        if (!paths.length) return
        // The device panel opens the chooser if there's a choice of where
        patchUi({ panel: null, chooseAt: Date.now() })
        queuePaths(paths)
      }, (e: unknown) => fail('Couldn’t pick up the files to send. Try again.', 'takeStaged', e))
    const off = listen(STAGED_EVENT, () => void take())
    void take()
    return () => void off.then((f) => f())
  }, [patchUi, queuePaths, fail])

  // Native drag and drop: hover state for the drop zone; dropped paths join the send list
  useEffect(() => {
    const off = getCurrentWebview().onDragDropEvent(({ payload }) => {
      if (payload.type === 'enter' || payload.type === 'over') {
        if (!latest.current.dragOver) patchUi({ dragOver: true })
      } else if (payload.type === 'leave') {
        patchUi({ dragOver: false })
      } else if (payload.type === 'drop') {
        patchUi({ dragOver: false })
        // Mission 08 §6.3: kept even with nothing paired or connected; the
        // send list says what's needed ("Pair a computer to send these")
        queuePaths(payload.paths)
      }
    })
    return () => void off.then((f) => f())
  }, [patchUi, queuePaths])

  return (
    <PortalContext value={{ world, dispatch, live }}>
      <MotionConfig reducedMotion={ui.dev.reducedMotion ? 'always' : 'user'}>{children}</MotionConfig>
    </PortalContext>
  )
}
