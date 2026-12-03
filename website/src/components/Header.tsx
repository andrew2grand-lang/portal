import { ChatCircleTextIcon, DownloadSimpleIcon, SparkleIcon } from '@phosphor-icons/react/dist/ssr'
import { RELEASES_URL } from '../site'
import { Lockup } from './Brand'
import { KeyCap } from './KeyCap'

export function Header() {
  return (
    <header className="mx-auto flex h-[76px] max-w-[var(--page-max)] items-center justify-between px-5 sm:px-8">
      <a href="/" className="logo -m-2 block h-[42px] p-2 [&_svg]:h-full [&_svg]:w-auto [&_g]:fill-current" aria-label="Ithmo, home">
        <Lockup className="block h-full" />
      </a>
      <nav className="flex items-center gap-1 sm:gap-2" aria-label="Site">
        <a className="nav-link max-sm:w-9 max-sm:justify-center max-sm:px-0" href="/faq/" aria-label="FAQs">
          <ChatCircleTextIcon weight="bold" aria-hidden />
          <span className="max-sm:sr-only">FAQs</span>
        </a>
        <a className="nav-link max-sm:w-9 max-sm:justify-center max-sm:px-0" href="/changelog/" aria-label="Changelog">
          <SparkleIcon weight="bold" aria-hidden />
          <span className="max-sm:sr-only">Changelog</span>
        </a>
        <KeyCap href={RELEASES_URL} size="sm" className="ml-2" icon={<DownloadSimpleIcon weight="bold" aria-hidden />}>
          Download
        </KeyCap>
      </nav>
    </header>
  )
}
