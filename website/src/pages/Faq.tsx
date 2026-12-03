import type { ReactNode } from 'react'
import { PlusIcon } from '@phosphor-icons/react/dist/ssr'
import { DownloadKeys } from '../components/Download'
import { Page } from './Page'

const QA: [string, ReactNode][] = [
  [
    'What is Ithmo?',
    'A small app for Mac and Windows that moves files, folders, your clipboard and notes between your computers on the same network. Think AirDrop, but between a Mac and a PC.',
  ],
  [
    'How do I start?',
    'Install Ithmo on both computers and open it on each. They find each other on the network; press Pair on one and type the six-digit code the other shows. You do this once.',
  ],
  [
    'Does anything go through the internet?',
    'No. Ithmo connects your two computers directly, over Wi-Fi or a computer plugged into the router. There’s no account, no cloud and no server in between.',
  ],
  [
    'Is it secure?',
    'Every connection is encrypted (TLS 1.3), and only computers you’ve paired with a code can connect. Every file is checked when it lands, so what arrives is exactly what was sent.',
  ],
  [
    'What if the connection drops halfway?',
    'The transfer pauses and picks up where it stopped as soon as the computers see each other again, also after sleep or a restart. You can pause and resume it yourself too, from either computer.',
  ],
  [
    'What’s the Shelf?',
    'A place for text you want on hand on your other computers: an address, a command, a key. You choose which computers share it, and text sent as private stays out of clipboard history.',
  ],
  [
    'Which systems does it run on?',
    'macOS 11 Big Sur and later (one app for Apple Silicon and Intel), and Windows 10 and 11 on x64. Windows 11 on ARM runs the x64 app through its built-in emulation.',
  ],
  ['Is it free?', 'Yes. Ithmo is in public beta, and sending files, folders, the clipboard and the Shelf is free.'],
  [
    'How do updates work?',
    <>
      Ithmo keeps itself up to date. It restarts only when you say so, and never during a transfer. What changed is in the <a href="/changelog/">changelog</a>.
    </>,
  ],
]

export function Faq() {
  return (
    <Page>
      <main className="mx-auto max-w-[760px] px-5 pt-12 sm:px-8 sm:pt-20">
        <h1 className="prose-h">Questions, answered.</h1>
        <div className="card mt-10 divide-y divide-[var(--divider)] sm:mt-12">
          {QA.map(([q, a], i) => (
            <details key={q} className="qa group" open={i === 0}>
              <summary className="flex items-center justify-between gap-6 px-6 py-5 text-[17px] font-[600] tracking-[-0.014em] sm:px-7">
                {q}
                <PlusIcon weight="bold" className="h-[18px] w-[18px] flex-none text-[var(--page-ink-3)]" aria-hidden />
              </summary>
              <p className="qa-body -mt-1 px-6 pb-6 sm:px-7">{a}</p>
            </details>
          ))}
        </div>
        <section className="mt-24" aria-label="Download">
          <DownloadKeys />
        </section>
      </main>
    </Page>
  )
}
