import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import { AnimatePresence, motion } from 'motion/react'
import { CaretDownIcon, CheckCircleIcon, LifebuoyIcon, TerminalIcon } from '@phosphor-icons/react'
import { Switch } from '../components/Switch/Switch'
import { LOG_HOLDS } from './stage/Feedback'
import { Key } from '../components/Key/Key'
import { opensSheet } from '../components/Sheet/opensSheet'
import { useReducedMotionPref, usePortal } from '../engine/context'
import type { Said } from '../engine/types'
import { Actions, Head, Pane } from './stage/parts'
import { only, useRoom } from './stage/useRoom'
import st from './stage/Stage.module.css'
import s from './Details.module.css'

/** Where Details remembers whether to show the technical part */
const TECH_KEY = 'ithmo.details.technical'

/** The bottom of the window: Details, History, and good news for a few seconds, on one line (Mission 11 §7.2). What
    failed or needs a decision is a note over this row (WindowNote.tsx). The row keeps its height, so nothing here ever
    moves anything. */
export function Foot() {
  const { world, dispatch } = usePortal()
  const reduced = useReducedMotionPref()
  const open = world.panel === 'details'
  const { said } = world
  return (
    <div className={s.foot} data-foot="">
      <button
        type="button"
        className={s.toggle}
        aria-pressed={open}
        onClick={() => dispatch({ type: 'openPanel', panel: open ? null : 'details' })}
      >
        <TerminalIcon className={s.toggleIcon} weight="bold" aria-hidden />
        <span className={s.toggleLabel}>Details</span>
      </button>
      {/* History, always one click away (Send's Recent may be gone): the
          app's link blue, so it reads as a link (the owner's round) */}
      <button
        type="button"
        className={s.historyLink}
        aria-pressed={world.panel === 'history'}
        onClick={() => dispatch({ type: 'openPanel', panel: world.panel === 'history' ? null : 'history' })}
      >
        History
      </button>
      <div className={s.message} role="status" aria-live="polite">
        <AnimatePresence initial={false}>
          {said && (
            <motion.div
              key={said.at}
              className={s.messageBox}
              initial={{ opacity: 0, y: reduced ? 0 : 3 }}
              animate={{ opacity: 1, y: 0 }}
              exit={{ opacity: 0 }}
              transition={{ duration: 0.25 }}
            >
              <GoodNews said={said} />
            </motion.div>
          )}
        </AnimatePresence>
      </div>
      <button
        type="button"
        className={s.caret}
        aria-hidden
        tabIndex={-1}
        data-open={open ? '' : undefined}
        onClick={() => dispatch({ type: 'openPanel', panel: open ? null : 'details' })}
      >
        <CaretDownIcon weight="bold" />
      </button>
    </div>
  )
}

const onOneLine = (el: HTMLElement) => el.scrollWidth <= el.clientWidth
/** "✓ Sent to Desk PC. Paste it there with ⌘V.": on one line, without its second half where there's no room for
    it. What doesn't fit even so (a long name in a small window) goes in a note */
function GoodNews({ said }: { said: Said }) {
  const { dispatch } = usePortal()
  const line = useRef<HTMLParagraphElement>(null)
  useRoom(line, ['long', 'short', 'none'], onOneLine, only)
  useLayoutEffect(() => {
    if (line.current?.dataset.room === 'none') dispatch({ type: 'saidInNote' })
  })
  return (
    <p ref={line} className={s.messageText} data-message={said.text}>
      <CheckCircleIcon weight="fill" className={s.messageIcon} aria-hidden />
      {said.text}
      {said.more && <span className={s.messageMore}>. {said.more}</span>}
    </p>
  )
}

/** Details, open: what happened, in plain words, newest last, like a calm
    progress story; the technical part follows each line, quieter. It takes
    the stage like the other panels, so opening it never squashes the window
    (Mission 04 §1.6). */
export function DetailsView() {
  const { world, dispatch } = usePortal()
  const list = useRef<HTMLOListElement>(null)
  // Follows new lines while you're at the end; stays put while you read back
  const atEnd = useRef(true)
  const lines = world.logs
  // The technical part under each line: for whoever wants it (remembered here)
  const [tech, setTech] = useState(() => {
    try {
      return localStorage.getItem(TECH_KEY) === '1'
    } catch {
      return false
    }
  })
  const showTech = (on: boolean) => {
    setTech(on)
    try {
      localStorage.setItem(TECH_KEY, on ? '1' : '0')
    } catch {
      // Not remembered: it still works for now
    }
  }

  useEffect(() => {
    const box = list.current?.closest<HTMLElement>(`.${st.paneBody}`)
    if (!box) return
    const onScroll = () => {
      atEnd.current = box.scrollHeight - box.scrollTop - box.clientHeight < 24
    }
    box.addEventListener('scroll', onScroll, { passive: true })
    return () => box.removeEventListener('scroll', onScroll)
  }, [])
  useEffect(() => {
    const box = list.current?.closest<HTMLElement>(`.${st.paneBody}`)
    if (box && atEnd.current) box.scrollTop = box.scrollHeight
  }, [lines.length])

  return (
    <Pane onClose={() => dispatch({ type: 'openPanel', panel: null })}>
      <Head
        title="Details"
        sub="What happened, newest last."
        aside={
          <span className={s.techSwitch}>
            <Switch checked={tech} onChange={showTech}>
              Technical details
            </Switch>
          </span>
        }
      />
      {lines.length === 0 ? (
        <p className={st.aside}>Nothing yet.</p>
      ) : (
        <ol ref={list} className={s.story} role="log" aria-label="What happened">
          {lines.map((l) => (
            <li key={l.id} className={s.line} data-tone={l.tone}>
              <span className={s.time}>{l.time}</span>
              <span className={s.said}>
                <span className={s.text}>
                  {l.text}
                  {l.count > 1 && <span className={s.repeat}> ×{l.count}, last at {l.last}</span>}
                </span>
                {tech && l.detail && <span className={s.detail}>{l.detail}</span>}
              </span>
            </li>
          ))}
        </ol>
      )}
      {/* The report is for everybody (Mission 11 §11.2); the whole log, with its names, for whoever was asked for it */}
      <Actions
        footnote={
          <span className={s.logKeys}>
            <button type="button" className={st.quietLink} title="The full log, with every technical detail, for support" onClick={() => dispatch({ type: 'copyTechnicalLog' })}>
              Copy technical log
            </button>
            <button type="button" className={st.quietLink} title={LOG_HOLDS} onClick={() => dispatch({ type: 'saveTechnicalLog' })}>
              Save technical log
            </button>
          </span>
        }
      >
        <Key icon={<LifebuoyIcon />} onClick={opensSheet(() => dispatch({ type: 'openReport' }))}>
          Report a problem
        </Key>
      </Actions>
    </Pane>
  )
}
