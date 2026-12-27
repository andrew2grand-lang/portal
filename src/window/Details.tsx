import { useEffect, useRef, useState } from 'react'
import { CaretDownIcon, LifebuoyIcon, TerminalIcon } from '@phosphor-icons/react'
import { Switch } from '../components/Switch/Switch'
import { LOG_HOLDS } from './stage/Feedback'
import { Key } from '../components/Key/Key'
import { opensSheet } from '../components/Sheet/opensSheet'
import { usePortal } from '../engine/context'
import { Actions, Head, Pane } from './stage/parts'
import st from './stage/Stage.module.css'
import s from './Details.module.css'

/** Where Details remembers whether to show the technical part */
const TECH_KEY = 'ithmo.details.technical'

/** The bottom of the window: Details and History. Nothing is ever said in this row: every message is a note over the
    card (WindowNote.tsx; Mission 12, item 33). */
export function Foot() {
  const { world, dispatch } = usePortal()
  const open = world.panel === 'details'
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
