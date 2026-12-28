/* What should have gone and didn't, each with the reason (Mission 12 §37, ref 07): on Sent, on Received, and
   when none of it went. The first two stand there; more than that are a press away, in a card. */
import { useState } from 'react'
import { InfoIcon } from '@phosphor-icons/react'
import { FileName } from '../../components/FileName/FileName'
import { opensSheet } from '../../components/Sheet/opensSheet'
import { plural } from '../../engine/format'
import type { Missed } from '../../engine/types'
import { ListSheet } from './ListSheet'
import { ItemTile } from './parts'
import s from './Stage.module.css'

/** So many stand there by themselves */
const SHOWN = 2

/** `came`: said on the computer that receives. `line`: the first one and its reason in a line, where something else is asked.
    `said`: the reason stands over it, if it's the same for all of them */
export function MissedList({ missed, came, line, said }: { missed: Missed; came: boolean; line?: boolean; said?: boolean }) {
  const [open, setOpen] = useState(false)
  const { files, items } = missed
  const didnt = came ? 'didn’t come' : 'didn’t go'
  const n = plural(files, 'file')
  const show = opensSheet(() => setOpen(true))
  const more = files > SHOWN
  const reasons = !said || items.some((i) => i.why !== items[0].why)
  return (
    <>
      {line ? (
        <div className={s.pills}>
          <p className={s.pill}>
            <InfoIcon aria-hidden />
            {/* (how many, the title says) */}
            <span className={s.pillText} data-missed-line="">
              <span className={s.pillWho}>
                <FileName name={items[0].path.split('/').at(-1)!} title={items[0].path} className={s.pillName} />
                {files > 1 && <span>{` and ${files - 1} more`}</span>}
              </span>{' '}
              <span className={s.pillWhat}>
                <span className={s.pillWhy} data-ellipsis="">
                  {items[0].why}
                </span>{' '}
                <button type="button" className={s.pillKey} aria-haspopup="dialog" aria-label={`Show the ${n} that ${didnt}`} onClick={show}>
                  Show
                </button>
              </span>
            </span>
          </p>
        </div>
      ) : (
        <div className={s.missed}>
          <ul className={s.items} aria-label={`${n} ${didnt}`}>
            {items.slice(0, SHOWN).map((item, i) => {
              const name = item.path.split('/').at(-1)!
              return (
                <li key={i} className={s.item}>
                  <ItemTile item={{ name, kind: 'file', bytes: 0 }} />
                  <div className={s.missedText}>
                    <p className={s.missedName}>
                      <FileName name={name} title={item.path} />
                    </p>
                    {reasons && <p className={s.missedWhy}>{item.why}</p>}
                  </div>
                </li>
              )
            })}
          </ul>
          {more && (
            <button type="button" className={s.pillKey} aria-haspopup="dialog" onClick={show}>
              Show all {files} that {didnt}
            </button>
          )}
        </div>
      )}
      {open && <ListSheet name="missed" title={`${n} ${didnt}`} items={items} total={files} onClose={() => setOpen(false)} />}
    </>
  )
}
