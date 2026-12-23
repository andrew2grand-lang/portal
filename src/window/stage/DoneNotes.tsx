/* What there is to say about a delivery that's done, under its name (Mission 11 §4.4): each a
   centred line in a soft pill, said once; which items it means is one press away, in a card. */
import { useState } from 'react'
import type { ReactNode } from 'react'
import { InfoIcon } from '@phosphor-icons/react'
import { shortName } from '../../components/FileName/splitName'
import { Key } from '../../components/Key/Key'
import { opensSheet } from '../../components/Sheet/opensSheet'
import { Sheet } from '../../components/Sheet/Sheet'
import { plural } from '../../engine/format'
import type { ListedItem, TransferResult } from '../../engine/types'
import s from './Stage.module.css'

interface List {
  name: string
  /** On the key that opens it */
  label: string
  title: string
  items: ListedItem[]
  total: number
}

/** What a card can name, beside the taken names */
function listsOf(r: TransferResult): List[] {
  return [
    { name: 'left-out', label: `Show the ${plural(r.skipped, 'item')} left out`, title: `${plural(r.skipped, 'item')} left out`, items: r.skippedItems, total: r.skipped },
    { name: 'renamed', label: `Show the ${plural(r.renamed, 'changed name')}`, title: plural(r.renamed, 'changed name'), items: r.renamedItems, total: r.renamed },
  ].filter((l) => l.items.length > 0)
}

/** The core's sentences that nothing else here says (review 08): what a list
    names isn't said twice, and neither is that it went on after a drop */
function sentencesOf(r: TransferResult, lists: List[]): string[] {
  const has = (name: string) => lists.some((l) => l.name === name)
  return r.notes.filter(
    (n) => !(has('left-out') && /left out/.test(n)) && !(has('renamed') && /names? changed/.test(n)) && !/^Continued after/.test(n),
  )
}

function Pill({ children, status }: { children: ReactNode; status?: boolean }) {
  return (
    <p className={s.pill} role={status ? 'status' : undefined}>
      <InfoIcon aria-hidden />
      <span className={s.pillText}>{children}</span>
    </p>
  )
}

/** `said`: what Copy came to, if it isn't what was asked for */
export function DoneNotes({ result, said }: { result?: TransferResult; said?: string }) {
  const [open, setOpen] = useState<List | null>(null)
  const lists = result ? listsOf(result) : []
  const sentences = result ? sentencesOf(result, lists) : []
  const { taken = 0, takenNames = [] } = result ?? {}
  if (!lists.length && !sentences.length && !said && !taken) return null
  const one = taken === 1 ? takenNames[0] : undefined
  const names: List = {
    name: 'taken',
    label: 'Show',
    title: `${plural(taken, 'name')} were taken`,
    items: takenNames.map((t) => ({ path: t.name, why: `saved as “${t.savedAs}”` })),
    total: taken,
  }
  return (
    <div className={s.pills}>
      {one && (
        <Pill>
          Saved as <b title={one.savedAs}>“{shortName(one.savedAs, 40)}”</b>: there was already one with that name.
        </Pill>
      )}
      {taken > 1 && (
        <Pill>
          {names.title}{' '}
          <button type="button" className={s.pillKey} aria-haspopup="dialog" aria-label="Show the names that were taken" onClick={opensSheet(() => setOpen(names))}>
            {names.label}
          </button>
        </Pill>
      )}
      {sentences.map((n) => (
        <Pill key={n}>{n}</Pill>
      ))}
      {said && <Pill status>{said}</Pill>}
      {lists.length > 0 && (
        <div className={s.pillKeys}>
          {lists.map((l) => (
            <button key={l.name} type="button" className={s.pillKey} aria-haspopup="dialog" onClick={opensSheet(() => setOpen(l))}>
              {l.label}
            </button>
          ))}
        </div>
      )}
      {open && (
        <Sheet
          name={open.name}
          title={open.title}
          onClose={() => setOpen(null)}
          keys={
            <Key variant="ink" onClick={() => setOpen(null)}>
              Done
            </Key>
          }
        >
          <ul className={s.listed} tabIndex={0} aria-label={open.title}>
            {open.items.map((i, n) => (
              <li key={n}>
                <span className={s.listedPath}>{i.path}</span>
                <span className={s.listedWhy}>{i.why}</span>
              </li>
            ))}
            {open.total > open.items.length && <li className={s.listedWhy}>…and {open.total - open.items.length} more</li>}
          </ul>
        </Sheet>
      )}
    </div>
  )
}
