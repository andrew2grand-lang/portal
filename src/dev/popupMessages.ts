/* Every message of the pop-up, for its preview and its checks (Mission 11 §7.1). The words are the
   core's own (crates/portal-core/src/news.rs, which popupMessages.test.ts holds this to), with
   made-up computers and files in them. Dev only. */
import type { CoreDoes, CoreMessage, CoreNewsIcon, CoreNewsKind } from '../core/bridge'

const LABELS: Record<CoreDoes, string> = {
  send_anyway: 'Send anyway',
  put_on_shelf: 'Put on Shelf',
  send_as_file: 'Send as file',
  send_clipboard: 'Send it now',
  copy: 'Copy',
  show: 'Show',
  decline: 'Decline',
  accept: 'Accept',
  ignore: 'Ignore',
  open: 'Open',
}
const key = (does: CoreDoes, main = false) => ({ does, label: LABELS[does], main })
const message = (kind: CoreNewsKind, icon: CoreNewsIcon, title: string | [name: string, words: string], line: string, keys: CoreMessage['keys'], { close = false, stays = 8000 as number | null, names = undefined as string[] | undefined } = {}): CoreMessage => ({
  kind,
  icon,
  title: typeof title === 'string' ? { words: title } : { name: title[0], words: title[1] },
  line,
  ...(names && { names }),
  keys,
  close,
  stays,
})
const copyShow = [key('copy'), key('show', true)]
const answer = { stays: null }
const closes = { close: true }

/** The core's table, row by row, under names of the preview's own (`?view=popup&msg=<name>`) */
export const MESSAGES: Record<string, CoreMessage> = {
  not_shared: message('not_shared', 'lock', 'Not shared', '“Tor Browser” marks copies as private', [key('send_anyway')], { close: true, stays: 5000 }),
  not_shared_picture: message('not_shared', 'lock', 'Not shared', 'A picture from Edge itself, not a web page', [key('send_anyway')], { close: true, stays: 5000 }),
  not_shared_password: message('not_shared', 'lock', 'Not shared', 'It may be a password from Edge', [key('send_anyway')], { close: true, stays: 5000 }),
  clipboard_sent: message('clipboard_sent', 'ok', 'Clipboard sent', 'To Desk PC', [], { stays: 2500 }),
  clipboard_not_sent: message('clipboard_not_sent', 'warn', 'Clipboard not sent', 'Desk PC isn’t connected right now', [key('put_on_shelf')], closes),
  arrived: message('arrived', 'photo', '3 photos arrived', 'From Desk PC · in Downloads', copyShow),
  arrived_many: message('arrived', 'file', '427 files arrived', 'From Desk PC · in one folder in Downloads', copyShow),
  sent: message('sent', 'ok', ['3gb.bin', 'sent'], 'To Desk PC', [], { stays: 5000 }),
  sent_to_three: message('sent', 'ok', '3 photos sent', 'To 3 computers', [], { stays: 5000 }),
  sent_in_part: message('sent', 'warn', '25 of 27 sent', '2 didn’t go: IMG_2042.heic and 1 more', [key('open')], closes),
  wants_to_send: message('wants_to_send', 'laptop', ['Anna’s laptop', 'wants to send'], '3 files, 24 MB', [key('decline'), key('accept', true)], answer),
  wants_to_pair: message('wants_to_pair', 'laptop', ['Anna’s laptop', 'wants to pair'], 'Open Ithmo to show the code', [key('ignore'), key('open', true)], answer),
  stopped: message('stopped', 'warn', 'Transfer stopped', 'Desk PC ran out of space', [key('open')], closes),
  // Mission 12 §37: not all of it came, and none of it went
  arrived_part: message('arrived', 'folder', '25 of 27 arrived', '2 didn’t come: IMG_2042.heic and 1 more', copyShow),
  nothing_sent: message('stopped', 'warn', 'Nothing was sent', 'OneDrive isn’t running on this PC', [key('open')], closes),
  nothing_arrived: message('stopped', 'warn', 'Nothing arrived', 'OneDrive isn’t running on Desk PC', [key('open')], closes),
  // Mission 12 §36: nothing has gone yet, and somebody has to say what to do
  cloud_asks: message('stopped', 'warn', '1 file didn’t come from iCloud', 'iCloud didn’t answer', [key('open')], closes),
  not_synced: message('not_synced', 'warn', 'Not synced', 'Too big for the clipboard', [key('send_as_file')], closes),
  not_synced_busy: message('not_synced', 'warn', 'Not synced', 'Couldn’t read that copy', [key('send_clipboard')], closes),
  not_synced_desktop: message('not_synced', 'warn', 'Not synced', 'It’s on the Desktop, where macOS asks first', [key('send_clipboard')], closes),
  shelf_full: message('shelf_full', 'warn', 'Shelf full', 'Items from Desk PC weren’t kept', [key('open')], closes),
  pairing_locked: message('pairing_locked', 'warn', 'Pairing is locked', 'Too many wrong codes, the last from Studio', [key('open')], closes),
  on_shelf: message('clipboard_sent', 'ok', 'On the Shelf', 'Your other computers have it there too', [], { stays: 2500 }),
  not_done: message('not_done', 'warn', 'Not copied', 'It isn’t in Downloads any more', [key('open')], closes),
  clipboard_private: message('clipboard_not_sent', 'warn', 'Clipboard not sent', '“Tor Browser” marks copies as private', [key('send_anyway')], closes),
  clipboard_files: message('clipboard_sent', 'file', 'Sending 3 files', 'To Desk PC', [], { stays: 2500 }),
  arrived_file: message('arrived', 'file', ['plan.pdf', 'arrived'], 'From Desk PC · in Downloads', copyShow),
  arrived_folder: message('arrived', 'folder', ['Site photos', 'arrived'], 'From Desk PC · in Downloads', copyShow),
  desktop_wants: message('wants_to_send', 'desktop', ['Studio', 'wants to send'], 'Site photos, 1.2 GB', [key('decline'), key('accept', true)], answer),
}

