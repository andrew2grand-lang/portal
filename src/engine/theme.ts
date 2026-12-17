import { useEffect } from 'react'
import type { Appearance, Theme } from './types'

/** Settings → Appearance (Mission 09 §8.1): System follows the computer */
export function themeFor(appearance: Appearance | undefined, system: Theme): Theme {
  return !appearance || appearance === 'system' ? system : appearance
}

/** Applies the theme to the document and the browser/window chrome colour */
export function useThemeEffect(theme: Theme) {
  useEffect(() => {
    document.documentElement.dataset.theme = theme
    const canvas = getComputedStyle(document.documentElement).getPropertyValue('--canvas').trim()
    document.querySelector('meta[name="theme-color"]')?.setAttribute('content', canvas)
  }, [theme])
}
