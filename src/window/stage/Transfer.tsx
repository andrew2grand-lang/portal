/* A transfer on its way, to or from one computer (Mission 11 §2.8, §3; refs 02
   and 08b). One screen from the moment it's offered to its end, through every
   pause and drop: only the line under the title, the orb and the numbers
   change, in place. What each says comes from the one table
   (`transferState`); what's under way is never taken down and put up again
   (`stageKey` in engine/views.ts). */
import { useEffect, useRef, useState } from 'react'
import type { ReactNode, RefObject } from 'react'
import { AnimatePresence, motion } from 'motion/react'
import { ArrowClockwiseIcon, PauseIcon, PlayIcon } from '@phosphor-icons/react'
import { Key } from '../../components/Key/Key'
import { Swap } from '../../components/Swap/Swap'
import { askWords } from '../../engine/asks'
import { usePeer, usePortal } from '../../engine/context'
import { plural } from '../../engine/format'
import { cloudFirst, transferState } from '../../engine/transferState'
import type { TransferState } from '../../engine/transferState'
import type { Session } from '../../engine/types'
import { itemCount, payloadTitle } from '../../engine/words'
import { SHORT_CARD, useShort } from '../useShort'
import { AddKey, AddRow } from './AddToSend'
import { NotHere, Steps } from './CloudStep'
import { Meter } from './Meter'
import { Actions, NextList } from './parts'
import { TransferItems } from './TransferItems'
import { cancelQuestion, isMany, keepWords, leaveList, listLeftOpen } from './transferLogic'
import { useMore } from './useMore'
import { useTight } from './useTight'
import { useAsk } from './useAsk'
import s from './Stage.module.css'
import t from './Transfer.module.css'

export function TransferView({ session }: { session: Session }) {
  const { world } = usePortal()
  const peer = usePeer(session.peer)
  const state = transferState(session, peer.name, world.me.self)
  const out = session.direction === 'out'
  const short = useShort(SHORT_CARD)
  const many = isMany(session)
  // Open or closed is remembered for the next send; a short window shows the
  // list on a page of its own, only when it's asked for
  const [open, setOpen] = useState(listLeftOpen)
  const [page, setPage] = useState(false)
  // …and what was added since has a list, too (Mission 12 §17): one of the two at a time
  const [added, setAdded] = useState(false)
  const lists = added && !!(session.added?.things.length || session.added?.joined.length)
  const paged = short && page && (many || lists)
  const opened = !short && !lists && open && many
  const toggle = () => {
    setAdded(false)
    if (short) return setPage((p) => lists || !p)
    setOpen(lists || !open)
    leaveList(lists || !open)
  }
  const toggleAdded = () => {
    setAdded(!lists)
    if (short) setPage(!lists)
  }
  // Already over in the core; the bar is only filling the rest of its way
  const over = !!session.held
  // Files join a send, whatever it's doing; one that was paused there waits for that person
  const adds = out && session.shown !== 'paused_there'
  const ask = useCancel(session)
  const body = useRef<HTMLDivElement>(null)
  const tight = useTight(body, short || opened || lists)
  useMore(body, [session.added === undefined])
  // Files come from the cloud first (Mission 12 §36): a step of its own, with one key
  const { fromCloud: cloud, asks } = session
  const first = !!cloudFirst(session)
  if (asks?.why === 'cloud' && session.shown === 'asks')
    return (
      <NotHere
        session={session}
        asks={asks}
        name={peer.name}
        cancel={{
          asking: ask.asking,
          question: cancelQuestion(session, peer.name),
          keys: ask.keys,
          key: (
            <button ref={ask.cancelKey} type="button" className={`${s.quietLink} ${t.leave}`} onClick={ask.cancel}>
              Cancel
            </button>
          ),
        }}
      />
    )
  return (
    <section className={s.pane} aria-label={state.title}>
      <div ref={body} className={t.body} inert={paged}>
        <WayHead state={state} what={payloadTitle(session.payload)} folder={session.oneFolder && !over ? `${plural(itemCount(session.payload), 'item')}, together in one folder` : undefined} short={short} />
        {out && cloud && !cloud.added && <Steps cloud={cloud} />}
        <Meter session={session} state={state} name={peer.name} link={session.linkAtEnd ?? peer.link ?? 'wifi'} folded={short || opened || (lists && !short) || tight} again={state.again && <AgainKey session={session} disabled={over} />} />
        {/* (what the other computer is still getting ready has no list yet) */}
        {(out || !first) && <TransferItems session={session} going={state.orb === 'moving' && state.numbers === 'live'} open={opened} onToggle={toggle} addedOpen={lists && !short} onAdded={toggleAdded} />}
        {!out && <NextList peer={session.peer} />}
      </div>
      <div className={s.paneFooter} data-main-keys="" inert={paged}>
        {ask.asking ? (
          <p className={t.question} role="alert">
            {cancelQuestion(session, peer.name)}
          </p>
        ) : (
          adds && !short && !first && <AddRow disabled={over} />
        )}
        {ask.asking ? ask.keys : <WayKeys session={session} state={state} disabled={over} onCancel={ask.cancel} cancelKey={ask.cancelKey} plus={adds && short && !first} />}
      </div>
      <AnimatePresence>
        {paged && (
          <ListPage key="page" title={lists ? 'Added' : plural(itemCount(session.payload), 'item')} onClose={() => (setPage(false), setAdded(false))}>
            <TransferItems
              session={session}
              going={state.orb === 'moving' && state.numbers === 'live'}
              open={!lists}
              paged
              onToggle={() => (lists ? setAdded(false) : setPage(false))}
              addedOpen={lists}
              onAdded={() => {
                setAdded(!lists)
                if (lists) setPage(false)
              }}
            />
          </ListPage>
        )}
      </AnimatePresence>
    </section>
  )
}

