/* Files added while a send is under way go with it (Mission 11 §3.2): one row
   above the keys, always in the same place, instead of a list and another
   Send. Dropping them anywhere on the window does the same, and so do the menu
   bar and "Send with Ithmo". A short window has a + beside the keys instead. */
import { FilePlusIcon, FolderPlusIcon } from '@phosphor-icons/react'
import { Key } from '../../components/Key/Key'
import { usePortal } from '../../engine/context'
import { AddMenu } from './AddMenu'
import t from './Transfer.module.css'

const LABEL = 'Add to this send'

export function AddRow({ disabled }: { disabled?: boolean }) {
  const { world, dispatch } = usePortal()
  return (
    <div className={t.addRow} data-over={world.dragOver ? '' : undefined} role="group" aria-label={LABEL}>
      <span className={t.addWords}>{LABEL}</span>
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
