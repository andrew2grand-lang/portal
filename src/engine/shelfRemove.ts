/* The Shelf's × is a double press (Mission 10 §5): see shelfRemove.test.ts. */
export type RemoveState = 'idle' | 'armed'
export type RemoveEvent = 'press' | 'elsewhere' | 'escape' | 'timeout'

/** How long the red "Remove" waits for its second press (ms) */
export const REMOVE_ARMED_MS = 3000

export function removeStep(state: RemoveState, event: RemoveEvent): { state: RemoveState; remove: boolean } {
  if (event === 'press') return state === 'armed' ? { state: 'idle', remove: true } : { state: 'armed', remove: false }
  return { state: 'idle', remove: false }
}
