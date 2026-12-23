/* The second computer: `examples/peer.rs --orders`, a real core on this computer's own loopback.
   It does what it's told and says what happens (one JSON object a line, after "@ "). */
import { spawn } from 'node:child_process'
import { createInterface } from 'node:readline'
import { sleep, until } from './wait.mjs'

export class Peer {
  #child
  #run
  #answers = new Map()
  #orders = 0
  #at = 0
  events = []
  said = []
  running = false

  constructor(program, args) {
    this.#run = (more = []) => {
      const child = (this.#child = spawn(program, [...args, ...more], { stdio: ['pipe', 'pipe', 'inherit'] }))
      this.running = true
      this.ended = new Promise((done) =>
        child.once('exit', (code) => {
          this.running = false
          done(code ?? -1)
        }),
      )
      this.#answers.clear()
      this.#orders = 0
      createInterface({ input: child.stdout }).on('line', (line) => {
        this.said.push(line)
        if (!line.startsWith('@ ')) return
        const told = JSON.parse(line.slice(2))
        // (the answer remembers how far the events were: what comes right behind it is news)
        if (told.answer) this.#answers.set(told.n, { ...told, at: this.events.length })
        else this.events.push({ ...told, heard: Date.now() })
      })
      child.stdin.on('error', () => {})
    }
    this.#run()
  }

  /** `never dials`: only the app connects, so everything goes through the relay it was told of */
  static async start(program, { name, data, receive, toldPort, more = [] }) {
    const peer = new Peer(program, [
      ...['--orders', '--loopback', '--no-mdns', '--no-broadcast', '--never-dials'],
      ...['--name', name, '--data', data, '--receive', receive],
      ...(toldPort ? ['--told-port', String(toldPort)] : []),
      ...more,
    ])
    const { id, port } = await peer.event('ready', () => true, 20_000)
    return Object.assign(peer, { name, id, port, receive })
  }

  /** Gives an order and waits until it's done. What happened before it is over: `event` goes on
      from here. */
  async order(order) {
    const n = ++this.#orders
    this.#child.stdin.write(`${order}\n`)
    const answer = await until(`${this.name} answers “${order.slice(0, 80)}”`, () => this.#answers.get(n), 20_000)
    this.#at = answer.at
    if (!answer.ok) throw new Error(`${this.name}, told “${order.slice(0, 80)}”: ${answer.why}`)
    return answer
  }

  send = (...paths) => this.order(`send ${JSON.stringify(paths)}`)
  status = () => this.order('status')

  /** The next thing of this kind that happens there and fits */
  event(kind, fits = () => true, ms = 15_000) {
    return until(
      `${this.name ?? 'the other computer'} says: ${kind}`,
      () => {
        for (let i = this.#at; i < this.events.length; i++) {
          if (this.events[i].event !== kind || !fits(this.events[i])) continue
          this.#at = i + 1
          return this.events[i]
        }
        const last = this.events.findLast((e) => e.event === kind)
        const words = last && Object.entries(last).filter(([k, v]) => k !== 'event' && !['object', 'boolean'].includes(typeof v))
        if (last) throw new Error(`the last one was: ${words.map((w) => w.join(' ')).join(', ')}`)
        return null
      },
      ms,
    )
  }

  /** The same computer, started anew with these options, too: another version of Ithmo on it, say */
  async anew(...more) {
    await this.quit()
    this.now()
    this.#run(more)
    this.port = this.line.to = (await this.event('ready', () => true, 20_000)).port
  }

  /** From now on only what's new counts */
  now() {
    this.#at = this.events.length
  }

  async quit() {
    this.#child.stdin.write('quit\n')
    await Promise.race([this.ended, sleep(5000)])
    this.#child.kill('SIGKILL')
    await this.ended
  }
}
