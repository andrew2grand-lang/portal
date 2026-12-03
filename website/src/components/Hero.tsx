/* The hero: the product, live. A desktop with two screens, a Mac's and a
   PC's, each running the real Ithmo window: the app's own components
   against its mock core (src/dev/mockCore.ts), one iframe per computer
   (hero/index.html). The two mock cores are linked, so what one window
   sends arrives in the other.

   The iframes start after the page's first paint, when the browser is
   idle. Until each window has painted, a still outline of it holds its
   place, so nothing moves. */
import { useEffect, useRef, useState } from 'react'
import type { ReactNode } from 'react'
import { CursorIcon, FolderSimpleIcon, GlobeSimpleIcon, HandTapIcon, MagnifyingGlassIcon, WifiHighIcon } from '@phosphor-icons/react/dist/ssr'
import { whenIdle } from '../lib/idle'
import { squircle } from '../lib/squircle'
import { AppIcon, TrayMark } from './Brand'
import { Wallpaper } from './Wallpaper'

type Os = 'mac' | 'win'
type Moment = 'start' | 'sending' | 'done' | 'clipboard' | 'clipsync'

const deskCorner = squircle(40)
const iconCorner = squircle(9)

/** Fits each window into its screen: scaled down, never up */
const fitter =
  typeof ResizeObserver === 'undefined'
    ? null
    : new ResizeObserver((entries) => {
        for (const { target } of entries) {
          const stage = target as HTMLElement
          const win = stage.firstElementChild as HTMLElement | null
          if (!win) continue
          const side = Math.max(12, Math.min(40, stage.clientWidth * 0.05))
          const fit = Math.min(1, (stage.clientWidth - side * 2) / win.offsetWidth, (stage.clientHeight - 28) / win.offsetHeight)
          win.style.setProperty('--fit', fit.toFixed(4))
        }
      })

function fitRef(stage: HTMLElement | null) {
  if (!stage || !fitter) return
  fitter.observe(stage)
  return () => fitter.unobserve(stage)
}


