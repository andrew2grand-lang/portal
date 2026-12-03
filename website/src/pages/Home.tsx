import { DownloadKeys } from '../components/Download'
import { Features } from '../components/Features'
import { Hero } from '../components/Hero'
import { Page } from './Page'

/* The headline: three options were written; the first is the one shown.
     1. AirDrop, finally for Windows and Mac.          (chosen: says it all in five words)
     2. Your Mac and your PC, finally on speaking terms.
     3. Mac to PC in seconds. No cloud in between.                                         */
export function Home() {
  return (
    <Page>
      <main>
        <section className="mx-auto max-w-[1100px] px-5 pt-12 text-center sm:px-8 sm:pt-20 lg:pt-24">
          <h1 className="headline">
            AirDrop, <span className="highlight">finally</span> for Windows and&nbsp;Mac.
          </h1>
          <p className="lede mx-auto mt-6 max-w-[34ch] sm:mt-7">
            Ithmo sends files, your clipboard and notes between a Mac and a PC on the same network. Direct, private and free.
          </p>
          <div className="mt-10 sm:mt-11">
            <DownloadKeys />
          </div>
        </section>
        <Hero />
        <div className="mt-28 sm:mt-36">
          <Features />
        </div>
        <section className="mt-28 px-5 sm:mt-36" aria-label="Download">
          <DownloadKeys id="download" note="systems" />
        </section>
      </main>
    </Page>
  )
}
