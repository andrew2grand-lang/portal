import { useCallback, useEffect, useInsertionEffect, useMemo, useRef, useState } from 'react'
import type { ReactNode } from 'react'
import { animate, MotionConfig } from 'motion/react'
import { listen } from '@tauri-apps/api/event'
import { getCurrentWebview } from '@tauri-apps/api/webview'
import { open } from '@tauri-apps/plugin-dialog'
import { openUrl, revealItemInDir } from '@tauri-apps/plugin-opener'
import { disable, enable, isEnabled } from '@tauri-apps/plugin-autostart'
import { cloudNumbers, PortalContext } from '../engine/context'
import { loadDev, saveDev } from '../engine/devPrefs'
import { themeFor, useThemeEffect } from '../engine/theme'
import { windowShows } from '../engine/showing'
import { resetTips, skipTips } from '../engine/tips'
import { fileName, keeps, opensWith } from '../engine/report'
import type { Action, Panel, QueuedItem, ReportState } from '../engine/types'
import { shortcutLabel } from '../engine/shortcut'
import { etaWords } from '../engine/format'
import { isImageName } from '../engine/fileKinds'
import type { DeviceId, TransferId } from '../engine/ids'
import { answerNote, askedStill, busyNote, closeKind, closeNote, onScreen, putNote } from '../engine/notes'
import type { Asking } from '../engine/notes'
import { NOT_THIS_TIME, aboutKind, arrivedNote, filesNote, foldersNotAdded, keptBeside, notAdded, notSent, nothingTicked, privateNote, refused, saidNote, sentWords, startNote } from '../engine/noteWords'
import type { NoteWords } from '../engine/noteWords'
import { askedNow, looksForComputers, receivedIds, screenName, sending, targets } from '../engine/views'
import { fileMade, fileSent, fileStands, forgetChanges, itemsAre, wouldBeLost, writing } from '../engine/shelfNote'
import { hostSide } from '../platform'
import { readyLayout } from '../brand'
import { LINKS, reportForm } from '../links'
import { core, EVENT, OPEN_EVENT, SHOWING_EVENT, STAGED_EVENT, UPDATE_EVENT } from './bridge'
import type { CoreDoes, CoreEvent, CorePlaceToOpen, CoreSnapshot, CoreTransfer, CoreUpdate } from './bridge'
import { appendLog, buildWorld, defaultUi, earlierOf, historyEntry, keepItems, RECENT_AFTER_KEY, RECENT_HIDDEN_KEY, takeOffRecent } from './buildWorld'
import { errText, forPerson } from './errors'
import { fromCore } from './messages'
import type { CoreUi, LogRun } from './buildWorld'
import { OPENS, watchPresses, whileWorking } from './working'
import { moments, told } from './moment'
import type { Shown } from './moment'
import { FINISHING, glideFor, newNumbers } from './numbers'
import type { Amounts, Numbers } from './numbers'

const MAX_LOG = 300
/** Images previewed per drop or pick: the first this many (the rest keep the image icon) */
const PREVIEWS_AT_ONCE = 50

/** Where the app can send the window */
const PLACES: Record<CorePlaceToOpen, { panel: Panel | null; topic?: string }> = {
  send: { panel: null },
  clipboard: { panel: 'clipboard' },
  shelf: { panel: 'shelf' },
  devices: { panel: 'settings', topic: 'devices' },
}

/** Good news that waits behind another note is news for this long (ms) */
const SAID_FOR = 6000
/** After "Copied", where there's room for it */
const PASTE_IT = 'Paste it anywhere.'
const KEPT_OUT = 'Clipboard history leaves it out.'

function systemTheme(): 'light' | 'dark' {
  return window.matchMedia?.('(prefers-color-scheme: dark)').matches ? 'dark' : 'light'
}

/** "2026-12-24 07.15.00", this computer's time: in the name of a file that's made here */
function timeInName(d = new Date()): string {
  const p2 = (n: number) => String(n).padStart(2, '0')
  return `${d.getFullYear()}-${p2(d.getMonth() + 1)}-${p2(d.getDate())} ${p2(d.getHours())}.${p2(d.getMinutes())}.${p2(d.getSeconds())}`
}

/** Brings a transfer's numbers to where they are now, each in its time (`glideFor`).
    `sent`: where each was sent last. News in the middle of its way that says the same
    doesn't start it again. */
