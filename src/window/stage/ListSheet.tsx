import { Key } from '../../components/Key/Key'
import { Sheet } from '../../components/Sheet/Sheet'
import type { ListedItem } from '../../engine/types'
import s from './Stage.module.css'

/** A card that names items of a delivery, with what there is to say about each */
export function ListSheet({ name, title, items, total, onClose }: { name: string; title: string; items: ListedItem[]; total: number; onClose: () => void }) {
  return (
    <Sheet
      name={name}
      title={title}
      onClose={onClose}
      keys={
        <Key variant="ink" onClick={onClose}>
          Done
        </Key>
      }
    >
      <ul className={s.listed} tabIndex={0} aria-label={title}>
        {items.map((i, n) => (
          <li key={n}>
            <span className={s.listedPath}>{i.path}</span>
            <span className={s.listedWhy}>{i.why}</span>
          </li>
        ))}
        {total > items.length && <li className={s.listedWhy}>…and {total - items.length} more</li>}
      </ul>
    </Sheet>
  )
}
