import { DownloadSimpleIcon } from '@phosphor-icons/react/dist/ssr'
import { RELEASES_URL } from '../site'
import { feedWords, useFeed } from '../lib/feed'
import { KeyCap } from './KeyCap'

/** The two keys: Mac (ink, backlit) and Windows (white). No OS logos (the
    brand commitments in PRODUCT.md): a download arrow on both. */
export function DownloadKeys({ id, note }: { id?: string; note?: 'version' | 'systems' }) {
  const feed = useFeed()
  return (
    <div id={id} className="flex flex-col items-center">
      <div className="flex w-full flex-col items-center justify-center gap-3 xs:w-auto xs:flex-row xs:gap-4">
        <KeyCap href={RELEASES_URL} variant="ink" lit size="lg" className="w-full max-w-[320px] xs:w-auto" icon={<DownloadSimpleIcon weight="bold" aria-hidden />}>
          Download for Mac
        </KeyCap>
        <KeyCap href={RELEASES_URL} size="lg" className="w-full max-w-[320px] xs:w-auto" icon={<DownloadSimpleIcon weight="bold" aria-hidden />}>
          Download for Windows
        </KeyCap>
      </div>
      <p className="fine mt-6 min-h-[1.4em]">{note === 'systems' ? 'macOS 11+ · Windows 10/11' : feedWords(feed)}</p>
    </div>
  )
}
