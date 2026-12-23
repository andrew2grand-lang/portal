/* The pop-up as it's drawn (Mission 11 §7.1, ref 11): one shape that grows from its middle and its
   lower edge, from small to open, with everything on it at its place all along. `at` says how far
   open it is (0 to 1); the sizes between are the stylesheet's. Popup.tsx moves it. */
import { Fragment } from 'react'
import type { ReactNode, Ref } from 'react'
import { XIcon } from '@phosphor-icons/react'
import { AnimatePresence, motion, useIsPresent } from 'motion/react'
import type { MotionStyle, MotionValue } from 'motion/react'
import { FileName } from '../components/FileName/FileName'
import { NewsIcon } from '../components/NewsIcon/NewsIcon'
import type { CoreMessage } from '../core/bridge'
import type { PopupPress } from '../core/popup'
import { APP_NAME } from '../platform'
import { pop } from '../styles/motion'
import { wholeTitle } from './popupLogic'
import type { Layout } from './popupLogic'
import s from './Popup.module.css'

type Moving = MotionValue<number> | number
/** Styles with numbers of the stylesheet's own among them (`--at`), which its types don't know */
const vars = (style: MotionStyle & Record<`--${string}`, Moving>): MotionStyle => style

interface Props {
  message: CoreMessage
  layout: Layout
  open: boolean
  /** How far open: 0 to 1 */
  at: Moving
  /** How wide it is small, and open (px) */
  small: Moving
  wide: Moving
  /** How much of its line and of its keys shows */
  line: Moving
  keys: Moving
  /** What the pointer is on, and what's pressed, where only the app knows of it */
  over?: PopupPress | null
  down?: PopupPress | null
  onPress(does: PopupPress): void
  /** Only seen while it fades: there's another one that's pressed */
  away?: boolean
  /** How it comes and goes */
  style?: MotionStyle
}

export function PopupShape({ message, layout, open, at, small, wide, line, keys, over, down, onPress, away, style }: Props) {
  const title = wholeTitle(message)
  const face = open ? 'card' : 'tap'
  return (
    <motion.div className={s.pop} data-popup="" data-open={open ? '' : undefined} inert={away} style={vars({ ...style, '--at': at, '--small': small, '--wide': wide })}>
      {/* The shape itself is a key, under everything else: no press can count for it and for one on it */}
      <button type="button" className={s.face} data-does={face} aria-label={open ? `Open ${APP_NAME}` : `${title}: more`} onClick={() => onPress(face)} />
      <div className={s.inside}>
        <div className={s.icon} data-part="icon" data-icon={message.icon} aria-hidden="true">
          <Words k={message.icon} className={s.drawing}>
            <NewsIcon icon={message.icon} />
          </Words>
        </div>
        <div className={s.words} data-part="words" aria-hidden="true">
          <Words k={title} className={`${s.title} ${s.titleWords}`} style={vars({ '--most': layout.title[0], '--most-open': layout.title[1] })}>
            <Title title={message.title} />
          </Words>
          <motion.div style={{ opacity: line }}>
            <Words k={message.line} className={`${s.line} ${s.lineWords}`} style={{ maxWidth: layout.line }}>
              <span className={s.cut} data-ellipsis="">
                {message.line}
              </span>
            </Words>
          </motion.div>
        </div>
        {hasKeys(message) && (
          <motion.div className={s.keys} data-part="keys" inert={!open} style={vars({ opacity: keys, '--keys-x': layout.keysX })}>
            <Words k={keysOf(message).join()} className={s.row}>
              {message.keys.map(({ does, label, main }) => (
                <button key={does} type="button" className={s.key} data-does={does} data-main={main ? '' : undefined} {...pointer(open, does, over, down)} onClick={() => onPress(does)}>
                  {label}
                </button>
              ))}
              {message.close && (
                <button type="button" className={s.close} data-does="close" aria-label="Close" {...pointer(open, 'close', over, down)} onClick={() => onPress('close')}>
                  <XIcon weight="bold" />
                </button>
              )}
            </Words>
          </motion.div>
        )}
      </div>
    </motion.div>
  )
}

const hasKeys = (message: CoreMessage) => message.keys.length > 0 || message.close
const keysOf = (message: CoreMessage) => [...message.keys.map((k) => k.label), message.close ? '×' : '']
const pointer = (open: boolean, does: PopupPress, over: Props['over'], down: Props['down']) => ({
  'data-hover': open && over === does ? '' : undefined,
  'data-down': open && down === does ? '' : undefined,
})

/** Words that change where they stand: the old ones fade while the new ones come, and what says the
    same as before stays as it is. `k` says when they're other words */
function Words({ k, ...rest }: { k: string; className: string; style?: MotionStyle; children: ReactNode }) {
  return (
    <AnimatePresence initial={false}>
      <Piece key={k} {...rest} />
    </AnimatePresence>
  )
}
function Piece({ className, style, children }: { className: string; style?: MotionStyle; children: ReactNode }) {
  // (a key on its way out can't be pressed)
  const present = useIsPresent()
  return (
    <motion.div className={className} style={style} data-going={present ? undefined : ''} initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }} transition={pop.words}>
      {children}
    </motion.div>
  )
}

/** Without room for all of it only the name gives way, in its middle: "The_Big_Kitchen….pdf arrived" */
function Title({ title: { name, words } }: { title: CoreMessage['title'] }) {
  if (!name) return <span className={s.after}>{words}</span>
  return (
    <>
      <FileName name={name} />
      <span className={s.after}>{` ${words}`}</span>
    </>
  )
}

/** The same words and keys with nothing to hold them back, never seen: they're measured before
    anything of the message shows (usePopupLayout.ts) */
export function PopupRuler({ message, ref }: { message: CoreMessage; ref: Ref<HTMLDivElement> }) {
  return (
    <div className={s.ruler} aria-hidden="true" ref={ref}>
      <span className={s.titleWords} data-ruler="title">
        <Title title={message.title} />
      </span>
      <span className={s.lineWords} data-ruler="line">
        {message.line}
      </span>
      {hasKeys(message) && (
        <span className={s.row} data-ruler="keys">
          {keysOf(message).map((label, i) => (
            <Fragment key={i}>{label === '×' ? <span className={s.close} /> : label && <span className={s.key}>{label}</span>}</Fragment>
          ))}
        </span>
      )}
    </div>
  )
}
