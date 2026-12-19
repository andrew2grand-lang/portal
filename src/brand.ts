import { hostSide } from './platform'
/**
 * The title bar's brand (Mission 07, owner's addition): the one setting, per
 * system (Mission 08 §4.12).
 *   'lockup': the brand kit's lockup, the mark and "ithmo" with the star
 *             (brand/01-lockup), 24 px tall
 *   'mark':   the mark alone; on Windows the kit's small-size mark with
 *             wider gaps (brand/04-tray, made for 16-32 px)
 * The Mac keeps the lockup. On Windows at 100-150 % scaling the star over
 * the i is a few blurred pixels ("not as crystal clear as on the Mac"), so
 * Windows shows the mark.
 * Sizes are tokens (`--titlebar-lockup-height`, `--titlebar-mark-height`).
 * In a browser preview, `?brand=lockup|mark` overrides it, for screenshots.
 */
export type TitleBrandVariant = 'lockup' | 'mark'

export const TITLEBAR_BRAND: { mac: TitleBrandVariant; win: TitleBrandVariant } = { mac: 'lockup', win: 'mark' }

function chosen(): TitleBrandVariant {
  if (import.meta.env.DEV && typeof window !== 'undefined') {
    const forced = new URLSearchParams(window.location.search).get('brand')
    if (forced === 'lockup' || forced === 'mark') return forced
  }
  return TITLEBAR_BRAND[hostSide]
}

export const titleBrand: TitleBrandVariant = chosen()

/**
 * Ready to send (Mission 10 §10, the owner's pick of version C): the one setting.
 *   'grid': a grid of square-ish tiles with a real thumbnail for photos
 *   'list': the layout up to 0.6, a row per file (tag `ready-list-0.6`)
 * Both stay in the code and keep their tests and mock scenarios. To go back to
 * the list: set this to 'list' and rebuild (docs/design/THEMES.md).
 * In a browser preview, `?ready=list|grid` overrides it, for screenshots.
 */
export type ReadyLayout = 'grid' | 'list'

export const READY_LAYOUT: ReadyLayout = 'grid'

function chosenLayout(): ReadyLayout {
  if (import.meta.env.DEV && typeof window !== 'undefined') {
    const forced = new URLSearchParams(window.location.search).get('ready')
    if (forced === 'list' || forced === 'grid') return forced
  }
  return READY_LAYOUT
}

export const readyLayout: ReadyLayout = chosenLayout()
