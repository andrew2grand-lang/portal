/* What must not compile (Mission 11 §1.3). `tsc -b` checks this file: each line
   below an "expect-error" has to be an error, and the check fails when it isn't
   one any more. Nothing imports it. */
import type { Action, HistoryEntry, Peer, Session, ShelfItem } from './types'

declare const session: Session
declare const entry: HistoryEntry
declare const peer: Peer
declare const shelf: ShelfItem
declare function dispatch(a: Action): void

// The right kinds
dispatch({ type: 'copyReceived', id: session.id })
dispatch({ type: 'historySendAgain', id: entry.id })
dispatch({ type: 'pair', id: peer.id })
dispatch({ type: 'shelfCopy', id: shelf.id })

// How Copy on Received failed for every file, the other way round now: a
// transfer's own command, and an id from History
// @ts-expect-error a History entry's id isn't its transfer's
dispatch({ type: 'copyReceived', id: entry.id })
// @ts-expect-error a transfer isn't an entry in History
dispatch({ type: 'historySendAgain', id: session.id })
// @ts-expect-error a transfer isn't a computer
dispatch({ type: 'removePeer', id: session.id })
// @ts-expect-error a computer isn't a transfer
dispatch({ type: 'cancel', id: session.peer })
// @ts-expect-error a thing on the Shelf isn't a computer
dispatch({ type: 'setYours', id: shelf.id, yours: true })
// @ts-expect-error plain text is no id until something says which kind
dispatch({ type: 'pause', id: '0000000000a1b2c3' })
