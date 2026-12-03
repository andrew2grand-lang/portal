import {
  ArchiveIcon,
  ClipboardTextIcon,
  CursorClickIcon,
  GiftIcon,
  LightningIcon,
  LockSimpleIcon,
  PlayPauseIcon,
  UserCircleDashedIcon,
} from '@phosphor-icons/react/dist/ssr'
import type { Icon } from '@phosphor-icons/react'
import { squirclePath } from '../lib/squircle'

const FEATURES: [string, Icon, string][] = [
  ['Files in seconds', LightningIcon, 'Straight across your network, as fast as it goes.'],
  ['Clipboard sync', ClipboardTextIcon, 'Copy on one computer, paste on the other.'],
  ['The Shelf', ArchiveIcon, 'Text and notes kept for the computers you choose.'],
  ['Private by design', LockSimpleIcon, 'Encrypted between your computers. Nothing goes through a cloud.'],
  ['Pause & resume', PlayPauseIcon, 'From either computer. A dropped connection picks up where it stopped.'],
  ['Right‑click send', CursorClickIcon, 'Right-click files or folders: Send with Ithmo.'],
  ['No account', UserCircleDashedIcon, 'Pair two computers with a six-digit code. That’s it.'],
  ['Free', GiftIcon, 'Files, folders, the clipboard and the Shelf.'],
]

/** The tile is a fixed 68 px keycap, so its squircle is drawn in the HTML */
const TILE = squirclePath(68, 68, 20)

export function Features() {
  return (
    <section aria-labelledby="features-h" className="mx-auto max-w-[1080px] px-5 sm:px-8">
      {/* One squircle for all eight tiles */}
      <style>{`.tile-skirt,.tile-cap{clip-path:${TILE}}`}</style>
      <h2 id="features-h" className="sr-only">
        What Ithmo does
      </h2>
      <ul className="grid grid-cols-2 gap-x-4 gap-y-14 sm:gap-x-8 md:grid-cols-4 md:gap-y-20">
        {FEATURES.map(([name, Glyph, more]) => (
          <li key={name} className="feature flex flex-col items-center gap-5 text-center" title={more}>
            <span className="tile" aria-hidden>
              <span className="tile-skirt" />
              <span className="tile-cap">
                <Glyph weight="regular" />
              </span>
            </span>
            <span className="feature-name max-w-[9ch]">{name}</span>
          </li>
        ))}
      </ul>
    </section>
  )
}
