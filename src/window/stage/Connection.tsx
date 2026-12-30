import { useEffect, useState } from 'react'
import type { Dispatch, ReactNode } from 'react'
import { ArrowsClockwiseIcon, CheckIcon, LinkBreakIcon, MagnifyingGlassIcon } from '@phosphor-icons/react'
import { IthmoTile } from '../../components/IthmoTile/IthmoTile'
import { Key } from '../../components/Key/Key'
import { WifiIcon } from '../../components/WifiIcon/WifiIcon'
import { More } from '../../components/More/More'
import { APP_NAME } from '../../platform'
import { TextField } from '../../components/TextField/TextField'
import { unknownPeer, usePortal } from '../../engine/context'
import type { Action, Peer } from '../../engine/types'
import { restartLabel, updateLine } from '../../engine/updates'
import { nearbyRows } from '../../engine/views'
import { kindWords } from '../deviceWords'
import { DeviceIcon } from '../PortalWindow'
import { RestartAnswers, notKept } from '../RestartAsk'
import { useRestart } from '../useRestart'
import { useShort } from '../useShort'
import { useSide } from '../WindowContext'
import { OwnerAsk } from './Owner'
import s from './Stage.module.css'
import { Actions, CodeBoxes, Countdown, DoctorList, Head, PairCode, Pane, StateTile, Waiting } from './parts'

/** How long the search runs before "No computers found" (the owner's board 6) */
const LOOKED_FOR_MS = 15_000

/** True once the search started at `startedAt` has run for 15 seconds */
function useLookedLong(startedAt: number): boolean {
  // Which search has run its 15 seconds (a new one, after Look again, hasn't)
  const [doneFor, setDoneFor] = useState<number | null>(() => (Date.now() - startedAt >= LOOKED_FOR_MS ? startedAt : null))
  useEffect(() => {
    const id = window.setTimeout(() => setDoneFor(startedAt), Math.max(0, startedAt + LOOKED_FOR_MS - Date.now()))
    return () => window.clearTimeout(id)
  }, [startedAt])
  return doneFor === startedAt
}

/** No computers found (the owner's board 6), after 15 seconds of looking:
    three questions to check, Look again and Type its address, and the download
    link for a computer without Ithmo (LINKS.download, one place in code).
    With paired ones at the top of the window: no others. */
function NoneFound({ onClose }: { onClose?: () => void }) {
  const { world, dispatch } = usePortal()
  const others = world.peers.some((p) => p.paired) ? 'other ' : ''
  return (
    <Pane align="center" onClose={onClose}>
      <StateTile>
        <MagnifyingGlassIcon weight="light" />
      </StateTile>
      <Head title={`No ${others}computers found`} sub={`${APP_NAME} looked for 15 seconds.`} />
      <ul className={s.checks} aria-label="Things to check">
        {[`Is ${APP_NAME} open on the other computer?`, 'Are both on the same network (Wi-Fi, a hotspot or a cable)?', `Is ${APP_NAME} allowed on the network? On a Mac: Local Network. On Windows: the firewall.`].map((q, i) => (
          <li key={q}>
            {/* Mission 09 §1.2: the question about the network carries the Wi-Fi symbol */}
            <span className={s.checkMark} aria-hidden>
              {i === 1 ? <WifiIcon size={13} weight="regular" /> : '?'}
            </span>
            {q}
          </li>
        ))}
      </ul>
      <div className={s.noneKeys}>
        <Key size="lg" variant="ink" lit onClick={() => dispatch({ type: 'retrySearch' })}>
          Look again
        </Key>
        <Key size="lg" onClick={() => dispatch({ type: 'openPanel', panel: 'connect' })}>
          Type its address
        </Key>
      </div>
      <p className={s.downloadLine}>
        Other computer doesn’t have {APP_NAME}?{' '}
        <button type="button" className={s.linkButton} onClick={() => dispatch({ type: 'copyDownloadLink' })}>
          Copy the download link
        </button>
      </p>
    </Pane>
  )
}

/** The device these screens talk about */
function useFocus() {
  const { world } = usePortal()
  return { peer: world.focus ?? unknownPeer(), me: world.me }
}

/** Try again · Type its address (· Stop trying, for a paired device). Returns the
    <Actions> element itself (not a wrapper component) so Pane docks it below
    the scroll area. */
