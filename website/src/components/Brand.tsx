/* The brand kit's own SVGs (brand/), inlined at build time: never "ithmo"
   typed in a font to stand for the logo. */
import lockup from '../../../brand/01-lockup/ithmo-lockup-black.svg?raw'
import mark from '../../../brand/02-mark/ithmo-mark-black.svg?raw'
import tray from '../../../brand/04-tray/tray-mark-white.svg?raw'
import appIcon from '../../../brand/05-app-icon/app-icon-dark.svg?raw'

type Props = { className?: string; label?: string }

function Svg({ svg, className, label }: Props & { svg: string }) {
  return label ? (
    <span className={className} role="img" aria-label={label} dangerouslySetInnerHTML={{ __html: svg }} />
  ) : (
    <span className={className} aria-hidden dangerouslySetInnerHTML={{ __html: svg }} />
  )
}

export const Lockup = (p: Props) => <Svg svg={lockup} {...p} />
export const Mark = (p: Props) => <Svg svg={mark} {...p} />
export const TrayMark = (p: Props) => <Svg svg={tray} {...p} />
export const AppIcon = (p: Props) => <Svg svg={appIcon} {...p} />
