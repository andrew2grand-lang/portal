/* What the end-to-end test (smoke.mjs) knows about before it starts. Both lists are held to: an
   entry that isn't needed any more fails the run.

   `on`: only on these systems (`process.platform`); everywhere when it's left out. */

const WINDOWS = ['win32']
const LINUX = ['linux']

/** Faults that are known and not mended yet. The check has to fail, for the reason in `says`; once
    it passes, the run fails until the line is gone from here. */
export const expected = []

/** Keys that are on screen in the walk and aren't pressed, each with the reason. `rare`: not on
    screen in every run. The names are as in the report ("place · name (role)", numbers as N). */
export const exceptions = []

export const on = { WINDOWS, LINUX }