function rescueActions(dispatch: Dispatch<Action>, stop?: Peer, onTry?: () => void) {
  return (
    <Actions>
      <Key
        variant="ink"
        lit
        icon={<ArrowsClockwiseIcon />}
        onClick={() => {
          dispatch({ type: 'retrySearch' })
          onTry?.()
        }}
      >
        Try again
      </Key>
      <Key onClick={() => dispatch({ type: 'openPanel', panel: 'connect' })}>Type its address</Key>
      {/* Not "Stop trying" (review 05: it sounded like unpairing): it stays paired */}
      {stop && (
        <Key icon={<LinkBreakIcon />} onClick={() => dispatch({ type: 'setConnected', id: stop.id, value: false })}>
          Disconnect
        </Key>
      )}
    </Actions>
  )
}

/** Nothing found yet; after 15 seconds, No computers found. Keyed by the
    search start, so Look again starts it over. */
export function SearchingView() {
  const { world } = usePortal()
  const long = useLookedLong(world.searchStartedAt)
  if (long) return <NoneFound />
  return <LookingSheet />
}

/** Looking for your computers (Mission 09 §3.1, ref 05): the Ithmo tile with
    its rings while looking, what's found with its kind, and the system's
    permission note.  */
function LookingSheet() {
  const { world, dispatch } = usePortal()
  const side = useSide()
  const short = useShort()
  const found = nearbyRows(world).some((r) => !r.paired)
  return (
    <Pane>
      <div className={s.looking}>
        <Head title="Looking for your computers…" sub={`Keep ${APP_NAME} open on the other one, on the same network (Wi-Fi, a hotspot or a cable).`} />
        {/* A short window keeps its room for what's found (§11) */}
        {!(short && found) && (
          <div className={s.lookingRings} data-found={found ? '' : undefined} data-short={short ? '' : undefined}>
            <IthmoTile size="md" card={short ? 'low' : undefined} pulse />
          </div>
        )}
        {found && <NearbyList />}
        {/* (a Mac that found one was allowed to look) */}
        {!(side === 'mac' && found) && <PermissionNote side={side} />}
        <button type="button" className={s.quietLink} onClick={() => dispatch({ type: 'openPanel', panel: 'connect' })}>
          Type its address
        </button>
      </div>
    </Pane>
  )
}

/** The system may ask first (§3.1): on a Mac the Local Network question, on
    Windows the firewall's */
function PermissionNote({ side }: { side: 'mac' | 'win' }) {
  return (
    <p className={s.permission}>
      <span className={s.permissionTile} aria-hidden>
        <WifiIcon size={18} weight="regular" />
      </span>
      {side === 'mac' ? (
        <span>
          Your Mac may ask to let {APP_NAME} find devices on your network. Choose <b>Allow</b>.
        </span>
      ) : (
        <span>
          Windows may ask to let {APP_NAME} through its firewall. Choose <b>Allow access</b>.
        </span>
      )}
    </p>
  )
}

/** Found, not paired yet (or the other side removed this one) */
export function NearbyView() {
  const { world, dispatch } = usePortal()
  const revoked = world.peers.find((p) => p.status === 'revoked')
  if (revoked) {
    return (
      <Pane align="center">
        <StateTile>
          <DeviceIcon device={revoked} />
        </StateTile>
        <Head title={`${revoked.name} removed this pairing`} sub={`Nothing goes between ${revoked.name} and this computer now.`} />
        <Actions>
          <Key variant="ink" lit onClick={() => dispatch({ type: 'pair', id: revoked.id })}>
            Pair again
          </Key>
          {/* OK: just a computer nearby, nothing pushing to pair (Mission 05 §2.1) */}
          <Key onClick={() => dispatch({ type: 'removePeer', id: revoked.id })}>OK</Key>
        </Actions>
      </Pane>
    )
  }
  return <LookingSheet />
}

/** Every computer nearby with its name, system and address, each with Pair
    (Mission 05 §1.8, §2.2); paired ones say so */
