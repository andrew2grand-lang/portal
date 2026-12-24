/* ⌘C, Ctrl+C and cut in a private note (Mission 11 §6). A copy the web view makes is one like any other: it would
   stand in Recent, go to the other computers and stay in Windows' clipboard history, though the lock beside the
   text says "never in clipboard history". So the core puts the words there, with the marks that Copy gives them. */
import type { ClipboardEvent } from 'react'
import { usePortal } from '../../engine/context'

export function usePrivateCopy(isPrivate: boolean) {
  const { dispatch } = usePortal()
  const take = (e: ClipboardEvent<HTMLTextAreaElement>) => {
    const field = e.currentTarget
    const [from, to] = [field.selectionStart, field.selectionEnd]
    const words = field.value.slice(from, to)
    // Nothing selected: the browser does nothing either (an empty copy would clear the clipboard)
    if (!isPrivate || !words) return
    e.preventDefault()
    const cut = e.type === 'cut'
    dispatch({
      type: 'copyPrivate',
      text: words,
      // Cut goes only once the words are safe: another app may hold the clipboard. (As the browser deletes:
      // it can be undone, and the page hears of it)
      answered: () => {
        if (!cut || document.activeElement !== field || field.value.slice(from, to) !== words) return
        field.setSelectionRange(from, to)
        document.execCommand('delete')
      },
    })
  }
  return { onCopy: take, onCut: take }
}
