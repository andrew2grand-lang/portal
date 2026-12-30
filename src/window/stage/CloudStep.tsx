/* Files that are only in the cloud come first, all of them, and then they're sent (Mission 12 §36, ref 07):
   the two steps on the computer that sends, and what's asked when one doesn't come. */
import { useRef, useState } from 'react'
import type { ReactNode } from 'react'
import { ArrowClockwiseIcon, CloudIcon } from '@phosphor-icons/react'
import { FileName } from '../../components/FileName/FileName'
import { Key } from '../../components/Key/Key'
import { opensSheet } from '../../components/Sheet/opensSheet'
import { cloudName } from '../../engine/clouds'
import { usePortal } from '../../engine/context'
import { plural } from '../../engine/format'
import type { Asks, FromCloud, Session } from '../../engine/types'
import { SHORT_CARD, useShort } from '../useShort'
import { ListSheet } from './ListSheet'
import { Actions } from './parts'
import { useMore } from './useMore'
import s from './Stage.module.css'
import t from './Transfer.module.css'

/** 1 Download, 2 Send. They stay until it's sent, so nothing moves when the one becomes the other */
export function Steps({ cloud }: { cloud: FromCloud }) {
  const at = cloud.over ? 1 : 0
  return (
    <ol className={t.steps} aria-label="Two steps">
      {['Download', 'Send'].map((word, i) => (
        <li key={word} className={t.step} aria-current={i === at ? 'step' : undefined}>
          <span className={t.stepDot} aria-hidden />
          {i + 1} {word}
          {i < at && <span className="sr-only">: done</span>}
        </li>
      ))}
    </ol>
  )
}

export type CloudAsks = Extract<Asks, { why: 'cloud' }>

/** So many stand there by themselves, and in a short window; the rest is in a card */
const SHOWN = 4
const SHOWN_SHORT = 2

/** Nothing has gone yet, and the person here decides (`cancel`: Cancel, or what it asks when it was pressed) */
export function NotHere({ session, asks, name, cancel }: { session: Session; asks: CloudAsks; name: string; cancel: { asking: boolean; question: string; keys: ReactNode; key: ReactNode } }) {
  const { dispatch } = usePortal()
  const [open, setOpen] = useState(false)
  const shown = useShort(SHORT_CARD) ? SHOWN_SHORT : SHOWN
  const body = useRef<HTMLDivElement>(null)
  useMore(body, [])
  const from = cloudName[asks.place]
  const title = `${plural(asks.files, 'file')} didn’t come from ${from}`
  const rest = asks.rest === 1 ? 'The other one is' : `The other ${asks.rest} are`
  return (
    <section className={s.pane} aria-label={title}>
      <div ref={body} className={t.body} data-asks="cloud">
        <div className={t.head}>
          <h2 className={s.title}>{title}</h2>
          <p className={t.line}>
            {rest} ready to go to {name}.
          </p>
        </div>
        <ul className={s.items} aria-label={title}>
          {asks.items.slice(0, shown).map((item, i) => (
            <li key={i} className={s.item}>
              <span className={s.itemTile} aria-hidden>
                <CloudIcon weight="light" />
              </span>
              <div className={s.missedText}>
                <p className={s.missedName}>
                  <FileName name={item.path.split('/').at(-1)!} title={item.path} />
                </p>
                <p className={s.missedWhy}>{item.why}</p>
              </div>
            </li>
          ))}
        </ul>
        {asks.files > shown && (
          <button type="button" className={s.pillKey} aria-haspopup="dialog" onClick={opensSheet(() => setOpen(true))}>
            Show all {asks.files}
          </button>
        )}
        {open && <ListSheet name="not-here" title={title} items={asks.items} total={asks.files} onClose={() => setOpen(false)} />}
      </div>
      <div className={s.paneFooter} data-main-keys="">
        {cancel.asking ? (
          <>
            <p className={t.question} role="alert">
              {cancel.question}
            </p>
            {cancel.keys}
          </>
        ) : (
          <>
            {cancel.key}
            <Actions>
              <Key variant="ink" lit icon={<ArrowClockwiseIcon />} onClick={() => dispatch({ type: 'continue', id: session.id })}>
                Try again
              </Key>
              <Key onClick={() => dispatch({ type: 'sendTheRest', id: session.id })}>Send the rest</Key>
            </Actions>
          </>
        )}
      </div>
    </section>
  )
}
