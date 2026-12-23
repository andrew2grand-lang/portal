/* A name on one line, shortened in its middle where there's no room for it, so
   that its end, and with it its type, can still be read:
   "The_Big_Kitchen_Ren…_Quote_2027.pdf" */
import { splitName } from './splitName'
import s from './FileName.module.css'

interface Props {
  name: string
  className?: string
  title?: string
  /** How many letters stay before the type */
  before?: number
  'data-state'?: string
}

export function FileName({ name, className, title = name, before, ...rest }: Props) {
  const [head, tail] = splitName(name, before)
  return (
    <span className={className ? `${s.name} ${className}` : s.name} title={title} {...rest}>
      <span className={s.head} data-ellipsis="">
        {head}
      </span>
      <span className={s.tail}>{tail}</span>
    </span>
  )
}
