import { useEffect, useRef } from 'react'
import { ipc, native, type BatteryStatus, type Gesture } from '../ipc'
import { report, useShell } from '../store/shell'
import { BrandMark } from './BrandMark'
import { doze, eyes, gestureOn, moves, newPose, strengths, type Move } from './gestures'
import { drawSplit, endSplit, splitTime } from './split'
import { beat, dance, hear, newGroove, relaxed, resting } from './groove'

const DOZE_AFTER = 60_000
const still = window.matchMedia('(prefers-reduced-motion: reduce)')

/** Every live face in this window shares one mood, so they always move together. */
const faces = new Set<SVGSVGElement>()
let active: { id: Move; start: number }[] = []
let groove = newGroove()
let pointer: { x: number; y: number } | null = null
const look = { x: 0, y: 0 }
let ringing = false
let lastInput = 0
let nextBlink = 0
let asleep = 0
let demoUntil = 0
let demoBeat = 0
let lastFrame = 0
let owed = 0
let frame = 0
let timer = 0

const on = (gesture: Gesture) => gestureOn(useShell.getState().config, gesture)

function kick() {
  window.clearTimeout(timer)
  timer = 0
  if (!frame && faces.size) frame = requestAnimationFrame(draw)
}

/** Plays a gesture now, also when it is turned off, so Settings can show it. */
export function play(id: Move | 'music') {
  const now = performance.now()
  if (id === 'music') {
    demoUntil = now + 4500
    demoBeat = now
    groove.loud = .5
  } else {
    // A blink can happen during another move. Two other moves cannot run together.
    active = active.filter((move) => (move.id === 'blink') !== (id === 'blink'))
    active.push({ id, start: now })
    if (id !== 'blink') nextBlink = Math.max(nextBlink, now + moves[id][0] + 900)
  }
  kick()
}

const splitting = () => active.some(({ id }) => id === 'split')
const react = (id: Move) => { if (on(id) && !splitting()) play(id) }

function place(svg: SVGSVGElement, pose: ReturnType<typeof newPose>) {
  const face = svg.querySelector('g')
  if (!face) return
  face.setAttribute('transform',
    `translate(${32 + pose.x} ${50 + pose.y}) rotate(${pose.turn}) scale(${pose.wide} ${pose.tall}) translate(-32 -50)`)
  face.querySelectorAll('.eyes').forEach((eye, index) => {
    const middle = index ? 40 : 24
    eye.setAttribute('transform', `translate(${middle + look.x} ${39 + look.y}) scale(1 ${Math.max(.06, index ? pose.right : pose.left)}) translate(${-middle} -39)`)
  })
}

function draw(now: number) {
  frame = 0
  if (!faces.size) return
  const { config, track } = useShell.getState()
  const pose = newPose()
  if (still.matches || !config.gesturesEnabled) {
    active = []
    groove = newGroove()
    look.x = look.y = asleep = demoUntil = 0
    faces.forEach((face) => { endSplit(face); place(face, pose) })
    return
  }
  const amount = strengths[config.gestureStrength][1]
  const demo = now < demoUntil
  const dancing = demo || track.playing && on('music')
  const tired = on('sleep') && !track.playing && !ringing && !active.length && !demo && now - lastInput > DOZE_AFTER

  if (demo && now > demoBeat) {
    demoBeat += 577
    beat(groove, .75)
  }
  if (on('blink') && now > nextBlink && asleep < .1) {
    active.push({ id: 'blink', start: now })
    nextBlink = now + (Math.random() < .18 ? 260 : 2600 + Math.random() * 3200)
  }
  if (ringing && on('alarm') && !active.some(({ id }) => id !== 'blink')) active.push({ id: 'alarm', start: now })

  const box = pointer && on('look') ? faces.values().next().value!.getBoundingClientRect() : null
  const x = box ? pointer!.x - box.left - box.width / 2 : 0
  const y = box ? pointer!.y - box.top - box.height / 2 : 0
  const reach = Math.hypot(x, y) || 1
  const near = Math.min(1, reach / 120)
  const target = { x: x / reach * 2.6 * near, y: y / reach * 2 * near }

  // The springs move in fixed steps, so the motion is the same on every screen's refresh rate.
  owed = Math.min(8, owed + (now - lastFrame) * .06)
  lastFrame = now
  for (; owed >= 1; owed--) {
    dance(groove, dancing)
    look.x += (target.x - look.x) * .16
    look.y += (target.y - look.y) * .16
    asleep += (Number(tired) - asleep) * (tired ? .035 : .25)
  }

  pose.turn += groove.sway * amount
  pose.y += groove.bob * .95 * amount
  pose.tall -= groove.bob * .022 * amount
  pose.wide += groove.bob * .014 * amount
  eyes(pose, relaxed(groove))
  if (asleep > .005) doze(pose, asleep, now / 1000, amount)
  active = active.filter(({ id, start }) => now - start < moves[id][0])
  for (const { id, start } of active) moves[id][1](Math.max(0, now - start) / moves[id][0], pose, amount)
  const split = active.find(({ id }) => id === 'split')
  faces.forEach((face) => {
    place(face, pose)
    if (split) drawSplit(face, Math.max(0, now - split.start) / splitTime, amount, { ...pose, lookX: look.x, lookY: look.y })
    else endSplit(face)
  })

  const busy = dancing || active.length > 0 || !resting(groove) || Math.hypot(target.x - look.x, target.y - look.y) > .02 ||
    (tired ? asleep < .98 : asleep > .005)
  if (busy) {
    kick()
    return
  }
  // Nothing moves until the next blink or nap. A sleeping face only breathes, which needs few frames.
  const waits = [on('blink') && !tired ? nextBlink - now : Infinity, tired ? 66 : on('sleep') && !track.playing ? lastInput + DOZE_AFTER - now + 20 : Infinity]
  const wait = Math.min(...waits)
  if (Number.isFinite(wait)) timer = window.setTimeout(kick, Math.max(16, wait))
}

