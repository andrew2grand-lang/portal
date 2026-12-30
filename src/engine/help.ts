/* Help's words (Mission 10 §6, Mission 11 §11.1): seven topics, each a short list of
   questions. An answer's first line says what to do (the window draws it in the strongest
   text colour); why comes second, only where it's needed. Where an answer sends you
   somewhere, a key goes there. help.test.ts keeps all of it short, current and right for
   each system. */
import { APP_NAME } from '../platform'
import type { Panel, SettingsTab } from './types'

export const HELP_TOPIC_IDS = ['Getting started', 'Sending files', 'Clipboard', 'Shelf', 'Connection and speed', 'Privacy', 'Report a problem'] as const
export type HelpTopicId = (typeof HELP_TOPIC_IDS)[number]

/** A key under an answer: to a screen of Ithmo's, to a page of the system's settings, or
    one that does it right there */
export type HelpKey = { label: string } & ({ panel: Panel; tab?: SettingsTab } | { url: string } | { does: 'report' })

export interface HelpQuestion {
  q: string
  /** What to do, or the answer in one line */
  a: string
  /** Why, or what else there is to know */
  why?: string
  keys?: HelpKey[]
}
export interface HelpTopic {
  title: HelpTopicId
  questions: HelpQuestion[]
}

const DEVICES: HelpKey = { label: 'Open Settings → Devices', panel: 'settings', tab: 'devices' }
const CLIPBOARD: HelpKey = { label: 'Open Clipboard', panel: 'clipboard' }
/** The key on Help's first page, below the topics (Mission 12, item 40) */
export const TIPS_AGAIN = 'Show tips again'
const REPORT: HelpKey = { label: 'Report a problem', does: 'report' }

