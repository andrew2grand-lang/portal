/** One piece of a drawing, a sheet or a card: its face, and just inside it an edge of one true pixel
    at whatever size it's drawn (Mission 11 §4.3). The line is two pixels wide on the piece's own
    outline and what lies outside the piece is cut off, so one whole pixel is left. A line of one
    pixel on the outline lies half outside, and one that's drawn along with the shape gets thinner
    with it: both are a grey haze on a 1080p monitor (scripts/drawn-edges.mjs). A piece in front
    covers the edge of the one behind, so no line is drawn twice. */
export function Piece({ id, d, face, edge }: { id: string; d: string; face: string; edge: string }) {
  return (
    <>
      <clipPath id={id}>
        <path d={d} />
      </clipPath>
      <path d={d} fill={face} />
      <path d={d} fill="none" stroke={edge} strokeWidth="2" vectorEffect="non-scaling-stroke" clipPath={`url(#${id})`} />
    </>
  )
}
