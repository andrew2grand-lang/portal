/* Where files go, and the key that chooses another folder: the same bar on Received, under the
   three pictures of the first question, and in Settings (Mission 12 §16, ref 06). The path stands
   here once, as the folder only. The key opens the system's own picker, which can make a new one. */
import type { ReactNode } from 'react'
import { FolderIcon } from '@phosphor-icons/react'
import { FileName } from '../../components/FileName/FileName'
import { Key } from '../../components/Key/Key'
import { usePortal } from '../../engine/context'
import type { TransferId } from '../../engine/ids'
import { useSide } from '../WindowContext'
import s from './Stage.module.css'
import { goTo } from './where'

/** `id`: on Received, the delivery that goes there, too. `children`: more keys, before that one */
export function FolderBar({ id, children }: { id?: TransferId; children?: ReactNode }) {
  const { world, dispatch } = usePortal()
  const side = useSide()
  const st = world.settings
  return (
    <div className={s.folderBar} data-folder-bar="">
      <FolderIcon aria-hidden />
      <div className={s.folderBarText} role="status">
        <p className={s.folderBarLine}>
          <span>Files go to </span>
          <FileName name={goTo(st.receiveDir, side)} title={st.receiveDir} before={8} className={s.folderBarName} />
        </p>
        {st.receiveMode === 'numbered' && <p className={s.folderBarSub}>A new folder in it each time</p>}
      </div>
      {children}
      <Key size="sm" onClick={() => dispatch({ type: 'chooseReceiveDir', id })}>
        {st.receiveChosen ? 'Change…' : 'Choose a folder…'}
      </Key>
    </div>
  )
}
