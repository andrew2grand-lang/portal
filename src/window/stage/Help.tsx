import { useEffect, useMemo, useRef, useState } from 'react'
import { MagnifyingGlassIcon } from '@phosphor-icons/react'
import { TextField } from '../../components/TextField/TextField'
import { usePortal } from '../../engine/context'
import { APP_NAME } from '../../platform'
import { useSide } from '../WindowContext'
import s from './Stage.module.css'
import { Head, Pane } from './parts'

/** One Help section: a title and short plain paragraphs */
interface Topic {
  title: string
  paras: string[]
}

/** Every explanation in one place (Mission 05 §6): the screens keep only a
    title and, where it prevents a mistake, one short line. */
function topics(side: 'mac' | 'win'): Topic[] {
  const paste = side === 'mac' ? '⌘V' : 'Ctrl+V'
  const reveal = side === 'mac' ? 'Show in Finder' : 'Show in File Explorer'
  return [
    {
      title: 'Pairing',
      paras: [
        `Open ${APP_NAME} on both computers, on the same network. Each computer running it shows up in the list with its name, system and address.`,
        'Press Pair beside the one you want. The other computer asks first: press Show code there, then type its six digits on the computer where you pressed Pair. The code works once and expires after two minutes.',
        'Show a code only when you are pairing that computer with your own. Each code allows three tries. After ten wrong codes, pairing locks on the computer showing them, until you press Allow pairing again on its main screen.',
        'Pair once: from then on the two know each other and connect by themselves whenever both are open. Files from a new pairing ask before they come in (switch a computer to Always accept in Settings → Devices), and you share the Shelf with it. Right after pairing, one question: whether to send your copies there. To pair another computer later: Settings → Devices → Pair another computer.',
      ],
    },
    {
      title: 'Sending files',
      paras: [
        'Drop files or folders on the window, or use Add files and Add folder. With several computers paired, choose where they go at the top of the window: press a computer to choose it, press another to add it. Only a connected computer can be chosen; the others say why. Then press Send.',
        `${side === 'mac' ? 'In Finder, right-click files or a folder and choose Quick Actions or Services → Send with Ithmo' : 'In File Explorer, right-click files or a folder and choose Send with Ithmo (on Windows 11, under Show more options)'}: Ithmo opens with them ready to send.`,
        'A computer set to Ask (new pairings are) asks first; one set to Always accept sends straight in; one set to Never can’t send you files, and it says so. When something arrives, or asks, the window comes forward without taking your keyboard, and the Dock or taskbar icon shows how many answers are waiting. Every file is checked when it arrives, to make sure it is complete and unchanged; Copy on the finished screen puts the files on the clipboard to paste anywhere.',
        'An app arrives whole and works on the other Mac; on Windows it’s saved as one archive file. A file that can’t be read when its turn comes is left out, and both computers say so.',
        'A computer that is busy with a transfer gets your files next: they wait, and start when that transfer ends.',
        'Pause stops a transfer on both computers, keeping what has arrived. A pause belongs to whoever pressed it: the other computer shows Paused by that computer and can still cancel, and if both paused it goes on once both resume. Cancel works from either computer, and the other one says who cancelled. A paused transfer waits, also after a quit, for up to 24 hours; after that the part already sent is removed and the originals stay.',
        'If the connection drops, the transfer pauses and continues by itself when both computers can see each other again. If you quit the app during a transfer, it asks next time whether to resume or cancel.',
        'History lists what was sent and received, newest first, on this computer only. Send again sends the same files to the same computer if they are still where they were. A row’s ✕ takes it off the list, and Clear all at the top empties it (Undo brings it back for a few seconds); either way only the list changes: the files stay where they are. Clear transfer history is also in Settings → Advanced.',
      ],
    },
    {
      title: 'Clipboard and sync',
      paras: [
        `Send clipboard sends what you copied to the computers chosen at the top of the window, ready to paste with ${paste} there. Files you copied go as a transfer instead.`,
        'Automatic sync: each paired computer has its own switch in Clipboard, Send my copies to that computer. It decides only what this computer sends; nothing waits for the other one. A paired computer that sends you its copies needs nothing from you. Pause (in the ⋯) stops it both ways on this computer for a while.',
        'Recently received keeps the last five things that arrived, until you quit. Images can be saved as a file from there.',
        'If a copy is too big or could not be read, the window says so once, with what to do. A copy the app you copied from marked private, as password managers do, or one made in a password app, is never sent; if you press Send clipboard, the window says why. What arrived from another computer is never sent back out. To send something private on purpose, put it on the Shelf with the lock.',
        'Copies made while the other computer is away are not sent later; the next copy after it is back is.',
        `What arrives marked private, and what you copy from a private Shelf item, is kept out of clipboard history${side === 'win' ? ' (Win+V) and the cloud clipboard' : ' and clipboard apps that keep private copies out'}.`,
      ],
    },
    {
      title: 'The Shelf',
      paras: [
        'The Shelf is text you keep, to copy here or on your other computers: addresses, passwords, snippets you paste often. Nothing lands on it by itself.',
        'Type or paste text and press Add (with the lock, it stays hidden as dots until you press Reveal), or press Put on Shelf on something that arrived. Copy puts an item back on the clipboard.',
        'The Shelf is shared with every computer you pair with; Settings → Devices turns it off for one. Each computer shows its own items and those of the computers it shares with.',
        'A computer that is away gets what changed when it is back.',
        'Click an item to open it in full, change it and save; its lock is there too, and the change reaches every computer it is shared with. Text pasted while the clipboard holds a private copy is kept with the lock on. Edit and Remove are also in each item’s ⋯ (or right-click it); Remove, or Clear Shelf in Settings → Advanced, removes it on every computer it is shared with. Undo brings it back for a few seconds.',
      ],
    },
    {
      title: 'Privacy',
      paras: [
        `${APP_NAME} works only on your network, between your own computers. Files and the clipboard go directly between them, encrypted, never through a server.`,
        'Apps can mark what they copy as private, as password managers do, and some browsers do in private windows: Edge, Chrome and Firefox, and Tor Browser always. Those copies are never synced. Other browsers may not mark them, so copy from them with care.',
        `${APP_NAME} never looks at what you copied to guess whether it is private. Two things count: the private marks, and which app you copied from (a copy made in ${side === 'mac' ? 'Passwords, Keychain Access or a password manager' : 'a password manager such as 1Password, Bitwarden or KeePass'} is private, marked or not). It never reads a marked copy.`,
        'History keeps only names and where things are, never what is in them, and never clipboard or Shelf items.',
        side === 'mac'
          ? 'The Shelf is kept encrypted on disk. On a Mac its key is a file next to it that only your account can read: this stops backups, sync tools and someone copying the files, but not another app running as you.'
          : 'The Shelf is kept encrypted on disk, with a key Windows protects for your account: it can’t be opened from another account, another computer or a backup.',
        'Private Shelf items show as dots until you press Reveal, and never appear in notifications, Details or the technical log.',
      ],
    },
    {
      title: 'Where files go',
      paras: [
        'Received files go straight into Downloads by default. In Settings → Received files you can choose the folder, and how files land in it: straight in, in an Ithmo folder inside it (optionally one for each computer), or in a new numbered folder for each delivery; each choice shows an example.',
        `Files and folders are dated when they arrive, so they are the newest in the folder; Settings can keep the sender’s dates instead. ${reveal} on the finished screen opens the folder with the new files selected.`,
      ],
    },
    {
      title: 'Troubleshooting',
      paras: [
        'If the other computer doesn’t show up: check that both are on the same network and that the app is open on both. Guest, school and office Wi-Fi often keep devices apart.',
        'Connect by IP (Settings → Advanced) connects straight to the other computer’s address; each computer shows its own address there.',
        side === 'mac'
          ? 'On a Mac, the app needs Local Network access: System Settings → Privacy & Security → Local Network.'
          : 'On Windows, the firewall must allow the app on private networks. The connection check (Settings → Advanced) can fix a rule that blocks it.',
        'Connection check in Settings → Advanced lists what works and what doesn’t, in plain words.',
        'Get test builds (Settings → About) installs early versions before everyone else. Turning it off keeps the version you have until a regular update is newer. When an update is ready, the gear shows a dot: Settings → About installs it.',
      ],
    },
    {
      title: 'Supported systems',
      paras: [
        'macOS 11 Big Sur and later, on Apple silicon and Intel (one app for both).',
        'Windows 10 and 11 on 64-bit Intel and AMD processors. Windows 11 on ARM runs it through its built-in emulation; Windows 10 on ARM can’t run it.',
        'Older systems aren’t supported: they no longer get security updates.',
      ],
    },
  ]
}

