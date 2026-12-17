import type { ReactNode } from 'react'
import { MinusIcon, SquareIcon, XIcon } from '@phosphor-icons/react'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { TitleBrand } from '../components/TitleBrand/TitleBrand'

import type { Side } from '../engine/types'
import { APP_NAME } from '../platform'
import s from './AppWindow.module.css'
import { usePortal } from '../engine/context'

interface AppWindowProps {
  side: Side
  /** Sits in the shell, around the window edge */
  glow?: ReactNode
  /** A real OS window (Tauri): the OS draws the frame, the HTML chrome turns live */
  native?: boolean
  /** A small control in the title bar (settings) */
  accessory?: ReactNode
  /** No brand in the title bar (the welcome's large tile stands for it) */
  bare?: boolean
  children: ReactNode
}

/** One app window with OS-native chrome. Same brand, each OS's conventions. */
export function AppWindow({ side, glow, native = false, accessory, bare = false, children }: AppWindowProps) {
  const { world } = usePortal()
  return (
    <section
      className={s.shell}
      data-os={side}
      data-native={native ? '' : undefined}
      data-bare={bare ? '' : undefined}
      aria-label={native ? APP_NAME : `${APP_NAME} on ${world.me.name}`}
    >
      {glow}
      <div className={s.window}>
        {side === 'mac' ? (
          <MacTitlebar native={native} accessory={accessory} bare={bare} />
        ) : (
          <WinTitlebar native={native} accessory={accessory} bare={bare} />
        )}
        <div className={s.body}>{children}</div>
      </div>
    </section>
  )
}

/* macOS: traffic lights top-left, the mark and the name centred. In the app
   the OS draws the real traffic lights over this bar (overlay title bar). */
function MacTitlebar({ native, accessory, bare }: { native: boolean; accessory?: ReactNode; bare: boolean }) {
  return (
    <header className={s.macBar} data-tauri-drag-region={native ? '' : undefined}>
      {!native && (
        <span className={s.traffic} aria-hidden>
          <span data-light="close" />
          <span data-light="minimise" />
          <span data-light="zoom" />
        </span>
      )}
      {/* The brand kit's lockup or mark (src/brand.ts), never the name set in a font */}
      <span className={s.macTitle} data-tauri-drag-region={native ? '' : undefined}>
        {!bare && <TitleBrand />}
      </span>
      {accessory && <span className={s.macAccessory}>{accessory}</span>}
    </header>
  )
}

/* Windows: the small Ithmo mark + the name on the left, caption buttons
   top-right. In the app the window is undecorated and these buttons drive it. */
function WinTitlebar({ native, accessory, bare }: { native: boolean; accessory?: ReactNode; bare: boolean }) {
  const drag = native ? '' : undefined
  return (
    <header className={s.winBar} data-tauri-drag-region={drag}>
      {/* The brand kit's lockup or mark (src/brand.ts), never the name set in a font */}
      <span className={s.winIcon} data-tauri-drag-region={drag}>
        {!bare && <TitleBrand />}
      </span>
      {accessory && <span className={s.winAccessory}>{accessory}</span>}
      {native ? (
        <span className={s.captions}>
          <button type="button" aria-label="Minimise" onClick={() => void getCurrentWindow().minimize()}>
            <MinusIcon weight="light" />
          </button>
          <button type="button" aria-label="Maximise" onClick={() => void getCurrentWindow().toggleMaximize()}>
            <SquareIcon weight="light" />
          </button>
          <button type="button" aria-label="Close" data-close onClick={() => void getCurrentWindow().close()}>
            <XIcon weight="light" />
          </button>
        </span>
      ) : (
        <span className={s.captions} aria-hidden>
          <span>
            <MinusIcon weight="light" />
          </span>
          <span>
            <SquareIcon weight="light" />
          </span>
          <span data-close>
            <XIcon weight="light" />
          </span>
        </span>
      )}
    </header>
  )
}
