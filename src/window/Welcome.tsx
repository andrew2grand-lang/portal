// The welcome (Mission 09 §2.1, refs 01 and 02): once, on a new install, in
// the computer's appearance. The Ithmo tile with its rings, one line, how the
// other computers will see this one (with Change), Get started and
// a way to skip it (Mission 10 §2: there is no tour). No name field and no "Welcome, <name>": Ithmo has no account.
import { useState } from 'react'
import { IthmoTile } from '../components/IthmoTile/IthmoTile'
import { Key } from '../components/Key/Key'
import { opensSheet } from '../components/Sheet/opensSheet'
import { usePortal } from '../engine/context'
import { APP_NAME } from '../platform'
import { KindSheet } from './KindSheet'
import { DeviceIcon } from './PortalWindow'
import { useShort } from './useShort'
import { useSide } from './WindowContext'
import s from './Welcome.module.css'

export function Welcome() {
  const { world, dispatch } = usePortal()
  const side = useSide()
  const short = useShort()
  const [changing, setChanging] = useState(false)
  const shown = world.settings.shownAs
  const form = shown.form ?? (side === 'mac' ? 'laptop' : 'desktop')
  return (
    <div className={s.welcome}>
      <div className={s.hero}>
        <IthmoTile size="lg" px={short ? 80 : undefined} rings={short ? 2 : 3} label={APP_NAME} />
        <h2 className={s.title}>Welcome to {APP_NAME}</h2>
        <p className={s.line}>Your computers, working as one.</p>
      </div>
      <div className={s.bottom}>
        <div className={s.shownAs}>
          <span className={s.shownTile} aria-hidden>
            <DeviceIcon device={{ ...world.me, form }} />
          </span>
          <p className={s.shownText}>
            <span className={s.shownLead}>Others will see {side === 'mac' ? 'this Mac' : 'this PC'} as</span>
            <span className={s.shownName}>
              <b>{world.me.name}</b> · {form === 'laptop' ? 'Laptop' : 'Desktop'}
            </span>
          </p>
          <button type="button" className={s.change} onClick={opensSheet(() => setChanging(true))}>
            Change
          </button>
        </div>
        <Key variant="ink" lit size="lg" className={s.start} onClick={() => dispatch({ type: 'endWelcome' })}>
          Get started
        </Key>
        <button type="button" className={s.skip} onClick={() => dispatch({ type: 'endWelcome', skip: true })}>
          Skip, I’ll explore myself
        </button>
      </div>
      {changing && <KindSheet onClose={() => setChanging(false)} />}
    </div>
  )
}