function goTo(l: Numbers, now: Amounts, still: boolean, sent: Map<Numbers, Amounts>) {
  const last = sent.get(l)
  const was = { bytes: l.bytes.get(), total: last?.total ?? 0, to: last?.bytes }
  // (a snapshot in the middle of the way knows no newer number: it says where the bar is now)
  sent.set(l, { ...now, bytes: last && now.bytes === was.bytes ? last.bytes : now.bytes })
  const takes = glideFor(was, now, still)
  if (takes.bytes) void animate(l.bytes, now.bytes, { duration: takes.bytes, ease: [0.25, 0.1, 0.25, 1] })
  else if (takes.bytes === 0 && now.bytes !== was.bytes) l.bytes.jump(now.bytes)
  if (now.total === was.total) return
  if (takes.total) void animate(l.total, now.total, { duration: takes.total, ease: [0.4, 0, 0.2, 1] })
  else l.total.jump(now.total)
}

/** The real app: the world comes from the Rust core; actions become commands. */
/** `small`: the little window that asks about files. It has the same news, and does nothing else for the app: files
    that are handed over, a drop, what's on screen and whether anybody looks for computers are the big one's. */
export function CoreProvider({ children, small = false }: { children: ReactNode; small?: boolean }) {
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
  /** Where the numbers of each were sent last */
  const sent = useRef(new Map<Numbers, Amounts>())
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
  /** What failed or needs a decision: a note over the foot, until it's dealt with (Mission 11 §7.2) */
  const noteIds = useRef(0)
  /** What the core has waiting for an answer, by its last news */
  const asksNow = useRef<Asking>({ wants_to_send: false, wants_to_pair: false, pairing_locked: false, transfer: false, sent: false, stopped: false })
  const note = useCallback((words: NoteWords, news = false) => {
    const id = ++noteIds.current
    // (what it's about may be there already, and no news comes of it before it's over: a "Send again" that
    // was refused changes nothing in the core)
    setUi((u) => ({ ...u, notes: askedStill(putNote(u.notes, { ...words, id }, news), asksNow.current) }))
  }, [])
  /** Good news, in the same place (Mission 12, item 33). What came of a press shows at once. `news`, which came by
      itself, waits its turn; but told late it's news no more: it goes unsaid when its time is over */
  const saidTimer = useRef(0)
  const say = useCallback((text: string, more?: string, news = false) => {
    note(saidNote({ text, more }), news)
    window.clearTimeout(saidTimer.current)
    if (news) saidTimer.current = window.setTimeout(() => setUi((u) => (u.notes[0]?.kind === 'said' ? u : { ...u, notes: closeKind(u.notes, 'said') })), SAID_FOR)
  }, [note])
  /** A line in Details with the technical reason, which is said nowhere else; and in the console (in beta.1
      Settings failed only there) */
  const log = useCallback((text: string, what: string, e: unknown) => {
    console.error(what, e)
    setLogs((l) => appendLog(l, { atMs: Date.now(), tag: 'error', text, detail: `${what}: ${errText(e)}`, tone: 'err' }, MAX_LOG))
  }, [])
  /** Something didn't work: the note says it, with a key that helps (engine/noteWords.ts) */
  const fail = useCallback((words: NoteWords, what: string, e: unknown) => {
    note(words)
    log(words.title.words, what, e)
  }, [note, log])
  // Snapshot + history first, then live events
  useEffect(() => {
    let alive = true
    const phases = new Map<string, CoreTransfer['phase']>()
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
        const was = phases.get(t.id)
        const first = earlierOf(t)?.bytes ?? 0
        before.set(t.id, first)
        // While it runs, its bytes come with its progress; a new one, and one that's held
        // up or goes on again, shows what the core says is there (its time left holds: §3.5)
        const says = was === undefined || t.phase === 'paused' || (was !== 'running' && t.phase === 'running')
        const over = t.phase === 'done' && was !== 'done'
        const bytes = over ? first + t.totalBytes : says ? first + t.bytes : l.bytes.get()
        goTo(l, { bytes, total: first + t.totalBytes }, reducedRef.current || (over && was === undefined), sent.current)
        if (says) l.rate.set(0)
        // What comes from the cloud first has numbers of its own: the send begins at 0 (Mission 12 §36)
        if (t.fromCloud) goTo(live(cloudNumbers(t.id)), t.fromCloud, reducedRef.current, sent.current)
        // Done before (or without) a last progress report: nothing is left to wait for
        if (over) l.says(FINISHING)
        phases.set(t.id, t.phase)
      }
      for (const [id, l] of [...lives.current]) {
        if (!value.transfers.some((t) => t.id === id || cloudNumbers(t.id) === id)) {
          lives.current.delete(id)
          sent.current.delete(l)
          phases.delete(id)
          before.delete(id)
        }
      }
      // A clipboard that just arrived from another computer is said briefly (Mission 05 §3.1). Not on the first
      // snapshot (that's history, not news), and not a copy made here: Recent has those too
      const seen = lastClip.current
      const came = seen === null ? undefined : value.clips.find((c) => c.id > seen && c.fromId !== value.me.id)
      if (came) say(`From ${came.from}, ready to paste`, undefined, true)
      lastClip.current = value.clips[0]?.id ?? seen ?? 0
      // What was typed into an item that another computer has removed goes into the Shelf's box; into one that it has
      // locked, under the lock
      if (!small) itemsAre(value.shelf)
      // A note that was too long for the Shelf goes from its box once it has arrived as a file
      const { asFile } = writing()
      if (asFile) {
        const has = (names: string[]) => names.includes(asFile.name)
        fileStands([
          ...value.transfers.filter((t) => t.direction === 'out' && has(t.items.map((i) => i.name))).map((t) => t.phase),
          ...value.next.filter((n) => has(n.names)).map(() => 'next'),
        ])
      }
      // A question that was answered elsewhere needs no note any more
      const asking = {
        wants_to_send: value.transfers.some((t) => t.direction === 'in' && t.phase === 'offered' && !t.accepting),
        wants_to_pair: !!value.pairing && !value.pairing.mine && value.pairing.step === 'asked',
        pairing_locked: value.me.pairingLocked,
        transfer: value.transfers.some((t) => !!t.asks),
        sent: value.transfers.some((t) => t.direction === 'out' && t.phase === 'done'),
        stopped: value.transfers.some((t) => !!t.asks || ['failed', 'cancelled', 'declined', 'blocked'].includes(t.phase)),
      }
      asksNow.current = asking
      setUi((u) => {
        const notes = askedStill(u.notes, asking)
        return notes === u.notes ? u : { ...u, notes }
      })
      // Keep the search clock steady across snapshots (it only moves on "Try again")
      const start = now - value.searchMs
      if (Math.abs(start - searchAnchor.current) > 1500) searchAnchor.current = start
      setSnap({ value, at: searchAnchor.current + value.searchMs })
    }
    let newsCame = false
    const unlisten = listen<CoreEvent>(EVENT, ({ payload }) => {
      if (!alive) return
      if (payload.type === 'told') {
        // The pop-up says that it's there: a window that's opened now shows that, and no bar (Mission 12, item 39)
        setShown((prev) => told(prev, payload.transfers, last?.transfers ?? [], Date.now()))
      } else if (payload.type === 'snapshot') {
        newsCame = true
        accept(payload)
      }
      else if (payload.type === 'log') setLogs((l) => appendLog(l, payload, MAX_LOG))
      else if (payload.type === 'progress') {
        // Nothing here draws the window again: it comes many times a second
        const l = live(payload.id)
        const first = before.get(payload.id) ?? 0
        goTo(l, { bytes: first + payload.bytes, total: first + payload.total }, reducedRef.current, sent.current)
        l.rate.set(payload.speed ?? 0)
        l.says(etaWords(payload.eta))
      } else if (payload.type === 'note') {
        const words = fromCore(payload.id, payload.message)
        // (how a transfer ended is on its own screen: seen there, it isn't said again on the next page)
        if ('note' in words) {
          if (words.note.kind !== 'stopped' || !onScreen(payload.message, latest.current)) note(words.note, true)
        } else if (!onScreen(payload.message, latest.current)) say(words.said.text, undefined, true)
      }
      // (a 'notice' was for the system's notifications: what the window has to say comes as a 'note')
    })
    const unlistenUpdate = listen<CoreUpdate>(UPDATE_EVENT, ({ payload }) => alive && patchUi({ update: payload }))
    /** Something of how things are couldn't be read: one note for all of it, and Details says which */
    const unread = (text: string, what: string) => (e: unknown) => {
      const id = ++noteIds.current
      const all = what === 'snapshot'
      setUi((u) => (!all && u.notes.some((n) => n.kind === 'start') ? u : { ...u, notes: putNote(u.notes, { ...startNote(all), id }) }))
      log(text, what, e)
    }
    core.updateStatus().then((u) => alive && u && patchUi({ update: u }), unread('Couldn’t read the update state', 'updateStatus'))
    core.shortcut().then((k) => alive && patchUi({ shortcut: k }), unread('Couldn’t read the clipboard shortcut', 'shortcut'))
    // (news that came before it is newer)
    core.snapshot().then((s) => alive && !newsCame && accept(s), unread('Couldn’t read how things are', 'snapshot'))
    core.logs().then(
      (history) => alive && setLogs((cur) => [...history.reduce((runs: LogRun[], l) => appendLog(runs, l, MAX_LOG), []), ...cur].slice(-MAX_LOG)),
      unread('Couldn’t read what happened so far', 'logs'),
    )
    // Only a build made on GitHub's computers has a login item to read (CLAUDE.md, "This Mac")
    core.loginItemAvailable().then(
      (ok) => {
        if (!alive) return
        patchUi({ openAtLoginAvailable: ok })
        if (ok) core.loginItemOn().then((on) => on ?? isEnabled()).then((v) => alive && patchUi({ openAtLogin: v }), unread('Couldn’t read Open at login', 'openAtLogin'))
      },
      unread('Couldn’t read Open at login', 'openAtLogin'),
    )
    return () => {
      alive = false
      void unlisten.then((f) => f())
      void unlistenUpdate.then((f) => f())
    }
  }, [patchUi, say, note, log, live, small])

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
  // (before the layout effects of what's on the screen, which may ask for something at once)
  useInsertionEffect(() => {
    latest.current = world
  })
  /** What was sent, in the core's words: good news, or not everywhere */
  const answered = useCallback((answer: string) => {
    const words = sentWords(answer, latest.current)
    if ('note' in words) note(words.note)
    else say(words.said.text, words.said.more)
  }, [note, say])

  useEffect(() => watchPresses(), [])

  const looking = looksForComputers(world)
  useEffect(() => {
    if (!small) core.looking(looking).catch((e: unknown) => console.error('looking', e))
  }, [looking, small])

  const screen = screenName(world)
  useEffect(() => {
    if (!small) core.screen(screen).catch((e: unknown) => console.error('screen', e))
  }, [screen, small])

  /** Sends the paths to the chosen devices: one transfer each. Which didn't get them, and why, is a note;
      true if any did. `only`: to these (the ones that didn't take them before); `listed`: they're on the
      list, which is still there as long as none has started */
  const sendPaths = useCallback(
    (paths: string[], { only, listed = false }: { only?: DeviceId[]; listed?: boolean } = {}) => {
      // Ticked and connected; for a busy one they go with what's on its way, or after it (the core decides)
      const { to: ready, busy, away } = targets(latest.current)
      const to = only ?? [...ready, ...busy].map((p) => p.id)
      if (paths.length === 0) return Promise.resolve(false)
      if (!to.length) {
        note(away.length ? notSent(away.map((p) => ({ id: p.id, why: `${p.name} isn’t connected right now.` })), paths, listed, latest.current) : nothingTicked)
        return Promise.resolve(false)
      }
      // The core decides whether sending is allowed (pairing, Files from, busy)
      return core.send(to, paths).then(
        (results) => {
          const not = results.filter((r) => r.error)
          const started = not.length < results.length
          if (not.length) fail(notSent(not.map((r) => ({ id: r.peerId, why: forPerson(r.error) })), paths, listed && !started, latest.current), 'send', not.map((r) => r.error).join(' '))
          return started
        },
        (e: unknown) => {
          fail(notSent(to.map((id) => ({ id, why: forPerson(e) })), paths, listed, latest.current), 'send', e)
          return false
        },
      )
    },
    [note, fail],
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
              ? { ...q, name: d.name, kind: d.folder ? 'folder' : 'file', bytes: d.bytes, count: d.folder ? d.files : undefined, cloud: d.cloud }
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
      (e: unknown) => {
        // Off the list again: there it would be counted for ever, and hold up the rest
        setUi((u) => ({ ...u, queue: u.queue.filter((q) => !place.has(q.path)) }))
        fail(refused({ type: 'addPaths', paths: fresh }, forPerson(e), latest.current, hostSide), 'describe', e)
      },
    )
  }, [fail])

  /** Files somebody dropped, picked, or handed over from Finder, Explorer or the menu bar.
      While a send is under way they join it at once, no list and no other Send
      (Mission 11 §3.2); else they're collected in the list. */
  const takePaths = useCallback((paths: string[]) => {
    if (!sending(latest.current)) return queuePaths(paths)
    void sendPaths([...new Set(paths)])
  }, [queuePaths, sendPaths])

  /** Files from Finder's Services, Explorer's menu or a drop on the Dock icon. They're handed over once: what
      was taken is always used */
  const takeStaged = useCallback(
    () =>
      core.takeStaged().then(
        (paths) => {
          if (!paths.length) return
          // The device panel opens the chooser if there's a choice of where
          patchUi({ panel: null, back: undefined, chooseAt: Date.now() })
          takePaths(paths)
        },
        (e: unknown) => fail(refused({ type: 'takeStaged' }, forPerson(e), latest.current, hostSide), 'takeStaged', e),
      ),
    [patchUi, takePaths, fail],
  )

  // What's under Ready to send outlives this page (Mission 12, item 32): when it's loaded or made anew, after what
  // draws it had ended, the list is there again. (null: what was there before isn't known yet)
  const readyPaths = useRef<string[] | null>(null)
  const { queue } = ui
  useEffect(() => {
    const now = queue.map((q) => q.path)
    const known = readyPaths.current
    if (small || !known || (known.length === now.length && known.every((p, i) => p === now[i]))) return
    readyPaths.current = now
    core.keepReady(now).catch((e: unknown) => log('Couldn’t note what’s ready to send', 'keepReady', e))
  }, [queue, small, log])

  const sendingQueue = useRef(false)
  /** The dispatcher itself, for a note's key that does something of the window's own */
  const again = useRef<(a: Action) => void>(() => {})
  const dispatch = useCallback(
    (a: Action) => {
      const report = (e: unknown) => fail(refused(a, forPerson(e), latest.current, hostSide), a.type, e)
      // Whatever a note said about the same thing is over: this is another go at it
      const about = aboutKind(a)
      if (about) setUi((u) => ({ ...u, notes: closeKind(u.notes, about) }))
      switch (a.type) {
        case 'noteKey': {
          const n = latest.current.notes.find((x) => x.id === a.id)
          const does = n?.keys[a.key]?.does
          if (!n || !does || n.busy) return
          const close = () => setUi((u) => ({ ...u, notes: closeNote(u.notes, n.id) }))
          const asked =
            does.type === 'core' ? core.notePress(n.core ?? 0, does.does as CoreDoes) : does.type === 'sendPrivate' ? core.sendPrivate(does.count) : does.type === 'clipToShelf' ? core.clipToShelf(does.count) : null
          if (!asked) {
            close()
            return again.current(does as Action)
          }
          setUi((u) => ({ ...u, notes: busyNote(u.notes, n.id) }))
          asked.then(
            (answer) => {
              close()
              if (does.type === 'clipToShelf') say(does.count === null ? 'Kept on the Shelf' : 'Kept on the Shelf, private')
              else if (typeof answer === 'string') answered(answer)
            },
            // No: why is said in the note itself, and what can still be pressed stays
            (e: unknown) => {
              const why = forPerson(e)
              if (!why) log(n.title.words, does.type, e)
              setUi((u) => ({ ...u, notes: answerNote(u.notes, n, a.key, why ?? NOT_THIS_TIME) }))
            },
          )
          return
        }
        case 'noteClose':
          setUi((u) => ({ ...u, notes: closeNote(u.notes, a.id) }))
          return
        case 'startAgain':
          // A private note on the Shelf is only in this page's memory: it's shown, and the note with the key stays
          if (wouldBeLost()) {
            patchUi({ panel: 'shelf', connect: { busy: false } })
            say('A note on the Shelf isn’t kept yet')
            return
          }
          window.location.reload()
          return
        case 'setMode':
          patchUi({ mode: a.mode })
          return
        case 'setTarget':
          patchUi({ target: a.ids })
          void core.saveSettings({ sendTo: a.ids }).catch(report)
          return
        case 'openPanel':
          patchUi({ panel: a.panel, back: undefined, helpTopic: a.topic, topicAt: a.topic ? performance.now() : undefined, connect: { busy: false } })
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
              // Cancelled, and somewhere else by now: the answer doesn't take the screen
              const there = latest.current.panel === 'connect'
              if (found.paired) {
                // Nothing to pair: say so, so nobody wonders whether pairing was lost
                patchUi({ ...(there && { panel: null }), connect: { busy: false } })
                say(`${found.name} is already paired`, `It’s at ${host}.`)
              } else {
                // With other devices paired, the list of nearby computers has its Pair key
                const others = latest.current.peers.some((p) => p.paired)
                patchUi({ ...(there && { panel: others ? 'add' : null }), connect: { busy: false } })
              }
            },
            // (said at the field: it's about what was typed)
            (e: unknown) => patchUi({ connect: { busy: false, error: forPerson(e) ?? 'That didn’t work this time. Check the address, and try again.' } }),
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
              say(`Ignored ${who?.name ?? 'the request'}`, 'Nothing was paired.')
            } else if (a.action === 'allowAgain') {
              say('Pairing is allowed again')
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
          void whileWorking(open({ directory: true, multiple: false, defaultPath: latest.current.settings.receiveDir || undefined }), OPENS)
            .then((dir) => (typeof dir === 'string' ? core.receiveInto(dir, a.id ?? null) : undefined))
            .catch(report)
          return
        case 'setOpenAtLogin':
          // Never asks the system for a login item unless this build can have one (the switch is
          // greyed out otherwise; CLAUDE.md, "This Mac")
          if (latest.current.settings.openAtLoginAvailable) {
            void (a.value ? enable() : disable())
              .then(() => core.loginItemOn())
              .then((on) => on ?? isEnabled())
              .then((v) => patchUi({ openAtLogin: v }))
              .catch(report)
          }
          return
        // Mission 10 §2: no tour. The welcome ends with Get started or Skip; only
        // "seen" is stored. Pairing is the normal pairing screen: with nothing
        // paired the window shows it by itself.
        case 'endWelcome':
          if (a.skip) skipTips()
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
          // Windows lets people mark folders among files, and its dialog then hands over the files alone,
          // without a word: so it's asked in the core, for everything that's marked (Mission 12, item 31)
          if (hostSide === 'win' && !a.folders) {
            core
              .pick()
              .then(async (picked) => {
                if (!picked) return
                const paths = await core.takeStaged()
                if (paths.length) takePaths(paths)
                if (picked.folders !== 0) note(foldersNotAdded(picked.folders))
                else if (picked.leftOut) note(notAdded(picked.leftOut))
              })
              .catch(report)
            return
          }
          void whileWorking(open({ multiple: true, directory: !!a.folders }), OPENS)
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
          // (the list stays until the core has answered: a second press before that would send it all twice)
          if (sendingQueue.current) return
          sendingQueue.current = true
          const paths = latest.current.queue.filter((q) => !q.unusable).map((q) => q.path)
          // One transfer per chosen device; the list empties once any has
          // started, with what can't be sent (already said to be left out)
          const gone = new Set(paths)
          void sendPaths(paths, { listed: true })
            .then((ok) => ok && setUi((u) => ({ ...u, queue: u.queue.filter((q) => !gone.has(q.path) && !q.unusable) })))
            .finally(() => (sendingQueue.current = false))
          return
        }
        case 'addPaths':
          takePaths(a.paths)
          return
        case 'takeStaged':
          void takeStaged()
          return
        case 'openReceived':
          void core.openReceived().catch(report)
          return
        case 'openFile':
          void core.openFile(a.path).catch(report)
          return
        case 'reveal':
          if (a.path) void whileWorking(revealItemInDir(a.path), OPENS).catch(report)
          return
        case 'openUrl':
          void whileWorking(openUrl(a.url), OPENS).catch(report)
          return
        case 'checkUpdates':
          void core.checkUpdates().catch(report)
          return
        case 'sendClipboard':
          core.sendClipboard(a.ids).then((sent) => {
            if (sent.private) note(privateNote(sent.private.app, sent.private.count, sent.private.guessed))
            else if (sent.files.length) note(filesNote(sent.said, sent.files, latest.current))
            else answered(sent.said)
          }, report)
          return
        case 'sendText':
          core.sendText(a.ids, a.text, a.private ?? false).then(answered, report)
          return
        case 'sendPaths':
          void sendPaths(a.paths, { only: a.to })
          return
        case 'copyTechnicalLog':
          core.copyTechnicalLog().then(() => say('Technical log copied', 'Paste it into a message for support.'), report)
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
          // Closed meanwhile (or another one opened): then a note says how it went
          const done = (p: Partial<ReportState>, elsewhere: () => void) => {
            if (!latest.current.report?.saving) elsewhere()
            setUi((u) => ({ ...u, ...(p.path ? { reportKept: null } : {}), report: u.report?.saving ? { ...u.report, ...p, saving: false } : u.report }))
          }
          core.saveReport(a.what, latest.current.report.hide, a.log, -new Date().getTimezoneOffset()).then(
            (path) => {
              done({ path }, () => say(`“${fileName(path)}” is in Downloads`))
              const form = reportForm()
              if (form) void openUrl(form).catch(report)
            },
            (e) => {
              const words = refused(a, forPerson(e), latest.current, hostSide)
              log(words.title.words, a.type, e)
              done({ error: `${words.title.words}. ${words.line}` }, () => note(words))
            },
          )
          return
        }
        case 'showReport': {
          const path = latest.current.report?.path
          patchUi({ report: undefined })
          if (path) void revealItemInDir(path).catch((e) => fail(refused({ type: 'reveal', path }, forPerson(e), latest.current, hostSide), 'reveal', e))
          return
        }
        case 'saveTechnicalLog':
          core.saveTechnicalLog().then(
            (path) => revealItemInDir(path).catch(() => say('The technical log is in Downloads')),
            report,
          )
          return
        case 'copyClip': {
          const priv = latest.current.clipboard?.items.some((c) => c.id === a.id && c.private)
          core.copyClip(a.id).then(() => say('Copied', priv ? KEPT_OUT : PASTE_IT), report)
          return
        }
        case 'clipRead':
          core.clipRead(a.id).then(a.answered, report)
          return
        case 'clearClips':
          core.clearClips().then(() => say('Recent is cleared', 'Your clipboard is as it was.'), report)
          return
        case 'removeClip':
          void core.removeClip(a.id).catch(report)
          return
        // The Shelf (Mission 05 §3.2); its messages share the clipboard's line
        case 'shelfAdd':
          core.shelfAdd(a.name, a.text, a.private).then(
            () => {
              a.answered?.(true)
              say(a.private ? 'Kept on the Shelf, private' : 'Kept on the Shelf')
            },
            (e: unknown) => {
              a.answered?.(false)
              report(e)
            },
          )
          return
        case 'shelfEdit':
          core.shelfEdit(a.id, null, a.text, a.private, a.seen).then(
            (what) => {
              a.answered?.(what)
              if (what === 'saved') say('Saved on the Shelf')
              else if (what === 'beside') note(keptBeside)
              // (gone: its page says so)
            },
            (e: unknown) => {
              a.answered?.(null)
              report(e)
            },
          )
          return
        case 'shelfRead':
          core.shelfReveal(a.id).then((text) => (text === null ? report('That item isn’t on the Shelf any more.') : a.answered(text)), report)
          return
        // Mission 10 §5: no "Removed · Undo" row (it made the list jump); the Shelf's × is a
        // double press, Clear Shelf asks first
        case 'shelfRemove':
          forgetChanges(a.ids)
          void core.shelfRemove(a.ids).catch(report)
          return
        case 'shelfCopy': {
          const priv = latest.current.shelf.some((i) => i.id === a.id && i.private)
          core.shelfCopy(a.id).then(() => say('Copied', priv ? KEPT_OUT : PASTE_IT), report)
          return
        }
        case 'copyPrivate':
          core.copyText(a.text, true).then(() => {
            a.answered?.()
            say('Copied', KEPT_OUT)
          }, report)
          return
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
          core.copyText(LINKS.download, false).then(() => say('Download link copied', 'Paste it in a message to the other computer.'), report)
          return
        case 'shelfPutReceived': {
          const priv = latest.current.clipboard?.items.some((c) => c.id === a.id && c.private)
          core.shelfPutReceived(a.id).then(() => say(priv ? 'Kept on the Shelf, private' : 'Kept on the Shelf'), report)
          return
        }
        case 'saveClipImage':
          core.saveClipImage(a.id, `Clipboard image ${timeInName()}`).then((path) => {
            say('The picture is with your received files')
            void revealItemInDir(path).catch(() => {}) // (it's there; the folder just didn't open)
          }, report)
          return
        case 'sendNoteAsFile':
          core
            .textFile(`Note ${timeInName()}`, a.text)
            .then(async (path) => {
              // (known by its name from now on: also when it goes only after a "Try again")
              fileMade(path.split(/[\\/]/).pop() ?? path, a.text, a.what)
              if (await sendPaths([path])) fileSent()
            })
            .catch(report)
            .finally(() => a.answered?.())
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
          void core.restartToUpdate(!!a.anyway).catch(report)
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
            (e: unknown) => patchUi({ fix: { busy: false, ok: false, text: forPerson(e) ?? 'The firewall’s rule wasn’t changed. Try again.' } }),
          )
          return
        case 'sendAgain':
          core.sendAgain(a.id).catch(report)
          return
        case 'cancel':
          void core.cancel(a.id).catch(report)
          return
        case 'historySendAgain':
          core.historySendAgain(a.id).then(() => patchUi({ panel: null }), report)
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
            (e: unknown) => patchUi({ copied: { id: a.id, at: Date.now(), fresh: false, said: forPerson(e) ?? 'It wasn’t copied. Another app may be using the clipboard.' } }),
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
          return
        }
        case 'preview': {
          // Asked once per file ('' while it's being made, or if it can't be)
          if (latest.current.previews?.[a.path] !== undefined) return
          setUi((u) => ({ ...u, previews: { ...u.previews, [a.path]: '' } }))
          core.preview(a.path).then(
            // (the last forty of them: each is a picture in memory)
            (url) => url && setUi((u) => ({ ...u, previews: Object.fromEntries(Object.entries({ ...u.previews, [a.path]: url }).slice(-40)) })),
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
        case 'tryNow':
          void core.tryNow(a.id).catch(report)
          return
        case 'continue':
          void core.continueTransfer(a.id).catch(report)
          return
        case 'sendTheRest':
          void core.sendTheRest(a.id).catch(report)
          return
        case 'takeOff':
          void core.takeOff(a.id, a.ids).catch(report)
          return
        case 'unqueueNext':
          void core.unqueueNext(a.id).catch(report)
          return
        case 'showReceived':
          // (nothing is said about it any more: it's there)
          setUi((u) => ({ ...u, panel: null, back: u.panel ?? u.back ?? 'send', asked: askedNow(latest.current), notes: closeKind(u.notes, 'arrived') }))
          return
        case 'sayArrived': {
          const session = latest.current.sessions.find((s) => s.id === a.id)
          if (session) note(arrivedNote(session, latest.current), true)
          return
        }
        case 'dismiss': {
          if (a.asked) core.saveSettings({ placeAsked: true }).catch(report)
          void core.dismiss(a.id).catch(report)
          setUi((u) => ({ ...u, notes: closeKind(u.notes, 'arrived') }))
          // It came over a page, or over a transfer: back there, as it was (with the last of them)
          const { back } = latest.current
          if (!back || receivedIds(latest.current).some((id) => id !== a.id)) return
          patchUi({ panel: back === 'send' ? null : back, back: undefined })
          if (back === 'history') core.history().then((list) => patchUi({ history: list.map(historyEntry) }), report)
          return
        }
        case 'dev':
          setUi((u) => {
            const dev = { ...u.dev, ...a.patch }
            saveDev(dev)
            return { ...u, dev }
          })
          return
      }
    },
    [patchUi, sendPaths, takePaths, takeStaged, note, say, log, answered, fail],
  )
  useEffect(() => {
    again.current = dispatch
  }, [dispatch])

  // "Send with Ithmo" (Finder's Services, Explorer's context menu) and drops
  // on the Dock icon: the shell stages paths and says so; they join the send
  // that's under way, else the send list for the current target, and with a
  // choice of where, the chooser opens (Mission 07 §4.4.3). A new send never
  // starts before Send is pressed.
  useEffect(() => {
    if (small) return
    const off = listen(STAGED_EVENT, () => void takeStaged())
    // (what was there before comes first, and then what's new)
    void core
      .ready()
      .then((before) => {
        readyPaths.current ??= before
        queuePaths(before)
      })
      .catch((e: unknown) => {
        readyPaths.current ??= []
        log('Couldn’t read what was ready to send', 'ready', e)
      })
      .then(takeStaged)
    return () => void off.then((f) => f())
  }, [takeStaged, queuePaths, log, small])

  // The pop-up over the desktop was pressed: the window goes to what it was about. (One that's there already
  // stays as it is, with what's being typed in it)
  useEffect(() => {
    const off = listen<CorePlaceToOpen>(OPEN_EVENT, ({ payload }) => {
      if (Object.hasOwn(PLACES, payload)) dispatch({ type: 'openPanel', ...PLACES[payload] })
    })
    return () => void off.then((f) => f())
  }, [dispatch])

  // Open at login can be switched off in Task Manager, too: while Settings is open its switch shows what Windows
  // does now, also when somebody comes back from there (Mission 12, item 45)
  const showsLogin = ui.panel === 'settings' && ui.openAtLoginAvailable
  useEffect(() => {
    if (!showsLogin) return
    const look = () => void core.loginItemOn().then((on) => on ?? isEnabled()).then((v) => patchUi({ openAtLogin: v }), () => {})
    look()
    window.addEventListener('focus', look)
    return () => window.removeEventListener('focus', look)
  }, [showsLogin, patchUi])

  // The window was closed or minimised: Windows' web view isn't told (engine/showing.ts)
  useEffect(() => {
    const off = listen<boolean>(SHOWING_EVENT, ({ payload }) => windowShows(payload))
    return () => void off.then((f) => f())
  }, [])

  // Native drag and drop: hover state for the drop zone; dropped paths join the send, or the send list
  useEffect(() => {
    if (small) return
    const off = getCurrentWebview().onDragDropEvent(({ payload }) => {
      // A picture of the problem, dropped on the report: that isn't for the other computer. It takes
      // text only, so nothing happens; unseen under the sheet the file would have joined the send
      if (latest.current.report && payload.type !== 'leave') return
      if (payload.type === 'enter' || payload.type === 'over') {
        if (!latest.current.dragOver) patchUi({ dragOver: true })
      } else if (payload.type === 'leave') {
        patchUi({ dragOver: false })
      } else if (payload.type === 'drop') {
        // (dropped on the Shelf or in Settings they'd join a send that nobody sees there)
        patchUi({ dragOver: false, panel: null, back: undefined })
        // Mission 08 §6.3: kept even with nothing paired or connected; the
        // send list says what's needed ("Pair a computer to send these")
        takePaths(payload.paths)
      }
    })
    return () => void off.then((f) => f())
  }, [patchUi, takePaths, small])

  return (
    <PortalContext value={{ world, dispatch, live }}>
      <MotionConfig reducedMotion={ui.dev.reducedMotion ? 'always' : 'user'}>{children}</MotionConfig>
    </PortalContext>
  )
}
