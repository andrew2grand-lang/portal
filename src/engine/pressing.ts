/* A press counts once (Mission 11 §13). What a key stands for can change under the finger: a question comes in
   its place, the next offer takes the first one's. The second half of a double click was meant for what was
   there before, and so was a Return that's still held down. */

/** A press this soon after what's under it changed was meant for what was there before (ms) */
export const TOO_SOON = 400

/** Held down, Return and Space press a key once and not thirty times a second */
export function pressOnce(win: Window) {
  win.addEventListener(
    'keydown',
    (e) => {
      if (e.repeat && (e.key === 'Enter' || e.key === ' ') && (e.target as Element | null)?.closest?.('button, a, [role="menuitem"]')) e.preventDefault()
    },
    true,
  )
}
