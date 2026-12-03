import { GithubLogoIcon } from '@phosphor-icons/react/dist/ssr'
import { GITHUB_URL, RELEASES_URL } from '../site'
import { Lockup } from './Brand'
import { KeyCap } from './KeyCap'

export function Footer() {
  return (
    <footer className="mt-28 overflow-hidden sm:mt-36">
      <div className="flex justify-center">
        <KeyCap href={GITHUB_URL} size="sm" label="Ithmo on GitHub" external icon={<GithubLogoIcon weight="bold" aria-hidden />} />
      </div>
      <nav className="fine mt-6 flex justify-center gap-5" aria-label="More">
        <a className="hover:text-[var(--page-ink)]" href="/faq/">
          FAQs
        </a>
        <a className="hover:text-[var(--page-ink)]" href="/changelog/">
          Changelog
        </a>
        <a className="hover:text-[var(--page-ink)]" href={RELEASES_URL}>
          All downloads
        </a>
      </nav>
      {/* The lockup, huge and faded: its top two thirds, fading out */}
      <div className="foot-mark mx-auto mt-10 aspect-[6514/1400] max-w-[1120px] px-5 sm:px-8" aria-hidden>
        <Lockup />
      </div>
    </footer>
  )
}
