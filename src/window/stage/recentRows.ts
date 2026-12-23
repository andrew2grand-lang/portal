/** The fewest rows of Recent on Send, and the most (§9) */
export const ROWS = [2, 5] as const
/** Send without Recent's rows and with the drop area as high as it is at the size Ithmo opens at: the
    headline, its line, the keys and Recent's own (px) */
const REST = 238
const DROP = 320
const ROW = 54

/** How many rows of Recent there's room for. The drop area comes first: a row more only where it
    keeps at least its usual height */
export const recentRows = (height: number) => Math.min(ROWS[1], Math.max(ROWS[0], Math.floor((height - REST - DROP) / ROW) || 0))
