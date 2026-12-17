/* The tour (Mission 09 §3): four steps over the real app. Each moves on when
   the person does the thing; "Skip tour" is on every step. Only "done" is
   stored; where the tour is lives in the window. */
import { APP_NAME } from '../platform'
import type { Side, TourState, World } from './types'
import { askYours } from './views'

/** The tour's next state when the window shows the person did the thing;
    null: stay */
export function tourProgress(w: World, t: TourState): TourState | null {
  switch (t.step) {
    case 1: {
      // Paired, and "Is this your computer?" answered (on either computer)
      const paired = w.peers.some((p) => p.paired && p.status !== 'revoked')
      if (paired && !w.pairing && !askYours(w)) return { step: 2, aside: false }
      // A pairing under way (asked from the other computer, say): step aside
      // so it can be answered
      return w.pairing && !t.aside ? { step: 1, aside: true } : null
    }
    case 2:
      return w.sessions.some((s) => s.direction === 'out') ? { step: 3, aside: false } : null
    case 3:
      return w.panel === 'clipboard' ? { step: 4, aside: false } : null
    case 4:
      return null
  }
}

/** What each step's card says (§3), honest about what happens: nothing
    about speed */
export function tourCard(step: TourState['step'], w: World, side: Side): { title: string; text: string; key?: string } {
  const other = w.focus?.name ?? 'your other computer'
  switch (step) {
    case 1:
      return { title: 'Pair your other computer', text: `Open ${APP_NAME} on it too, then click here.` }
    case 2:
      return {
        title: 'Send your first file',
        text: `Drag files onto this space, or click it to choose them. You’ll see them travel across to ${other}.`,
      }
    case 3:
      // Someone else's computer gets the clipboard only by hand (the owner's round)
      return w.focus?.yours === false
        ? { title: 'Send what you copied', text: `Open Clipboard and press Send clipboard to pass it to ${other}.`, key: 'Show me' }
        : { title: 'Copy here, paste there', text: `Your clipboard can follow you to ${other}. Open Clipboard to turn it on.`, key: 'Show me' }
    case 4:
      // Dropping on the icon works on the Mac's menu bar; Windows' tray icon
      // doesn't take dropped files, so only the click is promised there
      return side === 'mac'
        ? { title: `${APP_NAME} lives up here`, text: `Drop files on this icon to send them, or click it to open ${APP_NAME}. That’s it, you’re set.`, key: 'Done' }
        : { title: `${APP_NAME} lives down here`, text: `Click this icon to open ${APP_NAME}. It may be under the ^ arrow. That’s it, you’re set.`, key: 'Done' }
  }
}
