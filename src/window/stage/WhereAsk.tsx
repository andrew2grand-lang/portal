/* What Received asks, at most one of the two (Mission 11 §4.5, §8.2, ref 12): more than fifty at
   once, loose or together; or, with the first delivery ever, where files go from now on. One is
   chosen already and nothing waits for an answer: what's pressed happens at once. */
import { InfoIcon } from '@phosphor-icons/react'
import { Checkbox } from '../../components/Checkbox/Checkbox'
import { Places } from '../../components/Places/Places'
import type { PlaceOption } from '../../components/Places/Places'
import { usePortal } from '../../engine/context'
import type { Place, PutAway, SettingsState } from '../../engine/types'
import type { TransferId } from '../../engine/ids'
import { APP_NAME } from '../../platform'
import { useSide } from '../WindowContext'
import s from './Stage.module.css'
import { shortFolder } from './where'

/** The three ways to receive, the same ones here and in Settings; `loose` is called what its folder is */
export const receiveWays = (loose: string): PlaceOption<SettingsState['receiveMode']>[] => [
  { value: 'loose', title: loose, sub: 'Loose, like a download' },
  { value: 'app_folder', title: `${APP_NAME} folder`, sub: 'All in one place' },
  { value: 'numbered', title: 'New folder each time', sub: 'One per delivery' },
]

export function WhereAsk({ id, ask, small }: { id: TransferId; ask: PutAway; small: boolean }) {
  const { world, dispatch } = usePortal()
  const put = (place: Place) => dispatch({ type: 'putAway', id, place })
  if (ask.many) {
    // Ticked, it means what's chosen, now or later (the core sees to that)
    const always = ask.chosen === 'together' ? 'folder' : 'loose'
    const question = 'That’s a lot at once. Where do you want them?'
    return (
      <div className={s.where} data-asks="many" data-small={small ? '' : undefined}>
        <Question note={ask.note}>{question}</Question>
        <Places
          label={question}
          value={ask.chosen === 'together' ? 'together' : 'loose'}
          options={[
            { value: 'loose', title: 'Leave them loose', sub: `Side by side in ${ask.loose}` },
            { value: 'together', title: 'Keep them together', sub: `In “${ask.folder}”` },
          ]}
          onChange={put}
          small={small}
          busy={ask.moving}
        />
        <Checkbox checked={world.settings.many !== 'ask'} onChange={(on) => dispatch({ type: 'saveSettings', patch: { many: on ? always : 'ask' } })}>
          Do this whenever more than 50 arrive
        </Checkbox>
      </div>
    )
  }
  const question = 'Where should files go from now on?'
  return (
    <div className={s.where} data-asks="first" data-small={small ? '' : undefined}>
      <Question note={ask.note}>{question}</Question>
      <Places
        label={question}
        value={ask.chosen === 'together' ? 'loose' : ask.chosen}
        options={receiveWays(ask.loose)}
        onChange={put}
        small={small}
        busy={ask.moving}
      />
      <WherePath />
    </div>
  )
}

/** What's asked; once it's answered, what came of it if it isn't what was asked
    for ("2 files stayed in Downloads."), in the same place */
function Question({ children, note }: { children: string; note?: string }) {
  return (
    <p className={s.whereQuestion} role="status">
      {note && <InfoIcon aria-hidden />}
      {note ?? children}
    </p>
  )
}

/** The real path of the one that's chosen, and where to change it */
function WherePath() {
  const { world } = usePortal()
  const side = useSide()
  const st = world.settings
  return (
    <p className={s.wherePath} aria-live="polite">
      They go to {st.receiveMode === 'numbered' && 'a new folder in '}
      <b title={st.receiveDir}>{shortFolder(st.receiveDir, side)}</b>. You can change it in Settings.
    </p>
  )
}
