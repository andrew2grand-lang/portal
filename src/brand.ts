/**
 * The title bar's brand (Mission 07, owner's addition): the one setting.
 *   'lockup': the brand kit's lockup, the mark and "ithmo" with the star
 *             (brand/01-lockup), 24 px tall (the default)
 *   'mark':   the mark alone (brand/02-mark)
 * Sizes are tokens (`--titlebar-lockup-height`, `--titlebar-mark-height`).
 * In a browser preview, `?brand=lockup|mark` overrides it, for screenshots.
 */
export type TitleBrandVariant = 'lockup' | 'mark'

export const TITLEBAR_BRAND: TitleBrandVariant = 'lockup'

function chosen(): TitleBrandVariant {
  if (import.meta.env.DEV && typeof window !== 'undefined') {
    const forced = new URLSearchParams(window.location.search).get('brand')
    if (forced === 'lockup' || forced === 'mark') return forced
  }
  return TITLEBAR_BRAND
}

export const titleBrand: TitleBrandVariant = chosen()
