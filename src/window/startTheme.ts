import type { Theme } from '../engine/types'

/** The theme the page starts in, before the app has loaded: the one its window is drawn in. The
    shell builds the window in the saved appearance (or the computer's), so what the browser says
    about the computer is already the right answer. (The pop-up hears its own with each message.) */
export const startTheme = (darkComputer: boolean): Theme => (darkComputer ? 'dark' : 'light')
