/* Where files land, as pictures (Mission 11 §4.5, §8.2): loose, together in a folder, in the Ithmo
   folder, in a new folder each time. The same ones on the first delivery, on a big one and in
   Settings, so people recognise the setting when they meet it. Drawn at their own size, 136 × 64,
   the big folder's straight lines are on whole pixels (§4.3, scripts/drawn-edges.mjs). */
import { useId } from 'react'
import type { ReactNode } from 'react'
import mark from '../../../brand/02-mark/ithmo-mark-white.svg?raw'
import { Piece } from '../FileArt/Piece'
import s from './Places.module.css'

const inner = mark.replace(/^[\s\S]*?<svg[^>]*>/, '').replace(/<\/svg>[\s\S]*$/, '')
const box = /viewBox="([^"]+)"/.exec(mark)?.[1] ?? '0 0 24 24'

const useName = () => useId().replace(/[^a-zA-Z0-9]/g, '')

const SHEET = 'M-7-12.500H5l6 6V9.500a3 3 0 0 1-3 3H-7a3 3 0 0 1-3-3V-9.500a3 3 0 0 1 3-3Z'
const PRINT = 'M-9.500-10h19a3.500 3.500 0 0 1 3.500 3.500v13a3.500 3.500 0 0 1-3.500 3.500h-19a3.500 3.500 0 0 1-3.500-3.500v-13a3.500 3.500 0 0 1 3.500-3.500Z'
/* From 29 left of its middle to 29 right of it, from 19 above to 22 below; the front begins 8 above */
const BACK = 'M-29-14.500a4.500 4.500 0 0 1 4.500-4.500h12.500a5 5 0 0 1 3.800 1.700l1.800 2.100a4 4 0 0 0 3 1.200h27.900A4.500 4.500 0 0 1 29-9.500V12h-58Z'
const FRONT = 'M-29-3.500A4.500 4.500 0 0 1-24.500-8h49A4.500 4.500 0 0 1 29-3.500V17.500a4.500 4.500 0 0 1-4.500 4.500h-49A4.500 4.500 0 0 1-29 17.500Z'

function Page({ x, y, r }: { x: number; y: number; r: number }) {
  return (
    <g transform={`translate(${x} ${y}) rotate(${r})`}>
      <Piece id={useName()} d={SHEET} face="var(--page-1)" edge="var(--page-edge)" />
      <path d="M5-12.500v4a2 2 0 0 0 2 2h4Z" fill="var(--page-fold)" />
      <path className={s.lines} d="M-5.500-1.500h11M-5.500 2.500h11M-5.500 6.500h7" stroke="var(--page-line)" strokeWidth="1.400" strokeLinecap="round" />
    </g>
  )
}

function Photo({ x, y, r }: { x: number; y: number; r: number }) {
  const id = useName()
  return (
    <g transform={`translate(${x} ${y}) rotate(${r})`}>
      <Piece id={id} d={PRINT} face="var(--place-sky)" edge="none" />
      <circle cx="5" cy="-3.500" r="2.600" fill="var(--place-sun)" />
      <path d="M-13 5c5-4 9-3 13-.5s8 2 13-1.500V10h-26Z" fill="var(--place-hill)" clipPath={`url(#${id})`} />
      <Piece id={`${id}-edge`} d={PRINT} face="none" edge="var(--page-edge)" />
    </g>
  )
}

function Folder({ x, y, scale = 1, children, dim }: { x: number; y: number; scale?: number; children?: ReactNode; dim?: boolean }) {
  const id = useName()
  return (
    <g transform={`translate(${x} ${y}) scale(${scale})`} opacity={dim ? 0.75 : undefined}>
      <linearGradient id={`${id}-face`} x1="0" y1="0" x2="0" y2="1">
        <stop offset="0" stopColor="var(--folder-front-1)" />
        <stop offset="1" stopColor="var(--folder-front-2)" />
      </linearGradient>
      <Piece id={`${id}-back`} d={BACK} face="var(--folder-back)" edge="var(--folder-edge)" />
      {children}
      <Piece id={`${id}-front`} d={FRONT} face={`url(#${id}-face)`} edge="var(--folder-edge)" />
    </g>
  )
}

export type Art = 'loose' | 'together' | 'app_folder' | 'numbered'

const drawing: Record<Art, () => ReactNode> = {
  loose: () => (
    <>
      <Page x={22} y={36} r={-13} />
      <Photo x={52} y={27} r={8} />
      <Page x={78} y={38} r={-5} />
      <Page x={106} y={26} r={13} />
      <Photo x={129} y={39} r={-9} />
    </>
  ),
  together: () => (
    <Folder x={75} y={36}>
      <Page x={-13} y={-13} r={-9} />
      <Photo x={5} y={-13} r={5} />
      <Page x={18} y={-10} r={11} />
    </Folder>
  ),
  app_folder: () => (
    <>
      <Folder x={75} y={36}>
        <Page x={-10} y={-12} r={-7} />
        <Photo x={10} y={-12} r={7} />
      </Folder>
      <svg className={s.mark} x="67.500" y="35" width="15" height="15" viewBox={box} dangerouslySetInnerHTML={{ __html: inner }} />
    </>
  ),
  numbered: () => (
    <>
      <Folder x={39} y={33} scale={0.72} dim />
      <Folder x={111} y={33} scale={0.72} dim />
      <Folder x={75} y={37}>
        <Page x={-6} y={-12} r={-7} />
        <Photo x={11} y={-11} r={8} />
      </Folder>
    </>
  ),
}

export function PlaceArt({ of }: { of: Art }) {
  return (
    <svg className={s.art} data-art={`place-${of}`} viewBox="7 0 136 64" aria-hidden focusable="false">
      {drawing[of]()}
    </svg>
  )
}
