/* Ithmo's own small notice in a corner of the screen, for when the window is
   closed (Mission 10 §3.2: "something like how Wispr Flow does it", never a
   standard Mac or Windows notification). The mark in its graphite tile and a few
   words, about 3 s, then it fades. The Rust side opens it without focus, makes
   it click-through and closes it (`src-tauri/src/overlay.rs`). It needs no core:
   everything it says comes in the address, its theme too (`startTheme.ts`).
   The one built of the three that were mocked (docs/DECISIONS 550): it follows light and
   dark as the brief asks and shows the mark in its tile. */
import { IthmoTile } from '../components/IthmoTile/IthmoTile'
import { APP_NAME, hostSide } from '../platform'
import s from './Overlay.module.css'

/** What the overlay says: "Not shared" and why in a few words */
export function overlayWords(app: string | null, side: 'mac' | 'win'): { title: string; line: string } {
  const here = side === 'mac' ? 'this Mac' : 'this PC'
  return { title: 'Not shared', line: app ? `From ${app}: kept on ${here}` : `Private copy: kept on ${here}` }
}

export function Overlay() {
  const { title, line } = overlayWords(new URLSearchParams(location.search).get('app'), hostSide)
  return (
    <main className={s.overlay} aria-live="polite">
      <IthmoTile size="sm" px={28} rings={0} label={APP_NAME} />
      <p className={s.words}>
        <span className={s.title}>{title}</span>
        <span className={s.line}>{line}</span>
      </p>
    </main>
  )
}
