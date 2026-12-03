import raw from '../../../CHANGELOG.md?raw'
import { DownloadKeys } from '../components/Download'
import { Page } from './Page'

/** The app's own CHANGELOG.md (the release notes), read at build time */
const versions = raw
  .split(/^## /m)
  .slice(1)
  .map((part) => {
    const [head, ...lines] = part.split('\n')
    return {
      version: head.trim(),
      aside: lines.find((l) => l.startsWith('('))?.replace(/^\(|\)$/g, '') ?? null,
      notes: lines.filter((l) => l.startsWith('- ')).map((l) => l.slice(2)),
    }
  })

export function Changelog() {
  return (
    <Page>
      <main className="mx-auto max-w-[760px] px-5 pt-12 sm:px-8 sm:pt-20">
        <h1 className="prose-h">What’s new.</h1>
        <p className="lede mt-5">Every version, in plain words. Ithmo was called SeamDrop up to 0.5, and the older notes keep the name they had.</p>
        <ol className="mt-12 space-y-5">
          {versions.map((v, i) => (
            <li key={v.version} className="card px-6 py-6 sm:px-8 sm:py-7">
              <div className="flex items-center gap-3">
                <h2 className="text-[22px] font-[700] tracking-[-0.022em] tabular-nums">{v.version}</h2>
                {i === 0 && <span className="chip-version text-[var(--text-send)]">Latest</span>}
              </div>
              {v.aside && <p className="fine mt-1">{v.aside}</p>}
              <ul className="log-body mt-4 space-y-2">
                {v.notes.map((n) => (
                  <li key={n}>{n}</li>
                ))}
              </ul>
            </li>
          ))}
        </ol>
        <section className="mt-24" aria-label="Download">
          <DownloadKeys />
        </section>
      </main>
    </Page>
  )
}
