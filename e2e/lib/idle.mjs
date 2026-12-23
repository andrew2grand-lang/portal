/* What Ithmo costs while it does nothing (Mission 11 §12.5): the budget, and what was measured as a table. */

/** Of one core, in percent; and what goes between two connected computers: one small message every five seconds */
const BUDGET = { cpu: 0.5, messages: 12 }

const round = (n, to) => Math.round(n * 10 ** to) / 10 ** to
const sum = (all) => all.reduce((a, b) => a + b, 0)

export function cost({ seconds, processes, messages, data }) {
  const share = (some) => round((sum(some.map((p) => p.seconds)) / seconds) * 100, 2)
  const c = {
    own: share(processes.filter((p) => p.what === 'Ithmo')),
    all: share(processes),
    messages: round(sum(messages.minutes) / messages.minutes.length, 1),
    most: Math.max(...messages.minutes),
    bytes: Math.round(messages.bytes / messages.minutes.length),
  }
  const over = [
    ['all', c.all >= BUDGET.cpu],
    ['messages', c.messages > BUDGET.messages],
    ['data', Object.keys(data).length > 0],
  ]
  return { ...c, over: over.filter(([, is]) => is).map(([what]) => what) }
}

const files = (written) => {
  const all = Object.entries(written).map(([file, times]) => `${file} (${times} times)`)
  return all.length ? all.join(', ') : 'nothing'
}

/** One table for a system, before and after */
export function table(system, before, after) {
  const both = [before, after].map((m) => ({ ...m, ...cost(m) }))
  const row = (what, of, budget, name) => `| ${what} | ${both.map((m) => (name && m.over.includes(name) ? `**${of(m)}**` : of(m))).join(' | ')} | ${budget} |`
  return [
    `### ${system}: ten minutes of doing nothing`,
    '',
    `| | before (\`${before.commit}\`) | after (\`${after.commit}\`) | budget |`,
    '|---|---|---|---|',
    row('Processor time, Ithmo’s own process', (m) => `${m.own} %`, ''),
    row(`Processor time with the ${both.map((m) => m.processes.length - 1).filter((n, i, all) => all.indexOf(n) === i).join(' or ')} processes it started`, (m) => `${m.all} %`, `under ${BUDGET.cpu} %`, 'all'),
    row('Messages between the two computers, a minute', (m) => m.messages, BUDGET.messages, 'messages'),
    row('…in the busiest minute', (m) => m.most, ''),
    row('…bytes a minute', (m) => m.bytes, ''),
    row('Written in its own data folder', (m) => files(m.data), 'nothing', 'data'),
    row('Files the page’s engine wrote beside it', (m) => Object.keys(m.page).length, ''),
    row('Lines in its log', (m) => m.log.length || 'none', 'a rare one'),
    '',
  ].join('\n')
}
