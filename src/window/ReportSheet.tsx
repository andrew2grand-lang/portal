/* "Report a problem" (Mission 11 §11.2, ref 09): one small sheet over whatever screen is
   there, so nobody is sent through three windows to say that something went wrong.
   What happened is filled in already where Ithmo knows it. The report is a text file in
   Downloads; the core writes it, with every name, address and file name hidden in the log. */
import { useEffect, useId, useRef, useState } from 'react'
import type { RefObject } from 'react'
import { CheckIcon, FolderOpenIcon, XIcon } from '@phosphor-icons/react'
import { AnimatePresence, motion } from 'motion/react'
import { Key } from '../components/Key/Key'
import { Switch } from '../components/Switch/Switch'
import { composing } from '../engine/composing'
import { usePortal } from '../engine/context'
import { fileName } from '../engine/report'
import type { ReportState, Side } from '../engine/types'
import { reportForm } from '../links'
import { APP_NAME } from '../platform'
import { useSide } from './WindowContext'
import { revealLabel } from './stage/where'
import s from './ReportSheet.module.css'

export function ReportSheet() {
  const { world, dispatch } = usePortal()
  const side = useSide()
  return (
    <AnimatePresence>
      {world.report && (
        <motion.div key="report" className={s.over} initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }} transition={{ duration: 0.14 }}>
          <ReportCard
            side={side}
            form={reportForm()}
            report={world.report}
            onClose={(words) => dispatch({ type: 'closeReport', words })}
            onSave={(what, log) => dispatch({ type: 'saveReport', what, log })}
            onShow={() => dispatch({ type: 'showReport' })}
          />
        </motion.div>
      )}
    </AnimatePresence>
  )
}

interface CardProps {
  side: Side
  /** The page a finished report goes to, once there is one (src/links.ts) */
  form: string | null
  report: ReportState
  /** With what's in the box: it's there again the next time, until a report is saved */
  onClose: (words: string) => void
  onSave: (what: string, log: boolean) => void
  onShow: () => void
}

/** What the core takes of what's written (`MOST_WORDS`) */
const MOST = 4000

export function ReportCard({ side, form, report, onClose, onSave, onShow }: CardProps) {
  const id = useId()
  const sheet = useRef<HTMLDivElement>(null)
  const [what, setWhat] = useState(report.words)
  const [log, setLog] = useState(true)
  const saved = report.path
  const close = () => onClose(what)
  useKeysInside(sheet, close)
  // It opens ready to write, after what's there already. Once it's saved, the other
  // sheet is a new one to a screen reader, which then reads out what it says.
  useEffect(() => {
    const box = sheet.current?.querySelector('textarea')
    if (box) {
      box.focus()
      box.setSelectionRange(box.value.length, box.value.length)
    } else sheet.current?.focus()
  }, [saved])
  const save = () => onSave(what.trim(), log)
  const parts = { ref: sheet, className: s.sheet, 'data-sheet': 'report', role: 'dialog', 'aria-modal': true, tabIndex: -1, 'aria-labelledby': `${id}-t` } as const

  return (
    // A click beside it closes it, but not while somebody is writing
    <div className={s.scrim} onMouseDown={(e) => e.target === e.currentTarget && (saved || what === report.words) && close()}>
      {saved ? (
        <div key="saved" {...parts} data-saved="" aria-describedby={`${id}-d`}>
          <span className={s.tick} aria-hidden>
            <CheckIcon weight="bold" />
          </span>
          <h2 id={`${id}-t`} className={s.title}>
            Report saved
          </h2>
          <p id={`${id}-d`} className={s.where}>
            “{fileName(saved)}” is in Downloads. {form ? 'Add it to the page that just opened.' : `Send it to whoever gave you ${APP_NAME}.`}
          </p>
          <div className={s.keys}>
            <Key onClick={close}>Done</Key>
            <Key variant="ink" lit icon={<FolderOpenIcon />} onClick={onShow}>
              {revealLabel[side]}
            </Key>
          </div>
        </div>
      ) : (
        <div key="write" {...parts}>
          <div className={s.head}>
            <h2 id={`${id}-t`} className={s.title}>
              Report a problem
            </h2>
            <Key size="sm" icon={<XIcon />} aria-label="Close" title="Close" onClick={close} />
          </div>
          <div className={s.ask}>
            <label className={s.label} htmlFor={`${id}-what`}>
              What happened?
            </label>
            <textarea
              id={`${id}-what`}
              className={s.what}
              rows={3}
              maxLength={MOST}
              readOnly={report.saving}
              value={what}
              onChange={(e) => setWhat(e.target.value)}
              onKeyDown={(e) => {
                // Return is a new line; with ⌘ or Ctrl it saves, as on the Shelf
                if (e.key !== 'Enter' || !(e.metaKey || e.ctrlKey)) return
                e.preventDefault()
                save()
              }}
            />
            {what.length >= MOST && <p className={s.label}>That’s as much as fits.</p>}
          </div>
          <Switch checked={log} onChange={setLog} sub="Names, addresses and file names are hidden.">
            Add the technical log
          </Switch>
          {report.error && (
            <p className={s.error} role="alert">
              {report.error}
            </p>
          )}
          <div className={s.keys}>
            <Key onClick={close}>Cancel</Key>
            {/* (not greyed out while it saves: the keyboard would lose its place) */}
            <Key variant="ink" lit aria-busy={report.saving || undefined} onClick={save}>
              {report.saving ? 'Saving…' : form ? 'Send report' : 'Save report'}
            </Key>
          </div>
        </div>
      )}
    </div>
  )
}

/** The keyboard stays in the sheet while it's open: Tab goes round in it, Esc closes it and
    nothing under it. Afterwards it's back at what opened it. A screen reader can't get to what's
    behind it either; on Windows the window's own −, □ and × aren't behind it (AppWindow). */
function useKeysInside(sheet: RefObject<HTMLDivElement | null>, onClose: () => void) {
  useEffect(() => {
    // (first of all: what's out of reach loses the focus)
    const before = document.activeElement
    const over = sheet.current?.closest(`.${s.over}`)
    const body = over?.parentElement
    const bar = over?.closest('section')?.querySelector('header')
    // (remembered: when it closes the sheet is out of the page before this is undone)
    const shut = new Set<Element>()
    const close = () => {
      for (const e of [...(body?.children ?? []), ...(bar?.children ?? [])]) {
        if (e === over || e.querySelector('[data-close]')) continue
        e.toggleAttribute('inert', true)
        shut.add(e)
      }
    }
    close()
    // (a transfer can bring another screen under it)
    const more = new MutationObserver(close)
    for (const e of [body, bar]) if (e) more.observe(e, { childList: true })
    return () => {
      more.disconnect()
      shut.forEach((e) => e.toggleAttribute('inert', false))
      if (before instanceof HTMLElement && before.isConnected) before.focus({ preventScroll: true })
    }
  }, [sheet])
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (composing(e) || (e.key !== 'Escape' && e.key !== 'Tab')) return
      e.preventDefault()
      e.stopPropagation()
      if (e.key === 'Escape') return onClose()
      const all = [...(sheet.current?.querySelectorAll<HTMLElement>('button, textarea, input') ?? [])]
      const at = all.indexOf(document.activeElement as HTMLElement)
      all[(at + (e.shiftKey ? (at < 0 ? 0 : -1) : 1) + all.length) % all.length]?.focus()
    }
    window.addEventListener('keydown', onKey, true)
    return () => window.removeEventListener('keydown', onKey, true)
  }, [sheet, onClose])
}
