import { motion, useReducedMotionConfig } from 'motion/react'
import type { HTMLMotionProps, Variants } from 'motion/react'
import type { ReactNode } from 'react'
import { spring } from '../../styles/motion'
import s from './Key.module.css'

export type KeyVariant = 'plain' | 'ink' | 'danger' | 'remove'
export type KeySize = 'sm' | 'md' | 'lg'

export interface KeyProps extends Omit<HTMLMotionProps<'button'>, 'children'> {
  /** plain: the white keycap. ink: the navy-black cap, for a screen's main
      action and Copy. danger: a plain cap in red, for what removes things
      everywhere (Clear Shelf). remove: a solid red cap with white words, for
      the second press, and for the answer that ends or deletes something
      (Mission 10 §5; Mission 12, items 9 and 41) */
  variant?: KeyVariant
  /** The blue/orange backlight under the cap: a screen's main action only */
  lit?: boolean
  /** One of a list's repeated keys (a row's Copy): in dark only the screen's
      main action is white, so a row's ink key takes the small dark cap
      (Mission 09 §8.1) */
  row?: boolean
  size?: KeySize
  /** Looks as if it couldn't be pressed, and can be: for a computer that has just come back, and isn't shown
      as there before it has stayed (Mission 12, item 21) */
  grey?: boolean
  icon?: ReactNode
  children?: ReactNode
}

/** How far the cap travels when pressed (px), per size: the skirt's height */
const travel: Record<KeySize, number> = { sm: 2, md: 3, lg: 3 }

/*
  Layer stack (bottom to top), each its own element:
    glow  the backlight spilling onto the surface (lit only)
    drop  soft cast shadow, compresses on press
    base  the key's skirt, the "height" you see below the cap
    cap   travels down onto the base when pressed
      face  bevelled top surface: icon + label
*/
const dropVariants: Variants = {
  rest: { opacity: 1, transition: spring.release },
  pressed: { opacity: 0.35, transition: spring.press },
}

export function Key({ variant = 'plain', lit = false, row = false, size = 'md', grey = false, icon, children, className, type = 'button', disabled, ...rest }: KeyProps) {
  // Reduced motion (the OS, or the dev panel): no travel; the face darkens instead
  const reduced = useReducedMotionConfig()
  const capVariants: Variants = {
    rest: { y: 0, transition: spring.release },
    pressed: { y: travel[size], transition: spring.press },
  }
  return (
    <motion.button
      type={type}
      className={className ? `${s.key} ${className}` : s.key}
      data-variant={variant}
      data-lit={lit ? '' : undefined}
      data-row={row ? '' : undefined}
      data-size={size}
      data-icon-only={children ? undefined : ''}
      data-still={reduced ? '' : undefined}
      data-grey={grey && !disabled ? '' : undefined}
      disabled={disabled}
      // (Motion gives it a place on Tab's way only when it moves, and a web view may pass over a button without one)
      tabIndex={0}
      initial={false}
      animate="rest"
      whileTap={disabled || reduced ? undefined : 'pressed'}
      {...rest}
    >
      {lit && <span className={s.glow} aria-hidden />}
      <motion.span className={s.drop} variants={dropVariants} aria-hidden />
      <span className={s.base} aria-hidden />
      <motion.span className={s.cap} variants={capVariants}>
        <span className={s.face}>
          {icon && (
            <span className={s.icon} aria-hidden>
              {icon}
            </span>
          )}
          {children && <span className={s.label}>{children}</span>}
        </span>
      </motion.span>
    </motion.button>
  )
}
