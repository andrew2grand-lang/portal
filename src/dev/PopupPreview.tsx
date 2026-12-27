/* The pop-up in a browser (Mission 11 §7.1):
     ?view=popup&msg=<name>   one message (popupMessages.ts), with a made-up app around it: point at it
     ?view=popup&msg=all      every message, small and open side by side, as in ref 11
     ?view=popup&msg=long     the longest names and reasons, the same way
   &theme=dark|light (else the computer's), &open=1: it opens by itself, &still=1: nothing happens by
   itself, &ground=none: see-through, as in the app, &at=0.4 with all or long: that far open. */
import { Popup } from '../window/Popup'
import { PopupRuler, PopupShape } from '../window/PopupShape'
import { usePopupLayout } from '../window/usePopupLayout'
import type { CoreMessage } from '../core/bridge'
import { LISTS } from './popupShell'
import s from './PopupPreview.module.css'

const q = new URLSearchParams(window.location.search)
const list = LISTS[q.get('msg') ?? '']
const theme = q.get('theme')
// (one message has its appearance from the made-up app)
if (list && (theme === 'dark' || theme === 'light')) document.documentElement.dataset.theme = theme

export function PopupPreview() {
  if (list) return <Board list={list} at={Number(q.get('at') ?? 1)} />
  return (
    <>
      {q.get('ground') !== 'none' && (
        <div className={s.desk}>
          <div className={s.paper} />
        </div>
      )}
      <Popup />
    </>
  )
}

function Board({ list, at }: { list: Record<string, CoreMessage>; at: number }) {
  return (
    <main className={s.board}>
      <h1 className="sr-only">The pop-up: every message, small and open</h1>
      {Object.entries(list).map(([name, message]) => (
        <div key={name} className={s.pair} data-message={name}>
          <Still message={message} at={0} />
          <Still message={message} at={at} />
        </div>
      ))}
    </main>
  )
}

/** One that stands still, this far open */
function Still({ message, at }: { message: CoreMessage; at: number }) {
  const [ruler, drawn] = usePopupLayout(0, message)
  const { small = 0, open = 0, lineFrom = 1, keysFrom = 1 } = drawn?.layout ?? {}
  return (
    <div className={s.still} style={{ width: small + (open - small) * at }}>
      <PopupRuler ref={ruler} message={message} />
      {drawn && <PopupShape message={message} layout={drawn.layout} open={at > 0.5} at={at} small={small} wide={open} line={at >= lineFrom ? 1 : 0} keys={at >= keysFrom ? 1 : 0} onPress={() => {}} />}
    </div>
  )
}