function NearbyList() {
  const { world, dispatch } = usePortal()
  const rows = nearbyRows(world)
  // Mission 08 §6.2: always this list (never a paired computer's "not
  // reachable"); after 15 seconds with nothing, No computers found instead
  if (!rows.some((r) => !r.paired)) return <Waiting>Looking for computers…</Waiting>
  return (
    <ul className={s.rows} aria-label="Nearby computers">
      {rows.map(({ peer: p, paired }) => {
        const ignored = world.ignored.includes(p.id)
        return (
          <li key={p.id} className={s.row}>
            <span className={s.itemTile} aria-hidden>
              <DeviceIcon device={p} />
            </span>
            <div className={s.rowText}>
              <p className={s.rowTitle}>{p.name}</p>
              <p className={s.rowMeta}>
                {/* "Mac laptop · nearby" (Mission 09 §2.3, ref 05) */}
                {kindWords(p)}
                {p.status === 'revoked' ? ' · removed this computer' : p.status === 'incompatible' ? ' · runs another version' : ignored ? ' · you ignored its request' : ' · nearby'}
                {/* Two computers can share a name: then the address tells them apart */}
                {p.addr && rows.filter((r) => r.peer.name === p.name).length > 1 ? ` · ${p.addr.replace(/:\d+$/, '')}` : ''}
              </p>
            </div>
            <div className={s.rowKeys}>
              {paired ? (
                <span className={s.pairedMark}>
                  <CheckIcon weight="bold" aria-hidden /> Paired
                </span>
              ) : (
                <Key size="sm" variant={ignored ? 'plain' : 'ink'} disabled={p.status === 'incompatible'} onClick={() => dispatch({ type: 'pair', id: p.id })}>
                  Pair
                </Key>
              )}
            </div>
          </li>
        )
      })}
    </ul>
  )
}

/** Pair another computer (with devices already paired): what's nearby;
    after 15 seconds with nothing found, No computers found (with its ✕:
    the places switch isn't shown here) */
export function AddView() {
  const { world, dispatch } = usePortal()
  const close = () => dispatch({ type: 'openPanel', panel: null })
  const long = useLookedLong(world.searchStartedAt)
  if (long && !nearbyRows(world).some((r) => !r.paired)) return <NoneFound onClose={close} />
  return (
    // Done closes it (one way out, Review 07); Esc still works
    <Pane onClose={close} closeKey={false}>
      <Head title="Pair another computer" sub={`Open ${APP_NAME} on it, on this network.`} />
      <PairingLocked />
      <NearbyList />
      <Actions>
        <Key onClick={() => dispatch({ type: 'openPanel', panel: 'connect' })}>Type its address</Key>
        <Key onClick={close}>Done</Key>
      </Actions>
    </Pane>
  )
}

/** Too many wrong codes were typed for this computer: pairing requests are
    turned down until the person here allows them again (Mission 04 §2) */
export function PairingLocked() {
  const { world, dispatch } = usePortal()
  const st = world.settings
  if (!st.pairingLocked) return null
  const last = st.pairingLockedBy ? ` Last from ${st.pairingLockedBy}${st.pairingLockedAt ? ` at ${st.pairingLockedAt}` : ''}.` : ''
  return (
    <div className={s.locked} role="status">
      <p>
        <strong>Pairing is locked: too many wrong codes were typed.</strong> Nothing was paired.{last} Allow it again only to pair your own computer.
      </p>
      <Key size="sm" onClick={() => dispatch({ type: 'pairing', action: 'allowAgain' })}>
        Allow pairing again
      </Key>
    </div>
  )
}

/** Pairing by typed code (Mission 04 §2). Where Pair was pressed, the person
    types the code; the other computer asks its person first, then shows it. */