export function Hero() {
  const [src, setSrc] = useState<Record<Os, string> | null>(null)
  const [ready, setReady] = useState<Record<Os, boolean>>({ mac: false, win: false })
  const [moment, setMoment] = useState<Moment>('start')
  const [front, setFront] = useState<Os>('mac')
  const track = useRef<HTMLDivElement>(null)
  const roomRef = useRef('')

  useEffect(() => {
    // One room per visit: the two windows talk on it, and only to each other
    const room = Math.random().toString(36).slice(2, 10)
    // The Mac's window first; the PC's once it has painted, from the cache
    const boot = () => setSrc({ mac: `/hero/?os=mac&room=${room}`, win: '' })
    roomRef.current = room
    const start = () => whenIdle(boot)
    if (document.readyState === 'complete') start()
    else window.addEventListener('load', start, { once: true })

    const onMessage = (e: MessageEvent) => {
      if (e.origin !== location.origin || e.data?.type !== 'ithmo-hero') return
      const { os, event } = e.data as { os: Os; event: string }
      if (event === 'ready') {
        setReady((r) => ({ ...r, [os]: true }))
        if (os === 'mac') setSrc((s) => s && { ...s, win: `/hero/?os=win&room=${roomRef.current}` })
      }
      if (event === 'sending') {
        setMoment('sending')
        // Phones show one screen at a time: go and watch it land
        window.setTimeout(() => show(os === 'mac' ? 'win' : 'mac'), 900)
      }
      if (event === 'done') setMoment('done')
      if (event === 'clipboard') setMoment('clipboard')
      if (event === 'clipsync') setMoment('clipsync')
    }
    window.addEventListener('message', onMessage)
    return () => {
      window.removeEventListener('load', start)
      window.removeEventListener('message', onMessage)
    }
  }, [])

  /** Phones: scroll the desk to one screen */
  function show(os: Os) {
    const t = track.current
    if (!t || t.scrollWidth <= t.clientWidth + 1) return
    const still = matchMedia('(prefers-reduced-motion: reduce)').matches
    t.scrollTo({ left: os === 'win' ? t.scrollWidth : 0, behavior: still ? 'auto' : 'smooth' })
  }

  return (
    <section aria-label="Ithmo, live: a Mac and a PC" className="hero mx-auto mt-14 max-w-[1240px] px-4 sm:mt-20 sm:px-8">
      <div className="desk desk-enter">
        <div className="relative overflow-hidden rounded-[var(--desk-radius)]" ref={deskCorner}>
          <Wallpaper />
          <div
            ref={track}
            className="desk-track flex h-[var(--desk-h)] overflow-x-auto md:grid md:grid-cols-2 md:overflow-visible"
            onScroll={(e) => {
              const t = e.currentTarget
              setFront(t.scrollLeft > (t.scrollWidth - t.clientWidth) / 2 ? 'win' : 'mac')
            }}
          >
            <Screen os="mac" src={src?.mac || undefined} ready={ready.mac}>
              <MenuBar />
            </Screen>
            <Screen os="win" src={src?.win || undefined} ready={ready.win}>
              <Taskbar />
            </Screen>
          </div>
          <span className="desk-seam pointer-events-none absolute inset-y-0 left-1/2 w-px max-md:hidden" aria-hidden />
        </div>
      </div>

      {/* Phones: which screen is showing, and a way to the other */}
      <div className="mt-5 flex justify-center md:hidden">
        <div className="flex rounded-[12px] bg-[var(--tray-bg)] p-1 shadow-[var(--tray-shadow)]" role="group" aria-label="Show">
          {(['mac', 'win'] as const).map((os) => (
            <button
              key={os}
              type="button"
              aria-pressed={front === os}
              onClick={() => show(os)}
              className="h-8 rounded-[9px] px-4 text-[14px] font-[600] text-[var(--switch-text)] transition-[background,box-shadow,color] duration-200 aria-pressed:bg-[image:var(--switch-thumb)] aria-pressed:text-[var(--switch-text-on)] aria-pressed:shadow-[var(--switch-thumb-shadow)]"
            >
              {os === 'mac' ? 'The Mac' : 'The PC'}
            </button>
          ))}
        </div>
      </div>

      <p className="mt-5 flex justify-center text-center md:mt-8" aria-live="polite">
        <Hint key={moment} moment={moment} />
      </p>
    </section>
  )
}

function Hint({ moment }: { moment: Moment }) {
  const icon = (
    <>
      <CursorIcon weight="fill" className="ic-mouse" aria-hidden />
      <HandTapIcon weight="fill" className="ic-touch" aria-hidden />
    </>
  )
  const words: Record<Moment, ReactNode> = {
    start: (
      <>
        Psst… it’s live. Press <b>Add files</b> on the Mac, then <b>Send</b>.
      </>
    ),
    sending: <>On its way, straight across the network. Watch it land.</>,
    done: (
      <>
        Landed and checked. Now try <b>Clipboard</b> or the <b>Shelf</b>.
      </>
    ),
    clipboard: <>Sent to the other computer’s clipboard, ready to paste.</>,
    clipsync: <>Clipboard sync is on in both. Copy on one, paste on the other.</>,
  }
  return (
    <span className={`hint ${moment === 'start' ? '' : 'hint-swap'}`}>
      {icon}
      <span>{words[moment]}</span>
    </span>
  )
}

function Screen({ os, src, ready, children }: { os: Os; src?: string; ready: boolean; children: ReactNode }) {
  return (
    <div className="screen relative h-full w-full flex-none md:w-auto" data-os={os}>
      {/* Both screens keep the same room above and below (the menu bar's
          and the taskbar's), so the two windows line up */}
      <div className="screen-stage absolute inset-x-0 top-[30px] bottom-[50px]" ref={fitRef}>
        <div className="os-window" data-os={os} data-ready={ready ? '' : undefined}>
          <div className="os-window-shape" aria-hidden />
          {src && <iframe src={src} title={os === 'mac' ? 'Ithmo on a Mac: a live demo' : 'Ithmo on a Windows PC: a live demo'} />}
        </div>
      </div>
      <div className={`absolute inset-x-0 ${os === 'mac' ? 'top-0' : 'bottom-0'}`}>{children}</div>
    </div>
  )
}

