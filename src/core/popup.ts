/* What the pop-up's page and the app say to each other (Mission 11 §7.1). The app
   (src-tauri/src/popup) decides when it shows, where it stands and when it opens;
   the page only draws it (src/window/Popup.tsx). Apart from bridge.ts: this page
   has no core, and none of the main window's commands. */
import { invoke } from '@tauri-apps/api/core'
import type { CoreDoes, CoreMessage } from './bridge'

/** Something to show. `dark`: the appearance to draw it in; null: the computer's own */
export interface PopupShow {
  type: 'show'
  id: number
  message: CoreMessage
  dark: boolean | null
}

/** Sent to the page as the event `popup` */
export type PopupEvent =
  | PopupShow
  /** It opens, or gets small again: the app looks at the pointer, the page doesn't */
  | { type: 'open'; id: number; on: boolean }
  /** It goes down, and the page says when it's gone */
  | { type: 'leave'; id: number }
  | PopupPointer

/** The pointer, by way of the app: a window that never takes the keyboard hears nothing of it from
    WebKit on a Mac, and on Windows its web view gets no input at all, or a click would bring Ithmo
    forward. In CSS px from the window's top left, a few dozen times a second while it's open */
export type PopupPointer =
  | { type: 'point'; x: number; y: number }
  /** It has left */
  | { type: 'point'; x: null }
  /** Somebody pressed there: the same as a click at that place */
  | { type: 'press'; x: number; y: number }

/** What was pressed: a key, its ×, the open card beside its keys, or the small form */
export type PopupPress = CoreDoes | 'close' | 'card' | 'tap'

export const POPUP_EVENT = 'popup'

export const popup = {
  /** The page is there and listens: what to show, if there's something already */
  ready: () => invoke<PopupShow | null>('popup_ready'),
  /** How wide it is, small and open (whole px), said before anything of it moves */
  size: (id: number, small: number, open: number) => invoke<void>('popup_size', { id, small, open }),
  /** It has gone down, as it was told to */
  gone: (id: number) => invoke<void>('popup_gone', { id }),
  /** The page does nothing about a press itself: the app answers it */
  press: (id: number, does: PopupPress) => invoke<void>('popup_press', { id, does }),
}
