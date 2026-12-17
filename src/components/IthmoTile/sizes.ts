/* The Ithmo tile's sizes (Mission 09 §1.1): large on the welcome, medium on
   the pairing sheet, small on cards. */
export const TILE_PX = { lg: 96, md: 72, sm: 44 } as const
export type TileSize = keyof typeof TILE_PX

/** The rings' diameters for a tile: the large one's 150 / 215 / 280 at 96 px */
const RING_RATIO = [150 / 96, 215 / 96, 280 / 96]
export function ringSizes(tile: number, rings: number): number[] {
  return RING_RATIO.slice(0, rings).map((r) => tile * r)
}