export function PairingView() {
  const { world, dispatch } = usePortal()
  const p = world.pairing
  const peer = world.peers.find((x) => x.id === p?.peer) ?? unknownPeer(p?.peer)
  if (!p) return null
  const act = (action: 'showCode' | 'ignore' | 'cancel' | 'dismiss') => dispatch({ type: 'pairing', action })
  const cancel = <Key onClick={() => act('cancel')}>Cancel</Key>

  if (p.failed) {
    // Where Pair was pressed, the way forward is one press away
    const again = p.mine && world.peers.some((x) => x.id === p.peer)
    return (
      <Pane align="center">
        <Head big title="Not paired" sub={p.failed} />
        <Actions>
          {again && (
            <Key
              variant="ink"
              lit
              onClick={() => {
                act('dismiss')
                dispatch({ type: 'pair', id: p.peer })
              }}
            >
              Pair again
            </Key>
          )}
          <Key variant={again ? 'plain' : 'ink'} lit={!again} onClick={() => act('dismiss')}>
            OK
          </Key>
        </Actions>
      </Pane>
    )
  }
  if (p.step === 'paired') {
    // The owner's round: "Paired with …, is this your computer?" (board 1)
    return (
      <OwnerAsk
        peer={peer}
        onDone={() => {
          act('dismiss')
          // Back to the list with it marked, so the next pairing is quick
          if (world.peers.some((x) => !x.paired && x.id !== peer.id)) dispatch({ type: 'openPanel', panel: 'add' })
        }}
      />
    )
  }

  // The computer that was asked
  if (!p.mine) {
    if (p.step === 'asked') {
      return (
        <Pane align="center">
          <StateTile>
            <DeviceIcon device={peer} />
          </StateTile>
          <Head
            title={`${peer.name} wants to pair`}
            sub={`From ${p.peerAddr}. Show a code only if it’s you pairing: once paired, it can offer you files and send its clipboard.`}
          />
          <Countdown at={p.expiresAt}>{(left) => `The request goes away in ${left} if nobody answers.`}</Countdown>
          <Actions>
            <Key variant="ink" lit onClick={() => act('showCode')}>
              Show code
            </Key>
            <Key onClick={() => act('ignore')}>Ignore</Key>
          </Actions>
        </Pane>
      )
    }
    return (
      <Pane align="center">
        <Head
          title={`Type this code on ${peer.name}`}
          sub={
            p.step === 'wrong'
              ? `Wrong code typed on ${peer.name}: ${p.triesLeft === 1 ? '1 try left' : `${p.triesLeft} tries left`}. Not you? Press Cancel.`
              : `It works once, and only on ${peer.name}.`
          }
        />
        <PairCode code={p.code} />
        {p.step === 'checking' ? <Waiting>Checking…</Waiting> : <Countdown at={p.expiresAt}>{(left) => `The code works for ${left} more.`}</Countdown>}
        {/* Someone else may be guessing: stopping is the main thing to do */}
        <Actions>
          <Key variant={p.step === 'wrong' ? 'ink' : 'plain'} lit={p.step === 'wrong'} onClick={() => act('cancel')}>
            Cancel
          </Key>
        </Actions>
      </Pane>
    )
  }

  // Where Pair was pressed
  if (p.step === 'asking') {
    return (
      <Pane align="center">
        <StateTile>
          <DeviceIcon device={peer} />
        </StateTile>
        <Head
          title={`Asking ${peer.name} to pair`}
          sub={`On ${peer.name}, press Show code, then type the code here.`}
        />
        <Waiting>Waiting for {peer.name}…</Waiting>
        <Countdown at={p.expiresAt}>{(left) => `It waits ${left} more for an answer.`}</Countdown>
        <Actions>{cancel}</Actions>
      </Pane>
    )
  }
  // Keyed by the tries left: a wrong code starts again from an empty box
  return (
    <TypeCode
      key={p.triesLeft}
      name={peer.name}
      wrong={p.step === 'wrong'}
      checking={p.step === 'checking'}
      triesLeft={p.triesLeft}
      expiresAt={p.expiresAt}
      cancel={cancel}
    />
  )
}

/** The asker (board 05): six code boxes pressed into the card, the next one
    white with a caret; one real input over them takes the typing */