/** The title, and the one line under it: what's going, or how it goes when it
    doesn't. A short window has no room for the first. `folder`: many at once
    come into one folder here, said while they come (Mission 12 §15) */
function WayHead({ state, what, folder, short }: { state: TransferState; what: string; folder?: string; short: boolean }) {
  // Said even there: what's wrong, why there's no Resume, and that a cloud takes its time
  const says = state.line && (!short || state.dot || !state.key || state.key === 'rest') ? state.line : undefined
  const line = says ?? folder ?? (short ? '' : what)
  return (
    <div className={t.head}>
      <Swap k={state.title}>
        <h2 className={s.title}>{state.title}</h2>
      </Swap>
      <div aria-live="polite">
        <Swap k={line}>
          {line && (
            <p className={t.line} data-says={says && state.dot ? '' : undefined}>
              {says && state.dot && <span className={t.dot} data-dot={state.dot} aria-hidden />}
              {line}
            </p>
          )}
        </Swap>
      </div>
    </div>
  )
}

/** While nobody answers, beside the orb (Mission 12 §5): Cancel and Pause stay where they are */
function AgainKey({ session, disabled }: { session: Session; disabled: boolean }) {
  const { dispatch } = usePortal()
  return (
    <Key size="sm" icon={<ArrowClockwiseIcon />} disabled={disabled || session.trying} onClick={() => dispatch({ type: 'tryNow', id: session.peer })}>
      Try again now
    </Key>
  )
}

/** Cancel, and the one key beside it */
function WayKeys({ session, state, disabled, plus, onCancel, cancelKey }: { session: Session; state: TransferState; disabled: boolean; plus: boolean; onCancel: () => void; cancelKey: RefObject<HTMLButtonElement | null> }) {
  const { world, dispatch } = usePortal()
  const { id } = session
  // Asked, and not answered yet: there's nothing to pause so far. The key is there all the
  // same, so that nothing moves when the answer comes
  const offered = session.phase === 'offer'
  const words = state.key === 'continue' && session.asks ? askWords(session.asks, world.me.self) : undefined
  return (
    <Actions>
      {state.key === 'resume' ? (
        <Key key="main" variant="ink" lit icon={<PlayIcon weight="fill" />} disabled={disabled} onClick={() => dispatch({ type: 'resume', id })}>
          Resume
        </Key>
      ) : words ? (
        <Key key="main" variant="ink" lit icon={words.key === 'Resume' ? <PlayIcon weight="fill" /> : <ArrowClockwiseIcon />} disabled={disabled} onClick={() => dispatch({ type: 'continue', id })}>
          {words.key}
        </Key>
      ) : state.key === 'rest' ? (
        <Key key="main" disabled={disabled} onClick={() => dispatch({ type: 'sendTheRest', id })}>
          Send the rest
        </Key>
      ) : (
        (state.key === 'pause' || offered) && (
          <Key key="main" variant="ink" lit icon={<PauseIcon weight="fill" />} disabled={disabled || offered} onClick={() => dispatch({ type: 'pause', id })}>
            Pause
          </Key>
        )
      )}
      <Key key="cancel" ref={cancelKey} disabled={disabled} onClick={onCancel}>
        Cancel
      </Key>
      {plus && <AddKey key="add" disabled={disabled} />}
    </Actions>
  )
}

/** Cancel asks first (nothing is there to lose before the answer has come: then it just stops). Not any more once
    it's over in the core: a Stop then would change nothing, and "Received" would come all the same */
function useCancel(session: Session) {
  const { dispatch } = usePortal()
  const { asking, ask, keep, sure, askKey, keepKey } = useAsk()
  const out = session.direction === 'out'
  const stop = () => dispatch({ type: 'cancel', id: session.id })
  const cancel = () => (session.phase === 'offer' ? stop() : ask())
  const keys = (
    <Actions>
      <Key key="keep" ref={keepKey} variant="ink" lit onClick={keep}>
        {keepWords(session)}
      </Key>
      <Key key="stop" variant="remove" onClick={sure(stop)}>
        {out ? 'Stop sending' : 'Stop receiving'}
      </Key>
    </Actions>
  )
  return { asking: asking && !session.held, cancel, cancelKey: askKey, keys }
}

/** A short window: the list on a page over the card (§9) */
function ListPage({ title, onClose, children }: { title: string; onClose: () => void; children: ReactNode }) {
  const page = useRef<HTMLDivElement>(null)
  const close = useRef(onClose)
  useEffect(() => {
    close.current = onClose
  })
  useEffect(() => {
    const before = document.activeElement as HTMLElement | null
    page.current?.querySelector<HTMLElement>('[data-list-toggle]')?.focus({ preventScroll: true })
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== 'Escape' || e.defaultPrevented) return
      e.preventDefault()
      close.current()
    }
    window.addEventListener('keydown', onKey)
    return () => {
      window.removeEventListener('keydown', onKey)
      requestAnimationFrame(() => before?.isConnected && before.focus({ preventScroll: true }))
    }
  }, [])
  return (
    <motion.div ref={page} className={t.page} role="dialog" aria-label={title} initial={{ opacity: 0, y: 12 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0, y: 12 }} transition={{ duration: 0.2 }}>
      {children}
    </motion.div>
  )
}