function moved(event: PointerEvent) {
  pointer = { x: event.clientX, y: event.clientY }
  input()
}

function left() {
  pointer = null
  kick()
}

function input() {
  lastInput = performance.now()
  kick()
}

function attach(face: SVGSVGElement) {
  if (!faces.size) {
    const now = performance.now()
    lastInput = lastFrame = now
    nextBlink = now + 1800
    window.addEventListener('pointermove', moved)
    window.addEventListener('pointerdown', input)
    window.addEventListener('wheel', input, { passive: true })
    window.addEventListener('keydown', input)
    document.documentElement.addEventListener('pointerleave', left)
    still.addEventListener('change', kick)
  }
  faces.add(face)
  kick()
  return () => {
    faces.delete(face)
    endSplit(face)
    if (faces.size) return
    cancelAnimationFrame(frame)
    window.clearTimeout(timer)
    frame = timer = asleep = demoUntil = look.x = look.y = 0
    active = []
    groove = newGroove()
    pointer = null
    window.removeEventListener('pointermove', moved)
    window.removeEventListener('pointerdown', input)
    window.removeEventListener('wheel', input)
    window.removeEventListener('keydown', input)
    document.documentElement.removeEventListener('pointerleave', left)
    still.removeEventListener('change', kick)
  }
}

/** BERU's face with its gestures. */
export function LiveFace({ label }: { label?: string }) {
  const face = useRef<SVGSVGElement>(null)
  const config = useShell((state) => state.config)
  const playing = useShell((state) => state.track.playing)
  useEffect(() => attach(face.current!), [])
  useEffect(kick, [config, playing])
  return <BrandMark label={label} ref={face} />
}

/** Connects the gestures to what happens while the panel is open. */
export function usePanelGestures(expanded: boolean, battery?: BatteryStatus | null) {
  const listening = useShell((state) => state.track.playing && gestureOn(state.config, 'music'))
  const opened = useRef(false)
  const wasPlugged = useRef<boolean>(undefined)
  const plugged = battery ? battery.charging || battery.pluggedIn : undefined
  const low = plugged === false && battery!.percent !== null && battery!.percent <= 20

  useEffect(() => {
    react(opened.current ? 'tap' : 'wake')
    opened.current = true
  }, [expanded])

  useEffect(() => {
    if (plugged && wasPlugged.current === false) react('charge')
    wasPlugged.current = plugged
  }, [plugged])

  useEffect(() => {
    if (!low) return
    const first = window.setTimeout(() => react('low'), 1400)
    const again = window.setInterval(() => react('low'), 20_000)
    return () => { window.clearTimeout(first); window.clearInterval(again) }
  }, [low])

  useEffect(() => {
    if (!native) return
    let current = true
    const ring = (state: string) => { if (current) { ringing = state === 'ringing'; kick() } }
    const listeners = [ipc.onAlarm(({ state }) => ring(state)), ipc.onDownloaded(() => { if (current) react('charge') }),
      ipc.onSplit(() => { if (current) react('split') })]
    void ipc.alarm().then(({ state }) => ring(state)).catch(report)
    return () => {
      current = false
      ringing = false
      for (const listener of listeners) void listener.then((stop) => stop()).catch(report)
    }
  }, [])

  useEffect(() => {
    if (!native || !listening) return
    const listener = ipc.onLevels((levels) => {
      if (levels) hear(groove, levels, performance.now())
      else groove.punch *= .95
    })
    return () => { void listener.then((stop) => stop()).catch(report) }
  }, [listening])
}

/** A click on the notch itself, not on one of its controls. */
export function tapped(target: EventTarget) {
  if (target instanceof Element && !target.closest('button, input, select, textarea, a, [role=slider]')) react('tap')
}