/** Help: short, searchable sections in plain words */
export function HelpView() {
  const side = useSide()
  const { world, dispatch } = usePortal()
  const [q, setQ] = useState('')
  const sections = useRef<HTMLDivElement>(null)
  // Opened from "How the Shelf works": that section first
  const topic = world.helpTopic
  useEffect(() => {
    if (!topic) return
    sections.current?.querySelector(`[data-topic="${CSS.escape(topic)}"]`)?.scrollIntoView({ block: 'start' })
  }, [topic])
  const all = useMemo(() => topics(side), [side])
  const words = q.trim().toLowerCase().split(/\s+/).filter(Boolean)
  const shown = all.filter((t) => !words.length || words.every((w) => `${t.title} ${t.paras.join(' ')}`.toLowerCase().includes(w)))
  return (
    <Pane onClose={() => dispatch({ type: 'openPanel', panel: null })}>
      <Head title="Help" />
      <TextField label="Search Help" labelHidden icon={<MagnifyingGlassIcon />} value={q} onChange={setQ} placeholder="Search Help" />
      {shown.length === 0 && <p className={s.aside}>Nothing in Help matches that.</p>}
      <div ref={sections}>
        {shown.map((t) => (
          <section key={t.title} className={s.helpTopic} aria-label={t.title} data-topic={t.title}>
            <h3 className={s.helpTitle}>{t.title}</h3>
            {t.paras.map((p) => (
              <p key={p} className={s.helpPara}>
                {p}
              </p>
            ))}
          </section>
        ))}
      </div>
    </Pane>
  )
}
