/* The desktop's wallpaper, drawn (no image): dusk in the app's two
   transfer colours, blue where files leave and orange where they land,
   over rolling hills. About 1.5 KB of SVG. */
export function Wallpaper() {
  return (
    <div className="desk-wall" aria-hidden>
      <svg viewBox="0 0 1200 800" preserveAspectRatio="xMidYMid slice">
        <defs>
          <linearGradient id="wp-sky" x1="0" y1="0" x2="0" y2="1">
            <stop offset="0" stopColor="#141a44" />
            <stop offset=".38" stopColor="#3442b4" />
            <stop offset=".66" stopColor="#7d5fd6" />
            <stop offset=".86" stopColor="#d77ab8" />
            <stop offset="1" stopColor="#ffa36b" />
          </linearGradient>
          <radialGradient id="wp-blue" cx=".12" cy=".18" r=".62">
            <stop offset="0" stopColor="#4f6bff" stopOpacity=".75" />
            <stop offset="1" stopColor="#4f6bff" stopOpacity="0" />
          </radialGradient>
          <radialGradient id="wp-sun" cx=".82" cy=".86" r=".55">
            <stop offset="0" stopColor="#ffb27a" stopOpacity=".95" />
            <stop offset=".45" stopColor="#ff8a4c" stopOpacity=".4" />
            <stop offset="1" stopColor="#ff8a4c" stopOpacity="0" />
          </radialGradient>
          <linearGradient id="wp-h1" x1="0" y1="0" x2="1" y2="0">
            <stop offset="0" stopColor="#3d3fa6" />
            <stop offset=".55" stopColor="#8a56c4" />
            <stop offset="1" stopColor="#f08a74" />
          </linearGradient>
          <linearGradient id="wp-h2" x1="0" y1="0" x2="1" y2="0">
            <stop offset="0" stopColor="#252a78" />
            <stop offset=".6" stopColor="#5b3b9a" />
            <stop offset="1" stopColor="#c8616a" />
          </linearGradient>
          <linearGradient id="wp-h3" x1="0" y1="0" x2="1" y2="0">
            <stop offset="0" stopColor="#131748" />
            <stop offset=".6" stopColor="#2f2263" />
            <stop offset="1" stopColor="#6b3550" />
          </linearGradient>
        </defs>
        <rect width="1200" height="800" fill="url(#wp-sky)" />
        <rect width="1200" height="800" fill="url(#wp-blue)" />
        <rect width="1200" height="800" fill="url(#wp-sun)" />
        <path d="M0 548C170 500 330 586 560 548S940 470 1200 520V800H0Z" fill="url(#wp-h1)" opacity=".85" />
        <path d="M0 640C230 596 430 676 690 632S1040 590 1200 618V800H0Z" fill="url(#wp-h2)" opacity=".92" />
        <path d="M0 716C290 686 590 748 880 708S1130 690 1200 698V800H0Z" fill="url(#wp-h3)" />
      </svg>
    </div>
  )
}
