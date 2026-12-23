// The largest empty rectangle in a card (Mission 11 §1.7), for overlap.mjs: an area with nothing in
// it, over a third of the card, on a screen that has something to fill it.

/** Of `area` { x, y, w, h }, the largest rectangle no thing of `ink` [{ x, y, w, h }] lies in, and its
    `share` of the area (0 to 1). Exact: it can only begin and end at the edge of something. */
export function largestHole(ink, area) {
  const [right, bottom] = [area.x + area.w, area.y + area.h]
  const inside = ink
    .map((r) => ({ x0: Math.max(r.x, area.x), y0: Math.max(r.y, area.y), x1: Math.min(r.x + r.w, right), y1: Math.min(r.y + r.h, bottom) }))
    .filter((r) => r.x1 > r.x0 && r.y1 > r.y0)
  const edges = (from, to, all) => [...new Set([from, to, ...all])].sort((a, b) => a - b)
  const xs = edges(area.x, right, inside.flatMap((r) => [r.x0, r.x1]))
  const ys = edges(area.y, bottom, inside.flatMap((r) => [r.y0, r.y1]))
  const [col, row] = [new Map(xs.map((x, i) => [x, i])), new Map(ys.map((y, i) => [y, i]))]
  const cols = xs.length - 1
  const full = ys.slice(1).map(() => new Uint8Array(cols))
  for (const r of inside) for (let y = row.get(r.y0); y < row.get(r.y1); y++) full[y].fill(1, col.get(r.x0), col.get(r.x1))

  // For each row, how far up every column is empty; the largest rectangle under that skyline
  let best = { x: area.x, y: area.y, w: 0, h: 0 }
  const top = new Float64Array(cols).fill(area.y)
  for (let y = 0; y < ys.length - 1; y++) {
    const floor = ys[y + 1]
    for (let x = 0; x < cols; x++) if (full[y][x]) top[x] = floor
    const stack = [] // [left edge, how far up it's empty], each taller than the one before
    for (let x = 0; x <= cols; x++) {
      const height = x < cols ? floor - top[x] : 0
      let left = xs[x]
      while (stack.length && stack.at(-1)[1] >= height) {
        const [from, h] = stack.pop()
        if (h * (xs[x] - from) > best.w * best.h) best = { x: from, y: floor - h, w: xs[x] - from, h }
        left = from
      }
      if (height > 0) stack.push([left, height])
    }
  }
  return { ...best, share: (best.w * best.h) / (area.w * area.h) }
}

/** Is there as much room on the other side of what's there as in `hole` (the largest one in `area`)?
    Then it stands in the middle, and nothing is missing: a picture and its words, a code. Above and
    below, or left and right; "as much": four fifths of it at least. */
export function inTheMiddle(ink, area, hole) {
  const opposite = (at, size, across, width) => {
    const beside = ink.filter((r) => r[across] < hole[across] + hole[width] && r[across] + r[width] > hole[across]).sort((a, b) => a[at] - b[at])
    const gaps = []
    let end = area[at]
    for (const r of beside) {
      if (r[at] > end) gaps.push([end, r[at] - end])
      end = Math.max(end, r[at] + r[size])
    }
    if (area[at] + area[size] > end) gaps.push([end, area[at] + area[size] - end])
    return gaps.some(([from, long]) => Math.abs(from - hole[at]) > 1 && long >= hole[size] * 0.8)
  }
  return opposite('y', 'h', 'x', 'w') || opposite('x', 'w', 'y', 'h')
}
