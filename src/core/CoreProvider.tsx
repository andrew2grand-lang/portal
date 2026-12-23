import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import type { ReactNode } from 'react'
import { animate, MotionConfig } from 'motion/react'
import { listen } from '@tauri-apps/api/event'
import { getCurrentWebview } from '@tauri-apps/api/webview'
import { open } from '@tauri-apps/plugin-dialog'
import { openUrl, revealItemInDir } from '@tauri-apps/plugin-opener'
import { disable, enable, isEnabled } from '@tauri-apps/plugin-autostart'
import { PortalContext } from '../engine/context'
import { loadDev, saveDev } from '../engine/devPrefs'
import { themeFor, useThemeEffect } from '../engine/theme'
import { resetTips } from '../engine/tips'
import { fileName, keeps, opensWith } from '../engine/report'
import type { Action, QueuedItem, ReportState } from '../engine/types'
import { shortcutLabel } from '../engine/shortcut'
import { etaWords } from '../engine/format'
import { isImageName } from '../engine/fileKinds'
import type { TransferId } from '../engine/ids'
import { names } from '../engine/words'
import { looksForComputers, sending, targets } from '../engine/views'
import { hostSide } from '../platform'
import { readyLayout } from '../brand'
import { LINKS, reportForm } from '../links'
import { core, EVENT, STAGED_EVENT, UPDATE_EVENT } from './bridge'
import type { CoreEvent, CoreSnapshot, CoreTransfer, CoreUpdate } from './bridge'
import { appendLog, buildWorld, defaultUi, earlierOf, historyEntry, keepItems, RECENT_AFTER_KEY, RECENT_HIDDEN_KEY, takeOffRecent } from './buildWorld'
import { errText, forPerson } from './errors'
import type { CoreUi, LogRun } from './buildWorld'
import { moments } from './moment'
import type { Shown } from './moment'
import { glideFor, newNumbers } from './numbers'
import type { Amounts, Numbers } from './numbers'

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
  showReport: 'Couldn’t show that in its folder. Try again.',
  fixFirewall: 'Couldn’t fix the firewall rule. Try again.',
}

function systemTheme(): 'light' | 'dark' {
  return window.matchMedia?.('(prefers-color-scheme: dark)').matches ? 'dark' : 'light'
}

/** Brings a transfer's numbers to where they are now, each in its time (`glideFor`).
    What was seen of the whole before is where it was going to, not how far it had got:
    news in the middle of its way doesn't start it again. */
