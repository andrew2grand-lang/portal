export const sleep = (ms) => new Promise((r) => setTimeout(r, ms))

/** Waits until `ask` comes to something, and returns it. What it came to last is in the error. */
export async function until(what, ask, ms = 8000) {
  const end = Date.now() + ms
  let last
  for (;;) {
    try {
      last = await ask()
      if (last) return last
    } catch (e) {
      last = e.message
    }
    if (Date.now() > end) throw new Error(`never happened in ${Math.round(ms / 1000)} s: ${what} (last: ${JSON.stringify(last)?.slice(0, 300)})`)
    await sleep(150)
  }
}
