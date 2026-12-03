/* The app's keycap (src/components/Key), rebuilt in CSS for the page: a
   skirt below and a cap that travels down when pressed and springs back
   (site.css .key). Ink for the main action, with the blue and orange
   backlight; white for the rest. Squircle corners. */
import type { ReactNode } from 'react'
import { squircle } from '../lib/squircle'

const corner = { sm: squircle(10), md: squircle(15), lg: squircle(16) }

interface Props {
  href: string
  variant?: 'ink' | 'plain'
  lit?: boolean
  size?: 'sm' | 'md' | 'lg'
  icon?: ReactNode
  children?: ReactNode
  label?: string
  className?: string
  external?: boolean
}

export function KeyCap({ href, variant = 'plain', lit = false, size = 'md', icon, children, label, className, external }: Props) {
  const ref = corner[size]
  return (
    <a
      href={href}
      className={className ? `key ${className}` : 'key'}
      data-variant={variant}
      data-lit={lit ? '' : undefined}
      data-size={size}
      data-icon-only={children ? undefined : ''}
      aria-label={label}
      {...(external ? { target: '_blank', rel: 'noopener' } : {})}
    >
      {lit && <span className="key-glow" aria-hidden />}
      <span className="key-drop" aria-hidden />
      <span className="key-base" aria-hidden ref={ref} />
      <span className="key-cap">
        <span className="key-face" ref={ref}>
          {icon}
          {children && <span>{children}</span>}
        </span>
      </span>
    </a>
  )
}
