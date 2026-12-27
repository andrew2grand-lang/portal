// The Ithmo tile with rings (Mission 09 §1.1): the kit's white mark inside its
// graphite tile (never bare), the blue → orange glow under it, and up to three
// rings centred on it, the standard "looking / waiting" visual. The welcome
// (large), the pairing sheet (medium) and cards (small) all draw this one.
import type { CSSProperties } from 'react'
import markWhite from '../../../brand/02-mark/ithmo-mark-white.svg?raw'
import s from './IthmoTile.module.css'
import { boxSize, ON_A_CARD, ringSizes, TILE_PX, tileSize } from './sizes'
import type { OnACard, TileSize } from './sizes'


export function IthmoTile({
  size = 'lg',
  px,
  rings = 3,
  card,
  pulse = false,
  label,
  className,
}: {
  size?: TileSize
  /** A tile size between the steps (a card that shrinks with the window) */
  px?: number
  rings?: 0 | 1 | 2 | 3
  /** Beside the words on a low card, with its three rings close together (in place of the three above) */
  card?: OnACard
  /** The rings breathe outward while looking or waiting (still with reduced motion) */
  pulse?: boolean
  /** Read out when the tile stands for Ithmo itself; otherwise hidden */
  label?: string
  className?: string
}) {
  const tile = card ? ON_A_CARD[card].tile : tileSize(px ?? TILE_PX[size])
  const sizes = card ? ON_A_CARD[card].rings : ringSizes(tile, rings)
  const box = card ? ON_A_CARD[card].rings[2] : boxSize(tile, rings)
  const style = { '--tile': `${tile}px`, '--box': `${box}px` } as CSSProperties
  return (
    <span
      className={[s.root, className].filter(Boolean).join(' ')}
      data-pulse={pulse ? '' : undefined}
      style={style}
      role={label ? 'img' : undefined}
      aria-label={label}
      aria-hidden={label ? undefined : true}
    >
      {sizes.map((d, i) => (
        <span key={i} className={s.ring} data-ring={i + 1} style={{ width: d, height: d }} />
      ))}
      <span className={s.glow} />
      {/* The kit's SVG, imported at build time (trusted, never user input) */}
      <span className={s.tile} data-tile="" dangerouslySetInnerHTML={{ __html: markWhite }} />
    </span>
  )
}
