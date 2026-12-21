import { Switch } from '../../components/Switch/Switch'

/** What the greyed-out switch says. Only a build made on GitHub's computers can register a login
    item (CLAUDE.md, "This Mac: what to avoid"), so a build made on this Mac, `tauri dev` included,
    shows the switch off and unusable. */
export const NOT_IN_THIS_BUILD = 'Not available in this build'

/** Settings → This computer → Open at login. It starts off, and only the person turns it on
    (src/core/openAtLogin.test.ts). Without `available` it is greyed out and never on. */
export function OpenAtLoginRow({ on, available, onChange }: { on: boolean; available: boolean; onChange: (value: boolean) => void }) {
  return (
    <Switch checked={available && on} disabled={!available} sub={available ? undefined : NOT_IN_THIS_BUILD} onChange={onChange}>
      Open at login
    </Switch>
  )
}
