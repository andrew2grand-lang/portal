/* Help's words (Mission 10 §6): seven topics, each a short list of questions that
   open to a two- or three-line answer. Short sentences. help.test.ts keeps them
   short, current and right for each system. */
import { APP_NAME } from '../platform'

export const HELP_TOPIC_IDS = ['Getting started', 'Sending files', 'Clipboard', 'Shelf', 'Connection and speed', 'Privacy', 'Report a problem'] as const
export type HelpTopicId = (typeof HELP_TOPIC_IDS)[number]

export interface HelpQuestion {
  q: string
  /** The answer, a short paragraph or two */
  a: string[]
  /** A key under the answer: Show tips again, or the report keys */
  action?: 'showTips' | 'report'
}
export interface HelpTopic {
  title: HelpTopicId
  questions: HelpQuestion[]
}

export function helpTopics(side: 'mac' | 'win'): HelpTopic[] {
  const mac = side === 'mac'
  const paste = mac ? '⌘V' : 'Ctrl+V'
  return [
    {
      title: 'Getting started',
      questions: [
        {
          q: 'How do I pair my other computer?',
          a: [`Open ${APP_NAME} on both computers, on the same Wi-Fi. Press Pair beside the other one, then type the six digits it shows. A code works once, for two minutes.`],
        },
        { q: 'How do I add another computer later?', a: ['Press the + beside your computers at the top. Or use Settings → Devices → Pair another computer.'] },
        {
          q: 'Is it my computer or someone else’s?',
          a: [`Right after pairing, ${APP_NAME} asks. Your own computers get files, your clipboard (if you share it) and the Shelf. Someone else’s gets files only.`],
        },
        { q: 'How do I update?', a: [`Open Settings: Check for updates is at the top. When one is ready, press Restart ${APP_NAME}.`] },
        { q: 'How do I see the tips again?', a: ['The small tips show once on each screen. This brings them back.'], action: 'showTips' },
      ],
    },
    {
      title: 'Sending files',
      questions: [
        { q: 'How do I send files?', a: ['Drop files or folders on the window, or press Add files or Add folder, then Send. With several computers, press the ones to send to at the top.', 'Drop more while it sends: they go with it.'] },
        {
          q: `Can I send from outside ${APP_NAME}?`,
          a: [
            mac
              ? `In Finder, right-click files and choose Quick Actions → Send with ${APP_NAME}. Or drop them on the ${APP_NAME} icon in the menu bar.`
              : `In File Explorer, right-click files and choose Send with ${APP_NAME}. On Windows 11 it’s under “Show more options”.`,
          ],
        },
        { q: 'Who can send files to me?', a: ['A new pairing asks first. Settings → Devices sets each computer to Ask, Always accept or Never.'] },
        { q: 'Where do received files go?', a: [`Into Downloads, unless you change it in Settings → Received files. There you can also pick an ${APP_NAME} folder, or a new folder each time.`] },
        {
          q: 'Can I pause or cancel?',
          a: ['Pause keeps what arrived. The computer that paused it resumes it; either can cancel. If the connection drops, it continues by itself.'],
        },
        { q: 'Where did my transfers go?', a: ['History, beside Details at the bottom, lists what was sent and received here. Removing a row never deletes the files.'] },
      ],
    },
    {
      title: 'Clipboard',
      questions: [
        { q: 'How does it work?', a: [`Copy on one computer and paste on another. It goes by itself to the computers you chose, ready to paste with ${paste}.`] },
        {
          q: 'How do I choose who gets it?',
          a: ['The Clipboard sync switch beside the tabs turns sharing on or off. Press the line under it to pick the computers.'],
        },
        { q: 'Can I send just once?', a: ['Yes. Open Clipboard and press Send clipboard.'] },
        { q: 'What’s in Recent?', a: ['The last 7 things copied here or received, each for a day, on this computer only. Copy puts one back; the bookmark keeps it on the Shelf.'] },
      ],
    },
    {
      title: 'Shelf',
      questions: [
        { q: 'What is the Shelf?', a: ['A place to keep things on purpose, like text you’ll want again. It’s kept on your own computers only.'] },
        { q: 'What does the lock do?', a: ['A locked item stays hidden as dots until you press the eye. It goes only to your own computers.'] },
        {
          q: 'How do I remove something?',
          a: ['Press ×. It turns red and says Remove; press it again to remove the item.', 'Clear Shelf is in Settings → Advanced.'],
        },
      ],
    },
    {
      title: 'Connection and speed',
      questions: [
        {
          q: 'No computers found?',
          a: [
            `Make sure ${APP_NAME} is open on the other computer and both are on the same Wi-Fi. Then press Look again.`,
            ...(mac ? [`On a Mac, ${APP_NAME} needs Local Network: System Settings → Privacy & Security → Local Network.`] : []),
          ],
        },
        { q: 'A computer says “Asleep or off”. What now?', a: [`${APP_NAME} can’t find it right now. Open ${APP_NAME} there. It connects by itself and keeps trying.`] },
        {
          q: 'My network keeps computers apart.',
          a: ['Guest, school and office Wi-Fi often do. Use Settings → Advanced → Connect by IP with the address the other computer shows.'],
        },
        {
          q: 'Why is it slow?',
          a: [`It depends on your Wi-Fi: the router, how far away it is and what else is using the network. ${APP_NAME} sends as fast as your network allows.`, 'If it seems far too slow, see “How do I report it?” under Report a problem.'],
        },
        { q: 'The Wi-Fi dropped during a send.', a: ['It continues by itself when both computers can see each other again. Nothing is sent twice.'] },
      ],
    },
    {
      title: 'Privacy',
      questions: [
        { q: 'Does anything go through a server?', a: ['No. Everything goes straight between your paired computers, encrypted.'] },
        {
          q: 'What is never sent?',
          a: [`Anything an app marks as private, as password managers do. ${APP_NAME} tells you with a small “Not shared” note when it keeps a copy here.`],
        },
        { q: 'Who can pair with my computer?', a: ['Only someone you give the code to. After ten wrong codes, pairing locks until you press Allow pairing again.'] },
      ],
    },
    {
      title: 'Report a problem',
      questions: [
        { q: 'Something doesn’t work.', a: ['Details, at the bottom of the window, says what happened in plain words. Settings → Advanced has the connection check.'] },
        {
          q: 'How do I report it?',
          a: ['Press Send feedback, with the technical log ticked. The log holds names and addresses, so it’s saved in Downloads for you to send.'],
          action: 'report',
        },
        {
          q: `What does ${APP_NAME} run on?`,
          a: [mac ? 'macOS 11 Big Sur and later, Apple silicon and Intel.' : 'Windows 10 and 11, 64-bit. Windows 11 on ARM runs it through its built-in emulation.'],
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
    .map((t) => ({ ...t, questions: t.questions.filter((q) => words.every((w) => `${t.title} ${q.q} ${q.a.join(' ')}`.toLowerCase().includes(w))) }))
    .filter((t) => t.questions.length > 0)
}
