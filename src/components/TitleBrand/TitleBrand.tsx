// The brand kit's own files, drawn as they are: never the wordmark set in a
// font (Mission 07, owner's addition). The lockup's letters are outlines.
import lockup from '../../../brand/01-lockup/ithmo-lockup-black.svg?raw'
import mark from '../../../brand/02-mark/ithmo-mark-black.svg?raw'
import smallMark from '../../../brand/04-tray/tray-mark-black.svg?raw'
import { APP_NAME, hostSide } from '../../platform'
import { titleBrand } from '../../brand'
import type { TitleBrandVariant } from '../../brand'
import s from './TitleBrand.module.css'

/** The title bar's brand area: the lockup or the mark, per `src/brand.ts` */
export function TitleBrand({ variant = titleBrand }: { variant?: TitleBrandVariant }) {
  return (
    <span
      className={s.brand}
      data-brand={variant}
      role="img"
      aria-label={APP_NAME}
      // The kit's SVG, imported at build time (trusted, never user input)
      // Windows: the kit's small-size mark (wider gaps) stays crisp at 16 px
      dangerouslySetInnerHTML={{ __html: variant === 'lockup' ? lockup : hostSide === 'win' ? smallMark : mark }}
    />
  )
}
