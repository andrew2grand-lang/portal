/* The core's messages (`crates/portal-core/src/news.rs`) while Ithmo is in front (Mission 11 §7.2): the words
   and keys of its pop-up, in the note in the window. Only good news with nothing to press ("Clipboard sent",
   "3gb.bin sent" while another page is open) is a line in the window's foot. */
import type { NoteWords } from '../engine/noteWords'
import type { Said } from '../engine/types'
import type { CoreMessage, CoreNewsKind } from './bridge'

/** There's one clipboard and one Shelf: news about it takes the place of older news, the core's or the window's
    own. The other kinds are their own */
const ABOUT: Partial<Record<CoreNewsKind, string>> = { not_shared: 'clipboard', clipboard_not_sent: 'clipboard', not_synced: 'clipboard', shelf_full: 'shelf' }

export function fromCore(id: number, m: CoreMessage): { note: NoteWords } | { said: Omit<Said, 'at'> } {
  if (m.kind === 'clipboard_sent' || (m.kind === 'sent' && !m.keys.length)) {
    const title = [m.title.name, m.title.words].filter(Boolean).join(' ')
    return { said: { text: `${title} ${m.line.charAt(0).toLowerCase()}${m.line.slice(1)}` } }
  }
  return {
    note: {
      kind: ABOUT[m.kind] ?? m.kind,
      icon: m.icon,
      title: m.title,
      line: m.line,
      keys: m.keys.map(({ does, label, main }) => ({ label, main, does: { type: 'core', does } })),
      failed: m.icon === 'warn',
      core: id,
    },
  }
}