function goTo(l: Numbers, now: Amounts, still: boolean, seen: Map<Numbers, number>) {
  const was = { bytes: l.bytes.get(), total: seen.get(l) ?? 0 }
  const takes = glideFor(was, now, still)
  if (takes.bytes) void animate(l.bytes, now.bytes, { duration: takes.bytes, ease: [0.25, 0.1, 0.25, 1] })
  else if (now.bytes !== was.bytes) l.bytes.jump(now.bytes)
  if (now.total === was.total) return
  seen.set(l, now.total)
  if (takes.total) void animate(l.total, now.total, { duration: takes.total, ease: [0.4, 0, 0.2, 1] })
  else l.total.jump(now.total)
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
  // The arrival moment, per transfer: a near-instant one is still seen
  const [shown, setShown] = useState<Record<TransferId, Shown>>({})
  const lives = useRef(new Map<TransferId, Numbers>())
  /** How large the whole of each was when its numbers last set out for it */
  const wholes = useRef(new Map<Numbers, number>())
  const reducedRef = useRef(false)
  const live = useCallback((id: TransferId) => {
    let l = lives.current.get(id)
    if (!l) {
      l = newNumbers()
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
    /** What went before each in the same send, in bytes: its own numbers begin after them */
    const before = new Map<string, number>()
    let last: CoreSnapshot | null = null
    const accept = (news: CoreSnapshot) => {
      const now = Date.now()
      const value = keepItems(last, news)
      last = value
      setShown((prev) => moments(value.transfers, prev, now))
      for (const t of value.transfers) {
        const l = live(t.id)
        const was = seen.get(t.id)
        const first = earlierOf(t)?.bytes ?? 0
        before.set(t.id, first)
        // While it runs, its bytes come with its progress; a new one, and one that's held
        // up or goes on again, shows what the core says is there (its time left holds: §3.5)
        const says = was === undefined || t.phase === 'paused' || (was !== 'running' && t.phase === 'running')
        const over = t.phase === 'done' && was !== 'done'
        const bytes = over ? first + t.totalBytes : says ? first + t.bytes : l.bytes.get()
        goTo(l, { bytes, total: first + t.totalBytes }, reducedRef.current || (over && was === undefined), wholes.current)
        if (says) l.rate.set(0)
        // Done before (or without) a last progress report: nothing is left to wait for
        if (over) l.eta.set(etaWords({ kind: 'finishing' }))
        seen.set(t.id, t.phase)
      }
      for (const [id, l] of [...lives.current]) {
        if (!value.transfers.some((t) => t.id === id)) {
          lives.current.delete(id)
          wholes.current.delete(l)
          seen.delete(id)
          before.delete(id)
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
        // Nothing here draws the window again: it comes many times a second
        const l = live(payload.id)
        const first = before.get(payload.id) ?? 0
        goTo(l, { bytes: first + payload.bytes, total: first + payload.total }, reducedRef.current, wholes.current)
        l.rate.set(payload.speed ?? 0)
        l.eta.set(etaWords(payload.eta))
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
      setShown((prev) => moments(transfers, prev, now))
    }, Math.max(0, until - Date.now()))
    return () => window.clearTimeout(id)
  }, [shown, transfers])
  const reducedMotion = ui.dev.reducedMotion
  useEffect(() => {
    reducedRef.current = reducedMotion || !!window.matchMedia?.('(prefers-reduced-motion: reduce)').matches
  }, [reducedMotion])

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
        const late = !!sh?.clock.late
        return isHeld || late ? { ...s, held: isHeld, late } : s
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
      // Ticked and connected; for a busy one they go with what's on its way, or after it (the core decides)
      const { to: ready, busy, away } = targets(latest.current)
      const to = [...ready, ...busy].map((p) => p.id)
      // Said on the screen that's made for it; a send that's under way has no room for that: the foot's line
      const refused = (why: string[]) => (sending(latest.current) ? why.length > 0 && sayClip(false, why.join(' ')) : patchUi({ sendErrors: why }))
      if (paths.length === 0) return Promise.resolve(false)
      if (!to.length) {
        const why = away.length
            ? `Not sent: ${names(away.map((p) => p.name))} ${away.length > 1 ? 'aren’t' : 'isn’t'} connected right now.`
            : 'Not sent: tick a computer to send to first.'
        refused([why])
        return Promise.resolve(false)
      }
      // The core decides whether sending is allowed (pairing, Files from, busy)
      return core.send(to, paths).then(
        (results) => {
          refused(results.filter((r) => r.error).map((r) => r.error!))
          return results.some((r) => !r.error)
        },
        (e: unknown) => {
          refused([String(e)])
          return false
        },
      )
    },
    [patchUi, sayClip],
  )

  /** Adds paths to the send list (once each), then asks the core what they hold */
  const queuePaths = useCallback((paths: string[]) => {
    const there = new Set(latest.current.queue.map((q) => q.path))
    const fresh = [...new Set(paths)].filter((p) => !there.has(p))
    if (!fresh.length) return
    /** Where each is in the core's answer: 5,000 files are looked up, not searched for (Mission 11 §5.4) */
    const place = new Map(fresh.map((p, i) => [p, i]))
    const added: QueuedItem[] = fresh.map((path) => ({ path, name: path.split(/[\\/]/).filter(Boolean).pop() ?? path, kind: null }))
    setUi((u) => ({ ...u, queue: [...u.queue, ...added] }))
    core.describe(fresh).then(
      (found) => {
        setUi((u) => ({
          ...u,
          queue: u.queue.map((q) => {
            const i = place.get(q.path)
            if (i === undefined) return q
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

  /** Files somebody dropped, picked, or handed over from Finder, Explorer or the menu bar.
      While a send is under way they join it at once, no list and no other Send
      (Mission 11 §3.2); else they're collected in the list. */
  const takePaths = useCallback((paths: string[]) => {
    if (!sending(latest.current)) return queuePaths(paths)
    void sendPaths([...new Set(paths)])
  }, [queuePaths, sendPaths])

  const dispatch = useCallback(
    (a: Action) => {
      const report = (e: unknown) => fail(forPerson(e) ?? failWords[a.type] ?? 'That didn’t work. Try again.', a.type, e)
      switch (a.type) {
        case 'setMode':
          patchUi({ mode: a.mode })
          return
        case 'setTarget':
          patchUi({ target: a.ids })
          void core.saveSettings({ sendTo: a.ids }).catch(report)
          return
        case 'openPanel':
          patchUi({ panel: a.panel, settingsTab: a.tab, connect: { busy: false } })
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
        case 'showTipsAgain':
          resetTips()
          core.saveSettings({ placeAsked: false }).catch(report)
          return
        case 'setAppearance':
          core.saveSettings({ appearance: a.value }).catch(report)
          return
        case 'pickFiles':
          void open({ multiple: true, directory: !!a.folders })
            .then((picked) => takePaths(picked === null ? [] : Array.isArray(picked) ? picked : [picked]))
            .catch(report)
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
        case 'openReport':
          setUi((u) => ({ ...u, report: opensWith(a.about ?? '', u.reportKept) }))
          return
        case 'closeReport':
          // Esc, × or Cancel: what was typed is there the next time, until a report is saved
          setUi((u) => ({ ...u, report: undefined, reportKept: u.report && !u.report.path ? keeps(a.words, u.report, u.reportKept) : u.reportKept }))
          return
        case 'saveReport': {
          if (!latest.current.report || latest.current.report.saving) return
          setUi((u) => (u.report ? { ...u, report: { ...u.report, saving: true, error: undefined } } : u))
          // Closed meanwhile (or another one opened): then the window's foot says how it went
          const done = (p: Partial<ReportState>, foot: string) => {
            if (!latest.current.report?.saving) sayClip(!p.error, foot)
            setUi((u) => ({ ...u, ...(p.path ? { reportKept: null } : {}), report: u.report?.saving ? { ...u.report, ...p, saving: false } : u.report }))
          }
          core.saveReport(a.what, latest.current.report.about, a.log, -new Date().getTimezoneOffset()).then(
            (path) => {
              done({ path }, `“${fileName(path)}” is in Downloads.`)
              const form = reportForm()
              if (form) void openUrl(form).catch(report)
            },
            (e) => {
              console.error('saveReport', e)
              const error = `Couldn’t save the report. ${String(e)}`
              done({ error }, error)
            },
          )
          return
        }
        case 'showReport': {
          const path = latest.current.report?.path
          patchUi({ report: undefined })
          if (path) void revealItemInDir(path).catch(report)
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
        case 'putAway':
          core.putAway(a.id, a.place).catch(report)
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
          if (a.asked) core.saveSettings({ placeAsked: true }).catch(report)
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
    [patchUi, sendPaths, takePaths, sayClip, fail],
  )

  // "Send with Ithmo" (Finder's Services, Explorer's context menu) and drops
  // on the Dock icon: the shell stages paths and says so; they join the send
  // that's under way, else the send list for the current target, and with a
  // choice of where, the chooser opens (Mission 07 §4.4.3). A new send never
  // starts before Send is pressed.
  useEffect(() => {
    // Taken paths are handed over once: always used, even if this effect
    // has been torn down meanwhile (React runs it twice in development)
    const take = () =>
      core.takeStaged().then((paths) => {
        if (!paths.length) return
        // The device panel opens the chooser if there's a choice of where
        patchUi({ panel: null, chooseAt: Date.now() })
        takePaths(paths)
      }, (e: unknown) => fail('Couldn’t pick up the files to send. Try again.', 'takeStaged', e))
    const off = listen(STAGED_EVENT, () => void take())
    void take()
    return () => void off.then((f) => f())
  }, [patchUi, takePaths, fail])

  // Native drag and drop: hover state for the drop zone; dropped paths join the send, or the send list
  useEffect(() => {
    const off = getCurrentWebview().onDragDropEvent(({ payload }) => {
      // A picture of the problem, dropped on the report: that isn't for the other computer. It takes
      // text only, so nothing happens; unseen under the sheet the file would have joined the send
      if (latest.current.report && payload.type !== 'leave') return
      if (payload.type === 'enter' || payload.type === 'over') {
        if (!latest.current.dragOver) patchUi({ dragOver: true })
      } else if (payload.type === 'leave') {
        patchUi({ dragOver: false })
      } else if (payload.type === 'drop') {
        patchUi({ dragOver: false })
        // Mission 08 §6.3: kept even with nothing paired or connected; the
        // send list says what's needed ("Pair a computer to send these")
        takePaths(payload.paths)
      }
    })
    return () => void off.then((f) => f())
  }, [patchUi, takePaths])

  return (
    <PortalContext value={{ world, dispatch, live }}>
      <MotionConfig reducedMotion={ui.dev.reducedMotion ? 'always' : 'user'}>{children}</MotionConfig>
    </PortalContext>
  )
}
