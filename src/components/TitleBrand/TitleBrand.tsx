// The brand kit's own files, drawn as they are: never the wordmark set in a
// font (Mission 07, owner's addition). The lockup's letters are outlines.
import lockup from '../../../brand/01-lockup/ithmo-lockup-black.svg?raw'
import lockupWhite from '../../../brand/01-lockup/ithmo-lockup-white.svg?raw'
import mark from '../../../brand/02-mark/ithmo-mark-black.svg?raw'
import markWhite from '../../../brand/02-mark/ithmo-mark-white.svg?raw'
import smallMark from '../../../brand/04-tray/tray-mark-black.svg?raw'
import smallMarkWhite from '../../../brand/04-tray/tray-mark-white.svg?raw'
import { APP_NAME, hostSide } from '../../platform'
import { titleBrand } from '../../brand'
import type { TitleBrandVariant } from '../../brand'
import s from './TitleBrand.module.css'

/** The title bar's brand area: the lockup or the mark, per `src/brand.ts`.
    The kit's black file in light, its white file in dark (Mission 09 §8.2). */
export function TitleBrand({ variant = titleBrand }: { variant?: TitleBrandVariant }) {
  // Windows: the kit's small-size mark (wider gaps) stays crisp at 16 px
  const [black, white] =
    variant === 'lockup' ? [lockup, lockupWhite] : hostSide === 'win' ? [smallMark, smallMarkWhite] : [mark, markWhite]
  return (
    <span className={s.brand} data-brand={variant} role="img" aria-label={APP_NAME}>
      {/* The kit's SVGs, imported at build time (trusted, never user input) */}
      <span className={s.black} aria-hidden dangerouslySetInnerHTML={{ __html: black }} />
      <span className={s.white} aria-hidden dangerouslySetInnerHTML={{ __html: white }} />
    </span>
  )
}
