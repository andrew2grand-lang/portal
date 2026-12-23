/** Ids that can't be mixed up (Mission 11 §1.3). They're all text or numbers
 *  underneath, and a transfer's and a History entry's even look alike (16 hex
 *  digits), so nothing can tell them apart while Ithmo runs. The types do: Copy on
 *  Received handed a transfer's id to a command that looks among History's, for
 *  every file, and it compiled.
 *
 *  They get their kind once, where the core's data comes in (`core/bridge.ts`). */
declare const kind: unique symbol
type Id<Kind extends string, Raw = string> = Raw & { readonly [kind]: Kind }

/** A computer: this one or another. */
export type DeviceId = Id<'device'>
/** One transfer, while it's on screen. */
export type TransferId = Id<'transfer'>
/** One line in History. Not its transfer's id. */
export type HistoryId = Id<'history'>
/** One thing on the Shelf. */
export type ShelfId = Id<'shelf'>
/** One thing in the clipboard's list. */
export type ClipId = Id<'clip', number>
/** One delivery waiting for its turn. */
export type NextId = Id<'next', number>

/** For what makes ids up itself: the browser preview, tests and stored settings. */
export const deviceId = (raw: string) => raw as DeviceId
export const transferId = (raw: string) => raw as TransferId
export const historyId = (raw: string) => raw as HistoryId
export const shelfId = (raw: string) => raw as ShelfId
export const clipId = (raw: number) => raw as ClipId
export const nextId = (raw: number) => raw as NextId
