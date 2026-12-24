import { usePortal } from '../../engine/context'
import { beginKeeping, endKeeping, tooLong, useWriting } from '../../engine/shelfNote'
import type { Kept, Note } from '../../engine/shelfNote'

/** What's too long for the Shelf can go to the chosen computers as a file. Never a private one: it would lie there,
    and here, for everybody to read. `can`: the key for it stands in the main key's place; `going`: it's on its way */
export function useAsFile(note: Note | null, what: Kept = 'note') {
  const { dispatch } = usePortal()
  const { asFile } = useWriting()
  const can = !!note && !note.private && tooLong(note.text)
  const going = can && !!asFile?.going && asFile.text === note.text
  const send = () => {
    if (can && !going && beginKeeping(what)) dispatch({ type: 'sendNoteAsFile', text: note.text, what, answered: () => endKeeping(what) })
  }
  return { can, going, send }
}
