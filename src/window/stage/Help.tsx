/* Help (Mission 10 §6): seven topics with a small icon each, every one a short list of
   questions that open to a two- or three-line answer. Search keeps working;
   asking for a topic (the speed note's "Report it") opens at it. Show tips again and
   the report keys live in their answers. The words are in engine/help.ts. */
import { ArchiveIcon, CaretRightIcon, ClipboardIcon, LifebuoyIcon, LockSimpleIcon, MagnifyingGlassIcon, PaperPlaneTiltIcon, RocketLaunchIcon } from '@phosphor-icons/react'
import { useEffect, useMemo, useRef, useState } from 'react'
import type { ReactNode } from 'react'
import { Key } from '../../components/Key/Key'
import { TextField } from '../../components/TextField/TextField'
import { WifiIcon } from '../../components/WifiIcon/WifiIcon'
import { usePortal } from '../../engine/context'
import { helpTopics, searchHelp } from '../../engine/help'
import type { HelpTopicId } from '../../engine/help'
import { resetTips } from '../../engine/tips'
import { useSide } from '../WindowContext'
import { FeedbackKeys } from './Feedback'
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
  const { world, dispatch } = usePortal()
  const [q, setQ] = useState('')
  const [open, setOpen] = useState<Set<string>>(new Set())
  const [tipsBack, setTipsBack] = useState(false)
  const sections = useRef<HTMLDivElement>(null)
  const all = useMemo(() => helpTopics(side), [side])
  const shown = searchHelp(all, q)
  const searching = q.trim().length > 0
  const asked = world.helpTopic
  // Opened at a topic (the speed note's "Report it"): that topic first, its report question open
  useEffect(() => {
    if (!asked) return
    const topic = all.find((t) => t.title === asked)
    if (topic) setOpen(new Set(topic.questions.filter((x) => x.action === 'report').map((x) => `${topic.title}|${x.q}`)))
    sections.current?.querySelector(`[data-topic="${CSS.escape(asked)}"]`)?.scrollIntoView({ block: 'start' })
  }, [asked, all])
  const toggle = (id: string) =>
    setOpen((o) => {
      const next = new Set(o)
      if (!next.delete(id)) next.add(id)
      return next
    })
  return (
    <Pane onClose={() => dispatch({ type: 'openPanel', panel: null })}>
      <Head title="Help" />
      <TextField label="Search Help" labelHidden icon={<MagnifyingGlassIcon />} value={q} onChange={setQ} placeholder="Search Help" />
      {shown.length === 0 && <p className={s.aside}>Nothing in Help matches that.</p>}
      <div ref={sections} className={s.helpTopics}>
        {shown.map((t) => (
          <section key={t.title} className={s.helpCard} aria-label={t.title} data-topic={t.title}>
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
                        {x.a.map((p) => (
                          <p key={p} className={s.helpPara}>
                            {p}
                          </p>
                        ))}
                        {x.action === 'showTips' && (
                          <div className={s.helpAction}>
                            <Key
                              size="sm"
                              onClick={() => {
                                resetTips()
                                setTipsBack(true)
                              }}
                            >
                              Show tips again
                            </Key>
                            {tipsBack && <span className={s.helpDone}>They’ll show again.</span>}
                          </div>
                        )}
                        {x.action === 'report' && <FeedbackKeys />}
                      </div>
                    )}
                  </li>
                )
              })}
            </ul>
          </section>
        ))}
      </div>
    </Pane>
  )
}
