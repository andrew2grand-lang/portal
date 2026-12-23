/* Two or three places to choose from, each a picture with its name (Mission 11 §4.5, §8.2, ref 12).
   One is always chosen. Short of room (`data-room="tight"` on what they stand in), the picture
   stands beside the name, without the second line; three of them have it above the name. */
import { useRef } from 'react'
import type { KeyboardEvent } from 'react'
import { CheckIcon } from '@phosphor-icons/react'
import { Spinner } from '../Spinner/Spinner'
import { PlaceArt } from './PlaceArt'
import type { Art } from './PlaceArt'
import s from './Places.module.css'

export interface PlaceOption<T extends Art> {
  value: T
  title: string
  sub: string
}

interface PlacesProps<T extends Art> {
  /** Names the group for assistive tech, as the question over it does */
  label: string
  value: T
  options: PlaceOption<T>[]
  onChange: (value: T) => void
  /** What was chosen is still on its way there */
  busy?: boolean
}

export function Places<T extends Art>({ label, value, options, onChange, busy }: PlacesProps<T>) {
  const cards = useRef<(HTMLButtonElement | null)[]>([])
  const onKeyDown = (e: KeyboardEvent, index: number) => {
    const step = e.key === 'ArrowRight' || e.key === 'ArrowDown' ? 1 : e.key === 'ArrowLeft' || e.key === 'ArrowUp' ? -1 : 0
    if (!step) return
    e.preventDefault()
    const next = (index + step + options.length) % options.length
    onChange(options[next].value)
    cards.current[next]?.focus()
  }
  return (
    <div className={s.places} role="radiogroup" aria-label={label} data-n={options.length}>
      {options.map((o, i) => {
        const chosen = o.value === value
        return (
          <button
            key={o.value}
            ref={(el) => {
              cards.current[i] = el
            }}
            type="button"
            role="radio"
            aria-checked={chosen}
            aria-label={o.title}
            aria-description={o.sub}
            tabIndex={chosen ? 0 : -1}
            className={s.place}
            onClick={() => onChange(o.value)}
            onKeyDown={(e) => onKeyDown(e, i)}
          >
            <PlaceArt of={o.value} />
            <span className={s.words}>
              <span className={s.title}>{o.title}</span>
              <span className={s.sub}>{o.sub}</span>
            </span>
            {chosen && (
              <span className={s.tick} data-busy={busy ? '' : undefined} aria-hidden>
                <CheckIcon weight="bold" />
                {busy && (
                  <span className={s.working}>
                    <Spinner size={11} />
                  </span>
                )}
              </span>
            )}
          </button>
        )
      })}
    </div>
  )
}
