import { CheckIcon } from '@phosphor-icons/react'
import { Key } from './Key'
import type { KeyProps } from './Key'
import s from './Key.module.css'

/** A key that answers in place (Mission 11 §4.2): for a moment its words
    become what it did, with a tick. Both words are always laid out, one over
    the other, so the key never changes its width. */
export function AnswerKey({ done, said, icon, children, ...rest }: Omit<KeyProps, 'children'> & { done: boolean; said: string; children: string }) {
  return (
    // (no box around them: a row sizes its keys as its own children)
    <>
      <Key icon={done ? <CheckIcon weight="bold" /> : icon} {...rest}>
        <span className={s.words}>
          <span aria-hidden={done || undefined}>{children}</span>
          <span aria-hidden={!done || undefined}>{said}</span>
        </span>
      </Key>
      <span className="sr-only" role="status">
        {done ? said : ''}
      </span>
    </>
  )
}