/** The time where the system shows it: a fixed one in the HTML, the
    visitor's own once the page runs */
function Clock({ os }: { os: Os }) {
  const [now, setNow] = useState<Date | null>(null)
  useEffect(() => {
    setNow(new Date())
    const id = window.setInterval(() => setNow(new Date()), 20_000)
    return () => window.clearInterval(id)
  }, [])
  const t = now ?? new Date(Date.UTC(2026, 11, 3, 9, 41))
  const time = new Intl.DateTimeFormat('en-GB', { hour: 'numeric', minute: '2-digit', ...(now ? {} : { timeZone: 'UTC' }) }).format(t)
  if (os === 'mac') {
    const day = new Intl.DateTimeFormat('en-GB', { weekday: 'short', day: 'numeric', month: 'short', ...(now ? {} : { timeZone: 'UTC' }) }).format(t)
    return (
      <span className="tabular-nums" suppressHydrationWarning>
        {day.replace(',', '')}&nbsp;&nbsp;{time}
      </span>
    )
  }
  const date = new Intl.DateTimeFormat('en-GB', { day: '2-digit', month: '2-digit', year: 'numeric', ...(now ? {} : { timeZone: 'UTC' }) }).format(t)
  return (
    <span className="flex flex-col items-end text-[11.5px] leading-[1.25] tabular-nums" suppressHydrationWarning>
      <span>{time}</span>
      <span className="opacity-80">{date}</span>
    </span>
  )
}

/** A Mac's menu bar, without the Apple logo (brand commitments) */
function MenuBar() {
  return (
    <div className="desk-bar h-[30px] flex-none justify-between px-4" aria-hidden>
      <span className="flex items-center gap-[18px]">
        <b className="font-[700]">Ithmo</b>
        <span className="max-lg:hidden">File</span>
        <span className="max-lg:hidden">Edit</span>
        <span className="max-xl:hidden">Window</span>
        <span className="max-xl:hidden">Help</span>
      </span>
      <span className="flex items-center gap-[14px]">
        <TrayMark className="block h-[14px] [&_svg]:h-full [&_svg]:w-auto" />
        <WifiHighIcon weight="bold" />
        <Clock os="mac" />
      </span>
    </div>
  )
}

/** A Windows taskbar, without the Windows logo (brand commitments) */
function Taskbar() {
  return (
    <div className="desk-bar h-[50px] flex-none justify-between px-3" aria-hidden>
      <span className="w-[86px] max-lg:hidden" />
      <span className="flex items-center gap-[6px]">
        <span className="flex h-[32px] items-center gap-2 rounded-full bg-white/14 pr-4 pl-3 text-[12.5px] font-[500] text-white/80 max-lg:hidden">
          <MagnifyingGlassIcon weight="bold" />
          Search
        </span>
        <TaskIcon>
          <FolderSimpleIcon weight="fill" className="text-[#9db4ff]" />
        </TaskIcon>
        <TaskIcon>
          <GlobeSimpleIcon weight="bold" className="text-[#ffc7a6]" />
        </TaskIcon>
        <TaskIcon active>
          <AppIcon className="block h-[24px] w-[24px] [&_svg]:h-full [&_svg]:w-full" />
        </TaskIcon>
      </span>
      <span className="flex items-center gap-[12px] pr-1">
        <TrayMark className="block h-[13px] [&_svg]:h-full [&_svg]:w-auto" />
        <WifiHighIcon weight="bold" />
        <Clock os="win" />
      </span>
    </div>
  )
}

function TaskIcon({ children, active = false }: { children: ReactNode; active?: boolean }) {
  return (
    <span className="relative grid h-[38px] w-[38px] place-items-center rounded-[9px] bg-white/10 [&_svg]:h-[20px] [&_svg]:w-[20px]" ref={iconCorner}>
      {children}
      {active && <span className="absolute bottom-[3px] left-1/2 h-[3px] w-[14px] -translate-x-1/2 rounded-full bg-white/85" />}
    </span>
  )
}
