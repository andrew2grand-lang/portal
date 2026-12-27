/* Help (Mission 10 §6, Mission 11 §11.1): seven topics with a small icon each, every one a
   short list of questions. An answer's first line says what to do, in the strongest text
   colour; why comes under it, a shade quieter; then a key that goes where it sends you.
   Below them, on the first page, the key that brings the tips back (Mission 12, item 40).
   Search keeps working. The words are in engine/help.ts. */
import { ArchiveIcon, CaretRightIcon, ClipboardIcon, LifebuoyIcon, LockSimpleIcon, MagnifyingGlassIcon, PaperPlaneTiltIcon, RocketLaunchIcon } from '@phosphor-icons/react'
import { useMemo, useState } from 'react'
import type { ReactNode } from 'react'
import { Key } from '../../components/Key/Key'
import { opensSheet } from '../../components/Sheet/opensSheet'
import { TextField } from '../../components/TextField/TextField'
import { WifiIcon } from '../../components/WifiIcon/WifiIcon'
import { usePortal } from '../../engine/context'
import { TIPS_AGAIN, helpTopics, offersTips, searchHelp } from '../../engine/help'
import type { HelpKey, HelpTopicId } from '../../engine/help'
import { useSide } from '../WindowContext'
import s from './Stage.module.css'
import { Head, Pane } from './parts'

const icons: Record<HelpTopicId, ReactNode> = {
  'Getting started': <RocketLaunchIcon />,
  'Sending files': <PaperPlaneTiltIcon />,
  Clipboard: <ClipboardIcon />,
  Shelf: <ArchiveIcon />,
  'Connection and speed': <WifiIcon size={16} weight="regular" />,
  Privacy: <LockSimpleIcon />,
  'Report a problem': <LifebuoyIcon />,
}

export function HelpView() {
  const side = useSide()
  const { dispatch } = usePortal()
  const [q, setQ] = useState('')
  const [open, setOpen] = useState<Set<string>>(new Set())
  const [tipsBack, setTipsBack] = useState(false)
  const all = useMemo(() => helpTopics(side), [side])
  const shown = searchHelp(all, q)
  const searching = q.trim().length > 0
  const toggle = (id: string) =>
    setOpen((o) => {
      const next = new Set(o)
      if (!next.delete(id)) next.add(id)
      return next
    })
  const press = (k: HelpKey) => {
    if ('panel' in k) dispatch({ type: 'openPanel', panel: k.panel, topic: k.tab })
    else if ('url' in k) dispatch({ type: 'openUrl', url: k.url })
    else dispatch({ type: 'openReport' })
  }
  const tipsAgain = () => {
    dispatch({ type: 'showTipsAgain' })
    setTipsBack(true)
  }
  return (
    <Pane onClose={() => dispatch({ type: 'openPanel', panel: null })}>
      <Head title="Help" />
      <TextField label="Search Help" labelHidden icon={<MagnifyingGlassIcon />} value={q} onChange={setQ} placeholder="Search Help" />
      {shown.length === 0 && <p className={s.aside}>Nothing in Help matches that.</p>}
      <div className={s.helpTopics}>
        {shown.map((t) => (
          <section key={t.title} className={s.helpCard} aria-label={t.title}>
            <h3 className={s.helpHead}>
              <span className={s.helpIcon} aria-hidden>
                {icons[t.title]}
              </span>
              {t.title}
            </h3>
            <ul className={s.helpQs}>
              {t.questions.map((x) => {
                const id = `${t.title}|${x.q}`
                const expanded = searching || open.has(id)
                const panel = `help-${id.replace(/\W+/g, '-')}`
                return (
                  <li key={id} className={s.helpQ}>
                    <button type="button" className={s.helpQBtn} aria-expanded={expanded} aria-controls={panel} onClick={() => toggle(id)}>
                      <CaretRightIcon className={s.helpCaret} weight="bold" aria-hidden />
                      {x.q}
                    </button>
                    {expanded && (
                      <div id={panel} className={s.helpA}>
                        <p className={s.helpDo}>{x.a}</p>
                        {x.why && <p className={s.helpWhy}>{x.why}</p>}
                        {x.keys && (
                          <div className={s.helpKeys}>
                            {x.keys.map((k) => (
                              <Key key={k.label} size="sm" onClick={opensSheet(() => press(k))}>
                                {k.label}
                              </Key>
                            ))}
                          </div>
                        )}
                      </div>
                    )}
                  </li>
                )
              })}
            </ul>
          </section>
        ))}
      </div>
      {offersTips(shown) && (
        <div className={s.helpEnd}>
          <Key size="sm" onClick={tipsAgain}>
            {TIPS_AGAIN}
          </Key>
          <span className={s.helpDone} role="status">
            {tipsBack && 'They’ll show again.'}
          </span>
        </div>
      )}
    </Pane>
  )
}
