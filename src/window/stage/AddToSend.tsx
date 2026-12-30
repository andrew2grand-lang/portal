/* Files added while a send is under way go with it (Mission 11 §3.2): one row
   above the keys, always in the same place, instead of a list and another
   Send. Dropping them anywhere on the window does the same, and so do the menu
   bar and "Send with Ithmo". A short window has a + beside the keys instead. */
import { FilePlusIcon, FolderPlusIcon } from '@phosphor-icons/react'
import { Key } from '../../components/Key/Key'
import { usePortal } from '../../engine/context'
import { shownTargets } from '../../engine/views'
import { AddMenu } from './AddMenu'
import t from './Transfer.module.css'

const LABEL = 'Add to this send'

/** `several`: there's more than one under way, and what's added goes to the chosen computers, whatever goes there now */
export function AddRow({ disabled, several }: { disabled?: boolean; several?: boolean }) {
  const { world, dispatch } = usePortal()
  const { to, busy } = shownTargets(world)
  const all = [...to, ...busy]
  const label = !several || !all.length ? LABEL : `Send more to ${all.length > 1 ? `${all.length} computers` : all[0].name}`
  // (a name can be longer than the row)
  const words = several && all.length === 1 ? 'Send more' : label
  return (
    <div className={t.addRow} data-over={world.dragOver ? '' : undefined} role="group" aria-label={label}>
      <span className={t.addWords}>{words}</span>
      <Key size="sm" icon={<FilePlusIcon />} disabled={disabled} onClick={() => dispatch({ type: 'pickFiles' })}>
        Files
      </Key>
      <Key size="sm" icon={<FolderPlusIcon />} disabled={disabled} onClick={() => dispatch({ type: 'pickFiles', folders: true })}>
        Folder
      </Key>
    </div>
  )
}

/** The same as one key, beside Cancel and Pause */
export function AddKey({ disabled }: { disabled?: boolean }) {
  return <AddMenu label={LABEL} size="md" disabled={disabled} />
}
