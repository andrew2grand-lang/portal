/** The Ithmo mark (brand/02-mark): five shapes on a 264-unit grid. Drawn in
    the current colour; about 11 × 16 in the title bar. */
export function IthmoMark({ height = 16 }: { height?: number }) {
  return (
    <svg width={(height * 564) / 864} height={height} viewBox="0 0 564 864" aria-hidden focusable="false">
      <path
        fill="currentColor"
        d="M0,0H264V264A264,264 0 0 1 0,0Z M300,264A264,264 0 0 1 564,0V264Z M0,300H264A264,264 0 0 1 0,564Z M0,600A264,264 0 0 1 264,864H0Z M300,300A264,264 0 0 1 564,564V864H300Z"
      />
    </svg>
  )
}
