/* The Ithmo tile's sizes (Mission 09 §1.1): large on the welcome, medium on
   the pairing sheet, small on cards. */
export const TILE_PX = { lg: 96, md: 72, sm: 44 } as const
export type TileSize = keyof typeof TILE_PX

/* Every size is a whole, even number of pixels. The tile, the rings and the box then share one
   centre that falls on a pixel boundary: an odd ring around an even tile (or a 68.75 px ring) puts
   half a pixel between their centres, and each layer the web view paints them on can round that
   half pixel its own way, so the logo drifts inside its rings while the window moves. */
const even = (n: number) => Math.round(n / 2) * 2

/** The tile's size, to the nearest even pixel (a card that shrinks with the window asks for any size) */
export function tileSize(px: number): number {
  return even(px)
}

/** The rings' diameters for a tile: the large one's 150 / 216 / 280 at 96 px (the board's 215,
    made even), each to the nearest even pixel */
const RING_RATIO = [150 / 96, 215 / 96, 280 / 96]
export function ringSizes(tile: number, rings: number): number[] {
  return RING_RATIO.slice(0, rings).map((r) => even(tile * r))
}

/** The cluster's box: the outermost ring, or the tile when there are none */
export function boxSize(tile: number, rings: number): number {
  const t = tileSize(tile)
  return Math.max(t, ...ringSizes(t, rings))
}