/** As long as it gets: names have up to 63 letters, a file's up to 255, and a reason has a name in it */
const COMPUTER = 'DESKTOP-4F7K2Q_Marketing_Department_Second_Floor_Meeting_Room-3'
const SPACES = 'Marketing Department Second Floor Meeting Room MacBook Pro'
const FILE = `The_Big_Kitchen_Renovation_${'Measurements_and_Photographs_'.repeat(6)}Final_Quote_2027.pdf`
export const LONG: Record<string, CoreMessage> = {
  long_app: message('not_shared', 'lock', 'Not shared', '“Microsoft Remote Desktop Connection Manager” marks copies as private', [key('send_anyway')], { close: true, stays: 5000 }),
  long_sent: message('clipboard_sent', 'ok', 'Clipboard sent', `To Marketing-Department-Laptop-03 and ${COMPUTER}`, [], { stays: 2500, names: ['Marketing-Department-Laptop-03', COMPUTER] }),
  long_away: message('clipboard_not_sent', 'warn', 'Clipboard not sent', `${COMPUTER} isn’t connected right now`, [key('put_on_shelf')], { ...closes, names: [COMPUTER] }),
  // (a Mac's name has spaces in it)
  long_spaces: message('clipboard_not_sent', 'warn', 'Clipboard not sent', `${SPACES} isn’t connected right now`, [key('put_on_shelf')], { ...closes, names: [SPACES] }),
  long_file: message('arrived', 'file', [FILE, 'arrived'], `From ${COMPUTER} · in Files_from_other_computers`, copyShow, { names: [COMPUTER, 'Files_from_other_computers'] }),
  long_part: message('arrived', 'file', '1,204 of 1,212 arrived', `8 didn’t come: ${FILE} and 7 more`, copyShow, { names: [FILE] }),
  long_ask: message('wants_to_send', 'laptop', ['Marketing-Department-Laptop-03', 'wants to send'], '1,204 files and 3 folders, 48.2 GB', [key('decline'), key('accept', true)], answer),
  long_pair: message('wants_to_pair', 'desktop', [COMPUTER, 'wants to pair'], 'Open Ithmo to show the code', [key('ignore'), key('open', true)], answer),
  // The longest that a transfer ends with (node/xfer.rs, failure_text), as news.rs cuts it to one line
  long_reason: message('stopped', 'warn', 'Transfer stopped', `“${FILE}” arrived damaged and was discarded`, [key('open')], closes),
  long_paused: message('stopped', 'warn', 'Transfer stopped', `It was paused for too long, so ${COMPUTER} removed what had arrived`, [key('open')], { ...closes, names: [COMPUTER] }),
  long_locked: message('pairing_locked', 'warn', 'Pairing is locked', `Too many wrong codes, the last from ${COMPUTER} (192.168.1.31)`, [key('open')], { ...closes, names: [COMPUTER] }),
  long_word: message('arrived', 'folder', ['Größenverhältnisse', 'arrived'], 'From Desk PC · in Downloads', copyShow),
}
