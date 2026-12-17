// The Wi-Fi symbol, option A (Mission 09 §1.2, ref 11): two arcs and a dot,
// round caps, in the current colour. Drawn on Phosphor's 24-px grid so it sits
// with the app's other icons; "light" matches their light weight at small sizes.
export function WifiIcon({ size = 16, weight = 'light', className }: { size?: number; weight?: 'light' | 'regular'; className?: string }) {
  const stroke = weight === 'light' ? 1.7 : 2.1
  return (
    <svg
      className={className}
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth={stroke}
      strokeLinecap="round"
      aria-hidden
      focusable="false"
    >
      <path d="M4.2 10.6a11 11 0 0 1 15.6 0" />
      <path d="M8 14.6a5.6 5.6 0 0 1 8 0" />
      <circle cx="12" cy="18.6" r={weight === 'light' ? 1.45 : 1.6} fill="currentColor" stroke="none" />
    </svg>
  )
}
