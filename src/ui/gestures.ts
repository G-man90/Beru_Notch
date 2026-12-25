import type { Config, Gesture } from '../ipc'
import { smooth } from './groove'
import { splitTime } from './split'

export const gestureNames: Record<Gesture, readonly [string, string]> = {
  blink: ['Blink', 'Every few seconds, with a double blink now and then.'],
  look: ['Eyes follow you', 'BERU watches your cursor while it is over the notch.'],
  wake: ['Wake up', 'A quick pop and wide eyes when the notch opens.'],
  tap: ['Tap and wink', 'A squish and a wink when you click the notch.'],
  music: ['Head bob', 'Sways to calm songs, nods to a groove, and bounces to loud, bass-heavy ones.'],
  alarm: ['Alarm shake', 'Shakes with wide eyes while an alarm rings.'],
  peek: ['Peek', 'Looks out of the closed notch when you point at it.'],
  charge: ['Happy hop', 'Two small hops when you plug in the charger or a download finishes.'],
  low: ['Tired', 'Droops with half-closed eyes when the battery is low.'],
  sleep: ['Doze off', 'Eyes close after a minute with nothing happening, and open when you come back.'],
  split: ['Split and merge', 'BERU stretches into two when DuoView starts, and the two run back together.'],
}

export const strengths = { subtle: ['Subtle', .55], normal: ['Normal', 1], playful: ['Playful', 1.5] } as const

export const gestureOn = (config: Config, gesture: Gesture) => config.gesturesEnabled && !config.gesturesOff.includes(gesture)

/** `left` and `right` are how open each eye is. */
export type Pose = { x: number; y: number; turn: number; wide: number; tall: number; left: number; right: number }

export const newPose = (): Pose => ({ x: 0, y: 0, turn: 0, wide: 1, tall: 1, left: 1, right: 1 })

const pulse = (t: number, start: number, end: number) => t < start || t > end ? 0 : Math.sin((t - start) / (end - start) * Math.PI)
const settle = (t: number) => Math.exp(-5 * t) * Math.sin(t * 17)

export function eyes(pose: Pose, open: number) {
  pose.left *= open
  pose.right *= open
}

export type Move = Exclude<Gesture, 'look' | 'music'>

/** How long each move takes in milliseconds, and the pose at time `t` (0 to 1). The closed notch has its own copy in face.rs. */
export const moves: Record<Move, readonly [number, (t: number, pose: Pose, amount: number) => void]> = {
  blink: [170, (t, pose) => eyes(pose, 1 - pulse(t, 0, 1) * .94)],
  wake: [900, (t, pose, amount) => {
    const pop = settle(t) * amount
    pose.tall += pop * .3
    pose.wide -= pop * .2
    pose.y -= pop * 5
    eyes(pose, t < .16 ? .1 + t * 5.6 : 1 + pulse(t, .16, .75) * .24)
  }],
  tap: [620, (t, pose, amount) => {
    const squash = settle(t) * amount
    pose.tall -= squash * .32
    pose.wide += squash * .24
    pose.y += squash * 4
    pose.turn += pulse(t, .05, .9) * 7 * amount
    pose.right *= 1 - smooth(t / .15) * (1 - smooth((t - .65) / .3)) * .92
  }],
  alarm: [1800, (t, pose, amount) => {
    const strength = Math.min(1, t * 8) * (1 - smooth((t - .82) / .18))
    pose.turn += Math.sin(t * 74) * 11 * strength * amount
    pose.x += Math.sin(t * 74 + 1) * 1.6 * strength * amount
    eyes(pose, 1 + .22 * strength)
  }],
  peek: [2200, (t, pose) => {
    pose.y -= 46 * (1 - smooth(t / .12) * (1 - smooth((t - .88) / .12)))
    eyes(pose, 1 - pulse(t, .35, .43) * .94)
  }],
  charge: [950, (t, pose, amount) => {
    const hop = pulse(t, .02, .42) + pulse(t, .48, .8) * .6
    const land = pulse(t, .4, .5) + pulse(t, .78, .92) * .6
    pose.y -= hop * 7 * amount
    pose.tall += (hop * .07 - land * .16) * amount
    pose.wide += (land * .12 - hop * .04) * amount
    eyes(pose, 1 - hop * .55)
  }],
  low: [3200, (t, pose, amount) => {
    const droop = smooth(t / .22) * (1 - smooth((t - .86) / .14))
    pose.y += droop * 2.6 * amount
    pose.turn -= droop * 6 * amount
    pose.tall -= droop * .07 * amount
    eyes(pose, 1 - droop * (.55 + pulse(t, .45, .7) * .35))
  }],
  sleep: [4200, (t, pose, amount) => doze(pose, smooth(t / .3) * (1 - smooth((t - .88) / .05)), t * 4.2, amount)],
  // Needs two heads, so split.ts draws it.
  split: [splitTime, () => {}],
}

export function doze(pose: Pose, asleep: number, seconds: number, amount: number) {
  eyes(pose, 1 - asleep * .93)
  pose.y += asleep * (1.4 + Math.sin(seconds * 2.6) * .9) * amount
  pose.turn += asleep * 4 * amount
}
