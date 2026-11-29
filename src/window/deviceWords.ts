import type { Peer } from '../engine/types'

/** A paired computer's state, in a word or two (the device panel, the
    chooser, Settings → Devices) */
export const statusWords: Record<Peer['status'], string> = {
  connected: 'Connected',
  connecting: 'Connecting…',
  unreachable: 'Not reachable',
  disconnected: 'Disconnected',
  nearby: 'Not paired',
  incompatible: 'Older version',
  revoked: 'Removed this computer',
}

/** The dot's colour: connected green, trying hollow, trouble orange, else grey */
export type Presence = 'on' | 'trying' | 'warn' | 'off'
export function presenceOf(status: Peer['status'] | 'searching'): Presence {
  if (status === 'connected') return 'on'
  if (status === 'connecting') return 'trying'
  if (status === 'unreachable' || status === 'incompatible') return 'warn'
  return 'off'
}