function TypeCode({
  name,
  wrong,
  checking,
  triesLeft,
  expiresAt,
  cancel,
}: {
  name: string
  wrong: boolean
  checking: boolean
  triesLeft: number
  expiresAt: number
  cancel: ReactNode
}) {
  const { dispatch } = usePortal()
  const [typed, setTyped] = useState('')
  const [focused, setFocused] = useState(true)
  const digits = typed.replace(/\D/g, '').slice(0, 6)
  const ready = digits.length === 6 && !checking
  const submit = () => ready && dispatch({ type: 'pairCode', code: digits })
  return (
    <Pane align="center">
      <Head title={`Type the code shown on ${name}`} sub={`It’s on ${name}’s screen now.`} />
      <div className={s.codeEntry}>
        <CodeBoxes digits={digits} caret={focused && !checking} wrong={wrong && !checking && !digits} dim={checking} />
        <input
          className={s.codeInput}
          aria-label={`Code shown on ${name}`}
          inputMode="numeric"
          autoComplete="one-time-code"
          autoFocus
          maxLength={7}
          value={digits}
          disabled={checking}
          aria-invalid={wrong || undefined}
          onFocus={() => setFocused(true)}
          onBlur={() => setFocused(false)}
          onChange={(e) => setTyped(e.target.value.replace(/[^\d]/g, ''))}
          onKeyDown={(e) => {
            if (e.key === 'Enter') {
              e.preventDefault()
              submit()
            }
          }}
        />
      </div>
      {wrong && !checking && (
        <p className={s.codeError} role="alert">
          That’s not it. Check the 6 digits on {name}: it’s the same code. {triesLeft === 1 ? '1 try left' : `${triesLeft} tries left`}, then you’ll
          need a new one.
        </p>
      )}
      {checking ? <Waiting>Checking…</Waiting> : <Countdown at={expiresAt}>{(left) => `The code works for ${left} more.`}</Countdown>}
      <Actions>
        <Key variant="ink" lit disabled={!ready} onClick={submit}>
          Pair
        </Key>
        {cancel}
      </Actions>
    </Pane>
  )
}

/** Paired, not connected yet: the core is still trying. Nothing to press. */
export function ConnectingView() {
  const { peer } = useFocus()
  return (
    <Pane align="center">
      <StateTile>
        <DeviceIcon device={peer} />
      </StateTile>
      <Head title={`Connecting to ${peer.name}…`} sub={`It connects by itself when ${APP_NAME} is open there.`} />
      <Waiting>{peer.reach?.doing ?? 'Looking on this network'}</Waiting>
    </Pane>
  )
}

/** Paired, and the core says it isn't reachable (after its grace period) */
export function OfflineView() {
  const { peer } = useFocus()
  const { world, dispatch } = usePortal()
  // Try again says it tried (review 05: nothing seemed to happen)
  const [tried, setTried] = useState(false)
  // Mission 08 §4.9, calm: the header already says "Away"; the card
  // says why in one line, what happens next in another, and Try again; the
  // checks, Type its address and Disconnect are in its ⋯.
  const elsewhere = world.doctor.some((c) => c.id === 'same-network' && c.status === 'likely')
  const why = elsewhere ? 'Last seen on another network' : 'Not answering right now'
  return (
    <Pane align="center">
      <StateTile>
        <DeviceIcon device={peer} />
      </StateTile>
      <Head big title={why} sub={tried ? 'Tried again just now: no answer yet.' : 'It connects by itself when it’s back.'} />
      {/* One key; the connection check, Type its address and Disconnect behind
          the ⋯ (the owner's rule: connection checks aren't day to day) */}
      <Actions
        leading={
          <More
            label="More for this computer"
            items={[
              { label: 'Check connection', onSelect: () => dispatch({ type: 'openPanel', panel: 'doctor' }) },
              { label: 'Type its address', onSelect: () => dispatch({ type: 'openPanel', panel: 'connect' }) },
              // Not "Stop trying" (review 05: it sounded like unpairing): it stays paired
              { label: 'Disconnect (stays paired)', icon: <LinkBreakIcon aria-hidden />, onSelect: () => dispatch({ type: 'setConnected', id: peer.id, value: false }) },
            ]}
          />
        }
      >
        <Key
          variant="ink"
          lit
          icon={<ArrowsClockwiseIcon />}
          onClick={() => {
            dispatch({ type: 'retrySearch' })
            setTried(true)
          }}
        >
          Try again
        </Key>
      </Actions>
    </Pane>
  )
}

/** Disconnect was pressed: not connecting either way, still paired */
export function DisconnectedView() {
  const { peer } = useFocus()
  const { dispatch } = usePortal()
  return (
    <Pane align="center">
      <StateTile>
        <LinkBreakIcon weight="light" />
      </StateTile>
      <Head big title="Disconnected" sub="Still paired. Connect to use it again." />
      <Actions>
        <Key variant="ink" lit onClick={() => dispatch({ type: 'setConnected', id: peer.id, value: true })}>
          Connect
        </Key>
      </Actions>
    </Pane>
  )
}

/** The other side runs a version this one can't talk to: each side says
    which computer to update (the owner's words; the core decides which is
    behind from the app versions). The one behind gets Check for updates. */
