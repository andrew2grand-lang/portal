import { useEffect, useMemo, useRef, useState } from 'react'
import { MagnifyingGlassIcon } from '@phosphor-icons/react'
import { Key } from '../../components/Key/Key'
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
  const fileManager = side === 'mac' ? 'Finder' : 'File Explorer'
  return [
    {
      title: 'Sending files',
      paras: [
        `Drop files or folders on the window, or press Add files or Add folder. They wait on the send list; press Send. With several computers paired, choose where they go at the top of the window: press a computer to choose it, press another to add it. Only a connected computer can be chosen.`,
        `${side === 'mac' ? 'In Finder, right-click files or a folder and choose Quick Actions or Services → Send with Ithmo' : 'In File Explorer, right-click files or a folder and choose Send with Ithmo (on Windows 11, under Show more options)'}: ${APP_NAME} opens with them ready to send.${side === 'mac' ? ` Dropping them on ${APP_NAME}’s icon in the menu bar does the same.` : ''}`,
        'A new pairing asks before files come in. Settings → Devices sets each computer to Ask, Always accept or Never.',
        `When files arrive, the window shows what came, with ${reveal}, Open and Copy (Copy puts the files on the clipboard, to paste in ${fileManager} or an app).`,
        'Pause stops a transfer on both computers and keeps what arrived. The computer that paused it resumes it; either can cancel it. If the connection drops, it continues by itself when both can see each other again.',
        'History (beside Details at the bottom) lists what was sent and received on this computer. A row’s ×, or right-click → Remove from history, takes it off the list; Clear all empties it, with Undo for a few seconds. The files themselves stay where they are. On Send, Recent shows the newest two; its × hides one from there only.',
      ],
    },
    {
      title: 'Clipboard and Shelf',
      paras: [
        `Clipboard is right now. What you copy here goes by itself to your computers that share it, ready to paste with ${paste}. Change, under the title, says which: one switch per computer. Send clipboard sends it by hand to the computers chosen at the top.`,
        'Recent shows the last 7 things copied here or received, each for a day, on this computer only. Copy puts one back; the bookmark keeps it on the Shelf. Pause is in the ⋯.',
        'Private clipboard contents are never sent and never shown in Recent: what password managers mark as private, and anything copied in a password app.',
        'The Shelf is kept on purpose, on your own computers only. Type or paste something and press Add; with the lock on it stays hidden as dots until you press the eye. Click an item to change it; its × removes it at once, with Undo for a few seconds. Clear Shelf is in Settings → Advanced.',
      ],
    },
    {
      title: 'Your computer or someone else’s',
      paras: [
        `Right after pairing, ${APP_NAME} asks “Is this your computer?”. Your computer gets files, your clipboard (if you share it) and the Shelf. Someone else’s gets files only; you can still send your clipboard by hand.`,
        'Private Shelf items go only to your own computers. Until you answer, a computer counts as someone else’s, and you’re asked again next time Ithmo opens.',
        'Change it in Settings → Devices. Switching a computer to someone else’s stops sharing the Shelf with it and asks it to remove the Shelf items it got from this one; an older version of the app may keep them.',
      ],
    },
    {
      title: 'Pairing',
      paras: [
        `Open ${APP_NAME} on both computers, on the same network. Press Pair beside the other computer; it asks there first: press Show code, then type the six digits here. A code works once, for two minutes.`,
        'Show a code only to pair a computer you trust. After ten wrong codes, pairing locks until you press Allow pairing again.',
        'To pair another computer later: the + beside your computers at the top, or Settings → Devices → Pair another computer.',
        `Your other computers show this one by its name, as a laptop or a desktop. ${APP_NAME} picks which; Settings → General → Shows as → Change sets both.`,
      ],
    },
    {
      title: 'If no computers are found',
      paras: [
        `Make sure ${APP_NAME} is open on the other computer and both are on the same Wi-Fi.`,
        `On a Mac, ${APP_NAME} needs to find devices on your network: System Settings → Privacy & Security → Local Network.`,
        'Press Look again. Some networks keep devices apart (guest, school and office Wi-Fi often do): use Connect by IP with the address the other computer shows in Settings → Advanced.',
        `If the other computer doesn’t have ${APP_NAME} yet, copy the download link and send it there.`,
      ],
    },
    {
      title: 'Where received files go',
      paras: [
        `Into Downloads, unless you change the folder in Settings → Received files. There you also choose Straight in, an ${APP_NAME} folder (with a folder for each computer if you like), or a new folder each time.`,
        'Settings → Advanced → Files: hidden system files (like .DS_Store and Thumbs.db) are left out, and files keep their original dates. Both are on unless you turn them off.',
      ],
    },
    {
      title: 'Updates',
      paras: [
        `Settings → General shows the version, Check for updates and Get test builds. When an update is ready the gear shows a dot; press Restart ${APP_NAME} to update there.`,
        'Install updates automatically is in Settings → Advanced. Only updates signed by Ithmo are installed.',
        `Two computers on versions that can’t talk to each other both say which one to update: the older one says “Update this computer” and has Check for updates; the newer one says the other “needs an update”.`,
      ],
    },
    {
      title: 'If something doesn’t work',
      paras: [
        'Details, at the bottom of the window, says what happened, in plain words.',
        'Settings → Advanced has the connection check, Connect by IP and Save technical log (saved in Downloads, to send with a description of what went wrong).',
        side === 'mac'
          ? 'Supported: macOS 11 Big Sur and later, Apple silicon and Intel.'
          : 'Supported: Windows 10 and 11, 64-bit. Windows 11 on ARM runs it through its built-in emulation.',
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
  // Opened at a section: that section first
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
      {/* Mission 09 (our addition): the welcome and the four steps, again */}
      {!words.length && (
        <div className={s.helpFoot}>
          <Key size="sm" onClick={() => dispatch({ type: 'showTourAgain' })}>
            Show the tour again
          </Key>
        </div>
      )}
    </Pane>
  )
}
