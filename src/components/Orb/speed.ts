/** The orb's pace from the transfer's speed (bytes/s), in steps of 0.1: about
    0.9× when slow, 1× around 10 MB/s, up to 1.6× at 100 MB/s and more. */
export function orbSpeed(bytesPerSecond: number): number {
  if (!(bytesPerSecond > 0)) return 1
  const x = 1 + 0.3 * Math.log10(bytesPerSecond / 10e6)
  return Math.round(Math.min(1.6, Math.max(0.9, x)) * 10) / 10
}
