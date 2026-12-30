/* Every state of the real window the mock core can show (src/dev/mockCore.ts).
   Shared by the scenario index (/), the screenshots and the overlap test. */
export const scenarioList = [
  /** Mission 09: the welcome on a new install (any scenario: &first=1) */
  'first-run',
  'searching',
  'searching-long',
  'nearby',
  'revoked',
  /** Pairing by typed code (Mission 04 §2): asked here; showing the code;
      a wrong code typed there; typing it here; "Paired with"; locked */
  'pairing-incoming',
  'pairing-show',
  'pairing-wrong-there',
  'pairing-type',
  'pairing-wrong-here',
  'pairing-paired',
  'pairing-locked',
  'online',
  'online-ethernet',
  /** Paired, not connected yet: the core is still trying */
  'connecting',
  'offline',
  'disconnected',
  'incompatible',
  /** The other computer runs a newer version: update this one */
  'incompatible-self',
  'offer-in',
  /** Accept it and it's done 40 ms later: the arrival moment */
  'instant',
  /** Offered a moment ago; and a second later: somebody there has to answer */
  'offering',
  'offer-out',
  /** What's sent: `&items=1`, `&items=427`, `&items=5000`; `&done=58`: how far (%);
      `&list=open`: the list of it, opened */
  'sending',
  'receiving',
  /** Files added to a send (Mission 11 §3.2); and to somebody who's asked each time */
  'added',
  'added-asks',
  /** …and on the computer they come to */
  'added-in',
  /** Everything is there; it's being checked and put away */
  'finishing',
  /** Receiving from a computer something waits to be sent to (Mission 05 §1.5) */
  'next',
  /** How a transfer goes when it doesn't (Mission 11 §2.8): it answers, but nothing
      moves; the connection is gone; nobody has answered for ten seconds; it said goodbye
      (asleep, Ithmo closed there: Mission 12 §5), or this computer is on another network
      (§12); this computer has no network */
  'waiting',
  /** Files that are only in the cloud come first, all of them (Mission 12 §36): here, and on the other
      computer; one doesn’t come; and one the system has put back there on the way */
  'from-cloud',
  'from-cloud-in',
  'cloud-asks',
  'back-in-cloud',
  'reconnecting',
  'reconnecting-in',
  'looking',
  'asleep',
  'closed',
  'other-network',
  'no-network',
  /** It can't go on by itself (Mission 11 §2.7): asks here, waits there */
  'asks-gone',
  'asks-changed',
  'asks-twice',
  'asks-twice-in',
  'asks-away',
  'waiting-there',
  /** Pause pressed (Mission 07 §4.4.1): here, and on the other computer */
  'paused-here',
  'paused-there',
  /** Mission 08 §2.2: paused on both sides */
  'paused-both',
  /** What it held: `&got=photo|portrait|pdf|word|folder|three`; names that were taken: `&taken=1|3|60` */
  'done-in',
  'done-out',
  /** Not all of it went, or none of it (Mission 12 §37). `&missed=12`: so many didn’t */
  'done-part',
  'done-part-in',
  'nothing-sent',
  'nothing-arrived',
  /** What Received asks (Mission 11 §4.5, §8.2): 427 files at once; the first delivery ever.
      `&put=together|app_folder|numbered`: chosen already; `&stayed=1`: not all of it went along;
      `&dir=From the PC`: a receive folder of one's own; `&peer=DESKTOP-4F7K2Q`: from that computer */
  'done-many',
  'done-first',
  'failed',
  /** Cancel pressed here: the sender's and the receiver's screens */
  'cancelled',
  'cancelled-in',
  /** Mission 08 §2.3: cancelled on the other computer */
  'cancelled-there',
  'blocked-peer',
  'declined',
  'refused',
  /** Several devices at once (Mission 04 §3) */
  'many-sending',
  'many-mixed',
  'many-offers',
  'add-device',
] as const

export type Scenario = (typeof scenarioList)[number]
