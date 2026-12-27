/* What Received asks, at most one of the two (Mission 11 §4.5, §8.2, ref 12): more than fifty at
   once, loose or together; or, with the first delivery ever, where files go from now on. One is
   chosen already and nothing waits for an answer: what's pressed happens at once. */
import { useRef } from 'react'
import { InfoIcon } from '@phosphor-icons/react'
import { Checkbox } from '../../components/Checkbox/Checkbox'
import { FileName } from '../../components/FileName/FileName'
import { Places } from '../../components/Places/Places'
import { usePortal } from '../../engine/context'
import type { Place, PutAway } from '../../engine/types'
import type { TransferId } from '../../engine/ids'
import { useSide } from '../WindowContext'
import s from './Stage.module.css'
import { inFull, only, useRoom } from './useRoom'
import { receiveWays, shortFolder } from './where'

export function WhereAsk({ id, ask }: { id: TransferId; ask: PutAway }) {
  const { world, dispatch } = usePortal()
  const put = (place: Place) => dispatch({ type: 'putAway', id, place })
  if (ask.many) {
    // Ticked, it means what's chosen here, now or later (the core sees to that). It's there once
    // something else is chosen than Settings says; its place is kept, so that nothing moves then
    const [always, other] = ask.chosen === 'together' ? (['folder', 'loose'] as const) : (['loose', 'folder'] as const)
    const offered = ask.ticked || (ask.answered && world.settings.many !== always)
    const question = ask.chosen === 'together' && !ask.answered ? 'That’s a lot at once, so they’re in one folder.' : 'That’s a lot at once. Where do you want them?'
    return (
      <div className={s.where} data-asks="many">
        {/* Once it's answered, what came of it if it isn't what was asked for ("2 files stayed in
            Downloads."), in the same place */}
        <p className={s.whereQuestion} role="status">
          {ask.note && <InfoIcon aria-hidden />}
          {ask.note ?? question}
        </p>
        <Places
          label="Where do you want them?"
          value={ask.chosen === 'together' ? 'together' : 'loose'}
          options={[
            { value: 'loose', title: 'Leave them loose', sub: `Side by side in ${ask.loose}` },
            { value: 'together', title: 'Keep them together', sub: `In “${ask.folder}”` },
          ]}
          onChange={put}
          busy={ask.moving}
        />
        <div className={s.whereAlways} data-offered={offered || undefined}>
          <Checkbox checked={ask.ticked} onChange={(on) => dispatch({ type: 'saveSettings', patch: { many: on ? always : other } })}>
            Do this whenever more than 50 arrive
          </Checkbox>
        </div>
      </div>
    )
  }
  const question = 'Where should files go from now on?'
  return (
    <div className={s.where} data-asks="first">
      <p className={s.whereQuestion}>{question}</p>
      <Places label={question} value={ask.chosen === 'together' ? 'loose' : ask.chosen} options={receiveWays(ask.loose)} onChange={put} busy={ask.moving} />
      <WherePath />
      {/* (about this delivery: the question is about all that follow) */}
      {ask.note && (
        <p className={s.whereNote} role="status">
          <InfoIcon aria-hidden />
          {ask.note}
        </p>
      )}
    </div>
  )
}

/** The real path of the one that's chosen, and where to change it: on one line, whatever is
    chosen. The path comes first: the words after it get shorter, or go, before it does. */
function WherePath() {
  const { world } = usePortal()
  const side = useSide()
  const line = useRef<HTMLParagraphElement>(null)
  useRoom(line, ['long', 'short', 'alone'], inFull, only)
  const st = world.settings
  return (
    <p ref={line} className={s.wherePath} aria-live="polite">
      <span>They go to {st.receiveMode === 'numbered' && 'a new folder in '}</span>
      <FileName name={shortFolder(st.receiveDir, side)} title={st.receiveDir} before={8} className={s.wherePathName} />
      <span>.</span>
      <span className={s.whereLong}> You can change it in Settings.</span>
      <span className={s.whereShort}> Change it in Settings.</span>
    </p>
  )
}
