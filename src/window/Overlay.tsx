/* Ithmo's own small notice in a corner of the screen, for when the window is
   closed (Mission 10 §3.2: "something like how Wispr Flow does it", never a
   standard Mac or Windows notification). The mark in its graphite tile and a few
   words, about 3 s, then it fades. The Rust side opens it without focus, makes
   it click-through and closes it (`src-tauri/src/overlay.rs`). It needs no core:
   everything it says comes in the address.
   Three styles were mocked (`&style=a|b|c`, docs/DECISIONS): A, built, follows light
   and dark as the brief asks and shows the mark in its tile; B (always a dark capsule)
   ignores the theme; C (a lock) drops the mark. */
import { LockSimpleIcon } from '@phosphor-icons/react'
import { useEffect } from 'react'
import { IthmoTile } from '../components/IthmoTile/IthmoTile'
import { APP_NAME, hostSide } from '../platform'
import s from './Overlay.module.css'

/** What the overlay says: "Not shared" and why in a few words */
export function overlayWords(app: string | null, side: 'mac' | 'win'): { title: string; line: string } {
  const here = side === 'mac' ? 'this Mac' : 'this PC'
  return { title: 'Not shared', line: app ? `From ${app}: kept on ${here}` : `Private copy: kept on ${here}` }
}

export function Overlay() {
  const q = new URLSearchParams(location.search)
  const style = q.get('style') === 'b' || q.get('style') === 'c' ? q.get('style')! : 'a'
  const { title, line } = overlayWords(q.get('app'), hostSide)
  // The tokens are keyed by the root's theme: the app's appearance when it said (the Rust
  // side passes it), else the computer's
  useEffect(() => {
    const given = q.get('theme')
    document.documentElement.dataset.theme = given === 'dark' || given === 'light' ? given : matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light'
  }, []) // eslint-disable-line react-hooks/exhaustive-deps
  return (
    <main className={s.overlay} data-style={style} aria-live="polite">
      {style === 'c' ? (
        <span className={s.lock} aria-hidden>
          <LockSimpleIcon />
        </span>
      ) : (
        <IthmoTile size="sm" px={28} rings={0} label={APP_NAME} />
      )}
      <p className={s.words}>
        <span className={s.title}>{title}</span>
        <span className={s.line}>{line}</span>
      </p>
    </main>
  )
}