export function helpTopics(side: 'mac' | 'win'): HelpTopic[] {
  const mac = side === 'mac'
  return [
    {
      title: 'Getting started',
      questions: [
        {
          q: 'How do I pair my other computer?',
          a: `Open ${APP_NAME} on both and press Pair beside the other one.`,
          why: 'Press Show code there and type it here. Both need the same network (Wi-Fi, a hotspot or a cable).',
        },
        { q: 'How do I add another computer later?', a: 'Press Pair another computer.', keys: [{ label: 'Pair another computer', panel: 'add' }] },
        {
          q: 'Is it my computer or someone else’s?',
          a: `Say which when ${APP_NAME} asks, right after pairing. Settings → Devices changes it.`,
          why: 'Your own get files, the clipboard and the Shelf. Someone else’s gets files, and copies you send by hand.',
          keys: [DEVICES],
        },
        {
          q: 'How do I update?',
          a: 'Open Settings and press Check for updates, at the top.',
          why: `When one is ready, press Restart ${APP_NAME} to update.`,
          keys: [{ label: 'Open Settings', panel: 'settings', tab: 'general' }],
        },
        { q: 'How do I see the tips again?', a: `Press ${TIPS_AGAIN} at the end of this page.` },
      ],
    },
    {
      title: 'Sending files',
      questions: [
        {
          q: 'How do I send files?',
          a: 'Drop files or folders on the window, or press Add files, then press Send.',
          why: 'With several computers, pick them at the top. What you add while it sends goes with it.',
        },
        {
          q: `Can I send from outside ${APP_NAME}?`,
          a: mac ? `Yes. In Finder, right-click files and choose Quick Actions → Send with ${APP_NAME}.` : `Yes. In File Explorer, right-click files and choose Send with ${APP_NAME}.`,
          why: mac ? `Or drop them on the ${APP_NAME} icon in the menu bar.` : 'On Windows 11 it’s under “Show more options”.',
        },
        {
          q: 'Who can send files to me?',
          a: 'Only computers you paired with, and a new one asks you first.',
          why: 'Settings → Devices sets each one to Ask, Always accept or Never.',
          keys: [DEVICES],
        },
        {
          q: 'Where do received files go?',
          a: 'Into Downloads, or where you chose. Settings → Received files shows it.',
          keys: [{ label: 'Open Settings → Received files', panel: 'settings', tab: 'received' }],
        },
        {
          q: 'Can I pause or cancel?',
          a: 'Yes. Press Pause, then Resume when you’re ready. Cancel ends it for good.',
          why: 'Only the computer that paused it can resume it, within 24 hours.',
        },
        {
          q: 'Where did my transfers go?',
          a: 'Open History, at the bottom of the window.',
          why: 'Removing a row there never deletes the files.',
          keys: [{ label: 'Open History', panel: 'history' }],
        },
      ],
    },
    {
      title: 'Clipboard',
      questions: [
        {
          q: 'How does it work?',
          a: 'Copy on one computer, paste on the other: ⌘V on a Mac, Ctrl+V on a PC.',
        },
        {
          q: 'How do I choose who gets it?',
          a: 'Open Clipboard, press Change and switch on the computers you want.',
          why: 'Someone else’s computer only gets what you send by hand.',
          keys: [CLIPBOARD],
        },
        { q: 'Can I send just once?', a: 'Yes. Open Clipboard and press Send clipboard.', keys: [CLIPBOARD] },
        {
          q: 'What’s in Recent?',
          a: 'The last 7 things copied here or received. Press Copy to use one again.',
          why: 'Each stays for a day, on this computer only.',
        },
      ],
    },
    {
      title: 'Shelf',
      questions: [
        { q: 'What is the Shelf?', a: 'A place to keep text you’ll want again.', why: 'It stays on your own computers.', keys: [{ label: 'Open the Shelf', panel: 'shelf' }] },
        { q: 'What does the lock do?', a: 'It hides an item as dots until you press the eye.' },
        {
          q: 'How do I remove something?',
          a: 'Press × and then the red Remove.',
          why: 'Settings → Advanced can clear all of it.',
          keys: [{ label: 'Open Settings → Advanced', panel: 'advanced' }],
        },
      ],
    },
    {
      title: 'Connection and speed',
      questions: [
        {
          q: 'No computers found?',
          a: `Open ${APP_NAME} on the other one, on the same network, then press Look again.`,
          ...(mac
            ? {
                why: `From macOS 15 on, turn on ${APP_NAME} under Local Network in System Settings.`,
                keys: [{ label: 'Open Local Network', url: 'x-apple.systempreferences:com.apple.preference.security?Privacy_LocalNetwork' }],
              }
            : { why: 'Still nothing? The Connection check says why.', keys: [{ label: 'Connection check', panel: 'doctor' as const }] }),
        },
        {
          q: `It says “Asleep”, “${APP_NAME} is closed there”, “On another network” or “Not found”.`,
          a: `Wake it, open ${APP_NAME} on it, and put both on the same network.`,
          why: 'Then it connects by itself.',
        },
        {
          q: 'My network keeps computers apart.',
          a: 'Use your home network or a hotspot, or type its address.',
          why: 'Guest, school and office Wi-Fi often do.',
          keys: [{ label: 'Type its address', panel: 'connect' }],
        },
        {
          q: 'Why is it slow?',
          a: 'Move closer to the router, or use a network cable.',
          why: `${APP_NAME} is as fast as your network. Walls, distance and other devices slow Wi-Fi down.`,
          keys: [REPORT],
        },
        {
          q: 'The Wi-Fi dropped during a send.',
          a: 'Nothing to do. It carries on by itself, also after a restart, for up to 24 hours.',
          why: 'Some routers take up to a minute to let two computers see each other.',
        },
      ],
    },
    {
      title: 'Privacy',
      questions: [
        { q: 'Does anything go through a server?', a: 'No. Everything goes straight between your paired computers, encrypted.' },
        // (on a Mac Firefox and Safari don't say where in them something was copied: measured, 28 December 2026)
        mac
          ? { q: 'What isn’t sent?', a: 'What apps mark as private, and passwords saved in Chrome or Edge.', why: 'Passwords from web pages, Safari and Firefox go. Send anyway sends a private one.' }
          : { q: 'What isn’t sent?', a: 'What apps mark as private, and passwords Ithmo can tell.', why: 'A password on a web page looks like any text, and goes. Send anyway sends a private one.' },
        { q: 'Who can pair with my computer?', a: 'Only someone you give the code to.', why: 'After ten wrong codes, pairing locks until you press Allow pairing again.' },
      ],
    },
    {
      title: 'Report a problem',
      questions: [
        {
          q: 'Something doesn’t work.',
          a: 'Open Details: it says what happened, in plain words.',
          why: 'The Connection check tests the way between your computers.',
          keys: [
            { label: 'Open Details', panel: 'details' },
            { label: 'Connection check', panel: 'doctor' },
          ],
        },
        {
          q: 'How do I report it?',
          a: `Press Report a problem, then send the saved file to whoever gave you ${APP_NAME}.`,
          why: 'Names, addresses and file names are hidden in it.',
          keys: [REPORT],
        },
        {
          q: `What does ${APP_NAME} run on?`,
          a: mac ? 'macOS 14 Sonoma and later, on Apple silicon and Intel.' : 'Windows 10 and 11, 64-bit.',
          ...(mac ? {} : { why: 'Windows 11 on ARM runs it through its built-in emulation.' }),
        },
      ],
    },
  ]
}

/** The topics' questions that hold every word typed (any case); empty: all of them */
export function searchHelp(topics: HelpTopic[], query: string): HelpTopic[] {
  const words = query.trim().toLowerCase().split(/\s+/).filter(Boolean)
  if (!words.length) return topics
  return topics
    .map((t) => ({ ...t, questions: t.questions.filter((x) => words.every((w) => `${t.title} ${x.q} ${x.a} ${x.why ?? ''}`.toLowerCase().includes(w))) }))
    .filter((t) => t.questions.length > 0)
}

/** Is the question about the tips in this list? Then their key stands under it: on the first page, and when it's
    what somebody searched for */
export const offersTips = (topics: HelpTopic[]): boolean => topics.some((t) => t.questions.some((x) => x.a.includes(TIPS_AGAIN)))