export function IncompatibleView() {
  const { peer } = useFocus()
  const { world, dispatch } = usePortal()
  const here = peer.outdated === 'self'
  const { asks, restart, answered } = useRestart()
  return (
    <Pane align="center">
      <StateTile>
        <ArrowsClockwiseIcon weight="light" />
      </StateTile>
      {/* Mission 09 §9.2: from the app versions; on the same version, neither */}
      <Head
        title={here ? 'Update this computer' : peer.outdated === 'neither' ? `${peer.name} isn’t compatible` : `${peer.name} needs an update`}
        sub={
          asks
            ? notKept()
            : here
              ? world.update?.state === 'needsNewer'
                ? updateLine(world.update)
                : `To use ${APP_NAME} with ${peer.name}.`
              : peer.outdated === 'neither'
                ? 'It can’t connect to this version. Details has more.'
                : `Open ${APP_NAME} there: Settings, then Check for updates.`
        }
      />
      <Actions>
        {asks ? (
          <RestartAnswers size="md" lit onAnswered={answered} />
        ) : here && world.update && (world.update.state === 'ready' || world.update.state === 'available') ? (
          <Key variant="ink" lit onClick={restart}>
            {restartLabel(world.update)}
          </Key>
        ) : here && world.update ? (
          <Key
            variant="ink"
            lit
            disabled={['checking', 'downloading', 'installing'].includes(world.update.state)}
            onClick={() => dispatch({ type: 'checkUpdates' })}
          >
            {world.update.state === 'checking' ? 'Checking…' : 'Check for updates'}
          </Key>
        ) : null}
        {!asks && (
          <Key variant={here && world.update ? 'plain' : 'ink'} lit={!(here && world.update)} onClick={() => dispatch({ type: 'retrySearch' })}>
            Try again
          </Key>
        )}
      </Actions>
    </Pane>
  )
}

/** Type its address: for networks that hide devices from each other */
export function ConnectView() {
  const { world, dispatch } = usePortal()
  const [address, setAddress] = useState('')
  const [own, setOwn] = useState(false)
  const close = () => dispatch({ type: 'openPanel', panel: null })
  const submit = () => {
    const typed = address.trim().replace(/:\d+$/, '')
    if (!typed) return
    // The easy mistake: typing the address shown just below, which is this one's
    if (world.settings.addresses.some((a) => a.address === typed)) return setOwn(true)
    setOwn(false)
    dispatch({ type: 'connect', address })
  }
  return (
    // Cancel closes it (one way out, Review 07); Esc still works
    <Pane onClose={close} closeKey={false}>
      <Head
        title="Type its address"
        sub={`It’s in ${APP_NAME} on the other computer: Settings, then Advanced.`}
      />
      <TextField
        label="The other computer’s IP address"
        placeholder="for example 192.168.1.20"
        mono
        autoFocus
        value={address}
        onChange={(v) => {
          setAddress(v)
          setOwn(false)
        }}
        onSubmit={submit}
        error={own ? 'That’s this computer’s own address. Type the one shown on the other computer.' : world.connect.error}
        inputMode="url"
      />
      {world.settings.addresses.length > 0 && (
        <div className={s.section}>
          <h3 className={s.sectionTitle}>This computer’s addresses</h3>
          <dl className={s.addresses}>
            {world.settings.addresses.map((a) => (
              <div key={a.address} style={{ display: 'contents' }}>
                <dt>{a.label}</dt>
                <dd>{a.address}</dd>
              </div>
            ))}
          </dl>
        </div>
      )}
      <Actions>
        <Key variant="ink" lit onClick={submit} disabled={world.connect.busy || !address.trim()}>
          {world.connect.busy ? 'Connecting…' : 'Connect'}
        </Key>
        <Key onClick={close}>Cancel</Key>
      </Actions>
    </Pane>
  )
}

/** The doctor on demand */
export function DoctorView() {
  const { world, dispatch } = usePortal()
  return (
    <Pane onClose={() => dispatch({ type: 'openPanel', panel: null })}>
      <Head title="Connection check" sub={`What ${APP_NAME} can see from here.`} />
      <DoctorList checks={world.doctor} />
      {rescueActions(dispatch)}
    </Pane>
  )
}
