import { useEffect, useRef, useState } from 'react'
import { useReducedMotion } from 'framer-motion'
import { ipc, native, type Track } from '../../ipc'
import { advance, height, newWave, path, settled } from './wavePath'
import { currentPosition, mediaAction } from './playback'

function formatTime(seconds: number) {
  const total = Math.floor(Math.max(0, seconds))
  const hours = Math.floor(total / 3600)
  const rest = String(total % 60).padStart(2, '0')
  return hours ? hours + ':' + String(Math.floor(total / 60) % 60).padStart(2, '0') + ':' + rest : Math.floor(total / 60) + ':' + rest
}

/** The seek bar. The played part is a line that moves with the sound and settles flat when paused. */
export function Seek({ track }: { track: Track }) {
  const [scrub, setScrub] = useState<number>()
  const [, tick] = useState(0)
  const line = useRef<SVGSVGElement>(null)
  const wave = useRef(newWave())
  const reduced = useReducedMotion()
  const duration = Math.max(0, track.end - track.start)
  const moving = track.playing && !reduced
  const position = scrub ?? currentPosition(track)

  const draw = useRef(() => {})
  draw.current = () => {
    const svg = line.current
    if (!svg) return
    const width = svg.clientWidth || 548
    // Live streams have no length, so the whole line moves and there is no playhead.
    const share = duration ? ((scrub ?? currentPosition(track)) - track.start) / duration : 1
    const end = Math.max(4, Math.min(1, Math.max(0, share)) * (width - 4))
    const [rest, played, head] = svg.children
    rest.setAttribute('d', 'M' + Math.min(width - 2, end + 8) + ' ' + height / 2 + 'H' + (width - 2))
    played.setAttribute('d', path(wave.current, end, width))
    head.setAttribute('x', String(end - 1))
  }

  useEffect(() => setScrub(undefined), [track])
  useEffect(() => draw.current())
  useEffect(() => {
    if (!track.playing || !duration) return
    const interval = window.setInterval(() => tick((count) => count + 1), 250)
    return () => window.clearInterval(interval)
  }, [track.playing, duration])

  useEffect(() => {
    let levels: number[] | null = null
    let previous = performance.now()
    let frame = requestAnimationFrame(function next(now) {
      advance(wave.current, levels, moving, Math.min(.1, Math.max(0, now - previous) / 1000))
      previous = now
      draw.current()
      if (moving || !settled(wave.current)) frame = requestAnimationFrame(next)
    })
    // Without the event the wave only idles, so a failed subscription is harmless.
    const listener = native && moving ? ipc.onLevels((next) => { levels = next }) : null
    return () => {
      cancelAnimationFrame(frame)
      void listener?.then((stop) => stop(), () => {})
    }
  }, [moving])

  function commit() {
    if (scrub === undefined) return
    mediaAction({ type: 'seek', seconds: scrub })
  }

  return (
    <div className="seek-area" data-live={!duration}>
      <div className="seek">
        <svg ref={line} aria-hidden="true">
          <path className="seek-rest" /><path className="seek-played" /><rect className="seek-head" width="5" height="18" y="6" rx="2.5" />
        </svg>
        <input type="range" aria-label="Playback position" min={track.start} max={Math.max(track.end, track.start + 1)} step={.1}
          aria-valuetext={formatTime(position - track.start) + ' of ' + formatTime(duration)}
          value={position} disabled={!track.canSeek || !duration}
          onChange={(event) => setScrub(event.target.valueAsNumber)} onPointerUp={commit} onKeyUp={commit} onBlur={commit} />
      </div>
      {duration > 0 && <div className="seek-times">
        <time aria-label="Elapsed time">{formatTime(position - track.start)}</time>
        <time aria-label="Time remaining">−{formatTime(track.end - position)}</time>
      </div>}
    </div>
  )
}
