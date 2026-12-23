/** How BERU moves to music: the feel of the song, worked out from its live levels, and the head motion that follows it. */
export type Groove = {
  last: number[]; usual: number; lastBeat: number
  /** 0 to 1: how hard the beats hit, and how loud the song is. */
  punch: number; loud: number
  side: number; sway: number; bob: number; speed: number; clock: number; presence: number
}

export const newGroove = (): Groove => ({
  last: [], usual: 0, lastBeat: 0, punch: 0, loud: 0, side: 1, sway: 0, bob: 0, speed: 0, clock: 0, presence: 0,
})

export const smooth = (t: number) => { const x = Math.max(0, Math.min(1, t)); return x * x * (3 - 2 * x) }

const calm = (groove: Groove) => 1 - smooth((groove.punch - .2) / .25)
const drive = (groove: Groove) => groove.punch * (.4 + .6 * groove.loud)
const hype = (groove: Groove) => smooth((drive(groove) - .5) / .25)

export function beat(groove: Groove, strength: number) {
  groove.punch += (strength - groove.punch) * .35
  groove.side = -groove.side
  groove.speed += (1 - calm(groove)) * (.15 + 1.9 * drive(groove))
}

/** Listens to one set of levels, bass first. BERU gets about 30 of them a second. */
export function hear(groove: Groove, levels: number[], now: number) {
  const rise = levels.reduce((sum, level, band) =>
    sum + Math.max(0, level - (groove.last[band] ?? level)) * (band < 2 ? 1 : band < 4 ? .5 : .15), 0)
  groove.last = levels
  const average = levels.reduce((sum, level) => sum + level, 0) / levels.length
  groove.loud += (Math.min(1, Math.max(levels[0], levels[1]) * .6 + average * .9) - groove.loud) * .05
  groove.punch *= .992
  // A beat is a jump in the bass that stands out from the last second or so.
  if (rise > groove.usual * 2 + .03 && now - groove.lastBeat > 270) {
    groove.lastBeat = now
    beat(groove, Math.min(1, rise * 2.4))
  }
  groove.usual += (rise - groove.usual) * .06
}

/** Moves the head on by a sixtieth of a second. */
export function dance(groove: Groove, playing: boolean) {
  groove.clock += 1 / 60
  groove.presence += (Number(playing) - groove.presence) * .05
  const slow = calm(groove)
  const target = playing ? slow * Math.sin(groove.clock * 1.73) * 5 + (1 - slow) * groove.side * (6.5 - 3.5 * hype(groove)) : 0
  groove.sway += (target - groove.sway) * (.05 + .08 * (1 - slow))
  groove.speed = (groove.speed - groove.bob * .055) * .84
  groove.bob += groove.speed
}

/** Calm songs also make BERU's eyes heavy. */
export const relaxed = (groove: Groove) => 1 - .28 * calm(groove) * groove.presence

export const resting = ({ sway, bob, speed, presence }: Groove) =>
  Math.abs(sway) < .03 && Math.abs(bob) < .03 && Math.abs(speed) < .01 && presence < .02
