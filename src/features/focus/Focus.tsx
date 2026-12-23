import { useEffect, useState } from 'react'
import { ipc, native, type FocusAction, type FocusSnapshot } from '../../ipc'
import { report } from '../../store/shell'

const initial: FocusSnapshot = { phase: 'focus', deadlineMs: null, remainingMs: 1_500_000, focusMinutes: 25, breakMinutes: 5, completed: 0 }

export function Focus() {
  const [timer, setTimer] = useState(initial)
  const [remaining, setRemaining] = useState(initial.remainingMs)
  useEffect(() => {
    if (native) void ipc.focus().then(setTimer).catch(report)
  }, [])
  useEffect(() => {
    setRemaining(timer.remainingMs)
    const end = timer.deadlineMs
    if (!end) return
    function tick() {
      const left = Math.max(0, end! - Date.now())
      setRemaining(left)
      if (left === 0) {
        window.clearInterval(interval)
        void ipc.focus().then(setTimer).catch(report)
      }
    }
    const interval = window.setInterval(tick, 250)
    tick()
    return () => window.clearInterval(interval)
  }, [timer])

  function apply(action: FocusAction) { void ipc.focus(action).then(setTimer).catch(report) }
  const seconds = Math.ceil(remaining / 1000)
  return (
    <section className="module focus-module">
      <h2>Focus timer <span className="module-count">{timer.completed} finished</span></h2>
      <div className="focus-readout">
        <div className="focus-time">
          <span>{timer.phase === 'focus' ? 'Focus' : 'Break'}</span>
          <strong>{Math.floor(seconds / 60)}:{String(seconds % 60).padStart(2, '0')}</strong>
        </div>
        <div className="focus-actions">
          <button className="primary-button" onClick={() => apply({ type: timer.deadlineMs ? 'pause' : 'start' })}>{timer.deadlineMs ? 'Pause' : 'Start'}</button>
          <button className="small-button" onClick={() => apply({ type: 'reset' })}>Reset</button>
          <button className="small-button" onClick={() => apply({ type: 'skip' })}>Skip</button>
        </div>
      </div>
      <div className="focus-lengths">
        <label>Focus <input aria-label="Focus minutes" type="number" min="1" max="180" defaultValue={timer.focusMinutes}
          key={'focus' + timer.focusMinutes} onBlur={(event) => {
            const focus = event.target.valueAsNumber
            if (focus > 0 && focus !== timer.focusMinutes) apply({ type: 'durations', focus, rest: timer.breakMinutes })
          }} /> min</label>
        <label>Break <input aria-label="Break minutes" type="number" min="1" max="90" defaultValue={timer.breakMinutes}
          key={'break' + timer.breakMinutes} onBlur={(event) => {
            const rest = event.target.valueAsNumber
            if (rest > 0 && rest !== timer.breakMinutes) apply({ type: 'durations', focus: timer.focusMinutes, rest })
          }} /> min</label>
      </div>
    </section>
  )
}
