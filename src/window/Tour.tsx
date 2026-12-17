// The tour over the real app (Mission 09 §3): a spotlight on one control and
// a card saying what to do; it moves on when the person does it. Step 1
// steps aside while the pairing sheet is open (a strip there instead); step 4
// points at the menu bar or tray, which the app can't dim or draw over.
import { useEffect } from 'react'
import { Spotlight } from '../components/Spotlight/Spotlight'
import { usePortal } from '../engine/context'
import { tourCard, tourProgress } from '../engine/tour'
import { useSide } from './WindowContext'

const TARGETS = { 1: '[data-tour="pair"]', 2: '[data-tour="drop"]', 3: '[data-tour="clipboard"]', 4: undefined } as const

export function TourLayer() {
  const { world, dispatch } = usePortal()
  const side = useSide()
  const tour = world.tour
  const next = tour ? tourProgress(world, tour) : null
  // The person did the thing: on to the next step
  useEffect(() => {
    if (next) dispatch({ type: 'tourTo', tour: next })
  }, [next?.step, next?.aside, dispatch]) // eslint-disable-line react-hooks/exhaustive-deps
  // Step 4: the real menu bar / tray icon pulses for a few seconds
  useEffect(() => {
    if (tour?.step === 4) dispatch({ type: 'pulseTrayIcon' })
  }, [tour?.step, dispatch])

  if (!tour || tour.aside) return null
  const card = tourCard(tour.step, world, side)
  return (
    <Spotlight
      target={TARGETS[tour.step]}
      corner={tour.step === 4 ? (side === 'mac' ? 'top-right' : 'bottom-right') : undefined}
      step={tour.step}
      total={4}
      title={card.title}
      text={card.text}
      keyLabel={card.key}
      onKey={() => (tour.step === 3 ? dispatch({ type: 'openPanel', panel: 'clipboard' }) : dispatch({ type: 'endTour' }))}
      onSkip={() => dispatch({ type: 'endTour' })}
    />
  )
}
