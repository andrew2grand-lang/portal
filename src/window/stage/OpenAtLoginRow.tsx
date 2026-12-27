import { Switch } from '../../components/Switch/Switch'
import type { Side } from '../../engine/types'
import { hostSide } from '../../platform'

/** What the greyed-out switch says. Only a build made on GitHub's computers can register a login
    item (CLAUDE.md, "This Mac: what to avoid"), so a build made on this Mac, `tauri dev` included,
    shows the switch off and unusable. */
export const NOT_IN_THIS_BUILD = 'Not available in this build'

/** What happens at login: no window comes, only its icon. (The owner tried it several times, 26 Dec, and took it
    for not opening. The quiet start stays: DECISIONS, Mission 12, item 45) */
export const quietly = (side: Side) => `Starts quietly ${side === 'win' ? 'beside the clock' : 'in the menu bar'}`

/** Settings → This computer → Open at login. It starts off, and only the person turns it on
    (src/core/openAtLogin.test.ts). Without `available` it is greyed out and never on. */
export function OpenAtLoginRow({ on, available, onChange }: { on: boolean; available: boolean; onChange: (value: boolean) => void }) {
  return (
    <Switch checked={available && on} disabled={!available} sub={available ? quietly(hostSide) : NOT_IN_THIS_BUILD} onChange={onChange}>
      Open at login
    </Switch>
  )
}
