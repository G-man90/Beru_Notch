import { useEffect, useRef } from 'react'
import { useReducedMotion } from 'framer-motion'
import { ipc, native } from '../../ipc'
import { advance, height, newWave, path, width } from './wavePath'

const still = path({ ...newWave(), bands: Array<number>(8).fill(.45) })

export function Wave() {
  const line = useRef<SVGPathElement>(null)
  const reduced = useReducedMotion()

  useEffect(() => {
    if (reduced) {
      line.current?.setAttribute('d', still)
      return
    }
    const wave = newWave()
    let levels: number[] | null = null
    let previous = performance.now()
    let frame = requestAnimationFrame(function draw(now) {
      advance(wave, levels, Math.min(.1, Math.max(0, now - previous) / 1000))
      previous = now
      line.current?.setAttribute('d', path(wave))
      frame = requestAnimationFrame(draw)
    })
    const listener = native ? ipc.onLevels((next) => { levels = next }) : null
    return () => {
      cancelAnimationFrame(frame)
      // Without the event the wave only idles, so a failed subscription is harmless.
      void listener?.then((stop) => stop(), () => {})
    }
  }, [reduced])

  return (
    <svg className="media-wave" viewBox={'0 0 ' + width + ' ' + height} aria-hidden="true">
      <path ref={line} d={still} fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" />
    </svg>
  )
}
