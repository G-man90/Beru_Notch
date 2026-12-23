import { useEffect, useRef, useState, type FormEvent, type KeyboardEvent } from 'react'
import { ipc, type AlarmAction, type AlarmSnapshot } from '../../ipc'
import { useSnapshot } from '../../hooks/useSnapshot'
import { report } from '../../store/shell'
import { Icon } from '../../ui/Icon'

const idle: AlarmSnapshot = { state: 'idle', lengthMs: 0, remainingMs: 0, deadlineMs: null }
const snapshot = () => ipc.alarm()
const presets = [[5, '5 sec'], [60, '1 min'], [300, '5 min'], [600, '10 min'], [1800, '30 min'], [3600, '1 hr']] as const
const fields = [['Hours', 23, 3600], ['Minutes', 59, 60], ['Seconds', 59, 1]] as const
const two = (value: number) => String(value).padStart(2, '0')

/** The last time set, so it is still there after a look at another module. */
let lastPicked = 1800

function digits(ms: number) {
  const total = Math.ceil(ms / 1000)
  const hours = Math.floor(total / 3600)
  const minutes = Math.floor(total / 60) % 60
  return (hours ? hours + ':' + two(minutes) : String(minutes)) + ':' + two(total % 60)
}

function spoken(ms: number) {
  const total = Math.round(ms / 1000)
  return [[Math.floor(total / 3600), 'hr'], [Math.floor(total / 60) % 60, 'min'], [total % 60, 'sec']]
    .filter(([amount]) => amount).map((part) => part.join(' ')).join(' ')
}

function clockIn(ms: number) {
  return new Date(Date.now() + ms).toLocaleTimeString([], {
    hour: 'numeric', minute: '2-digit', ...(ms < 60_000 && { second: '2-digit' as const }),
  })
}

function useTick(ms: number, active = true) {
  const [, tick] = useState(0)
  useEffect(() => {
    if (!active) return
    const interval = window.setInterval(() => tick((count) => count + 1), ms)
    return () => window.clearInterval(interval)
  }, [ms, active])
}

function Dial({ start }: { start: (seconds: number) => void }) {
  const [text, setText] = useState(() => [Math.floor(lastPicked / 3600), Math.floor(lastPicked / 60) % 60, lastPicked % 60].map(two))
  const dial = useRef<HTMLDivElement>(null)
  const value = (index: number) => Math.min(fields[index][1], Number(text[index]) || 0)
  const picked = fields.reduce((sum, [, , unit], index) => sum + value(index) * unit, 0)
  lastPicked = picked
  useTick(1000)

  const put = (index: number, next: (old: string) => string) =>
    setText((current) => current.map((old, i) => i === index ? next(old) : old))
  const nudge = (index: number, by: number) => {
    const size = fields[index][1] + 1
    put(index, (old) => two(((Number(old) || 0) + by + size) % size))
  }

  useEffect(() => {
    const node = dial.current
    if (!node) return
    const wheel = (event: WheelEvent) => {
      const index = [...node.querySelectorAll('input')].indexOf(event.target as HTMLInputElement)
      if (index < 0 || !event.deltaY) return
      event.preventDefault()
      event.stopPropagation()
      nudge(index, -Math.sign(event.deltaY))
    }
    node.addEventListener('wheel', wheel, { passive: false })
    return () => node.removeEventListener('wheel', wheel)
  }, [])

  function keyDown(event: KeyboardEvent, index: number) {
    const by = { ArrowUp: 1, ArrowDown: -1 }[event.key]
    if (!by) return
    event.preventDefault()
    nudge(index, by)
  }

  function submit(event: FormEvent) {
    event.preventDefault()
    if (picked) start(picked)
  }

  return (
    <form onSubmit={submit}>
      <div className="dial" ref={dial}>
        {fields.map(([name, max], index) => (
          <label key={name}>
            <input inputMode="numeric" maxLength={2} autoComplete="off" value={text[index]} data-zero={!value(index)}
              onFocus={(event) => event.target.select()} onKeyDown={(event) => keyDown(event, index)}
              onChange={(event) => { const typed = event.target.value.replace(/\D/g, ''); put(index, () => typed) }}
              onBlur={() => put(index, (old) => two(Math.min(max, Number(old) || 0)))} />
            {name}
          </label>
        ))}
      </div>
      <div className="presets">
        {presets.map(([seconds, name]) =>
          <button type="button" key={seconds} aria-label={'Start a ' + name + ' alarm'} onClick={() => { lastPicked = seconds; start(seconds) }}>{name}</button>)}
      </div>
      <div className="alarm-start">
        <p>{picked ? <>Rings at <b>{clockIn(picked * 1000)}</b></> : 'Pick a time first'}</p>
        <button className="small-button main" disabled={!picked}>Start</button>
      </div>
    </form>
  )
}

function Countdown({ alarm, apply }: { alarm: AlarmSnapshot; apply: (action: AlarmAction) => void }) {
  const paused = alarm.state === 'paused'
  useTick(200, !paused)
  const left = alarm.deadlineMs === null ? alarm.remainingMs : Math.max(0, alarm.deadlineMs - Date.now())
  return (
    <>
      <div className="alarm-count" role="timer">{digits(left)}</div>
      <p className="alarm-ends">{paused ? 'Paused' : <>Rings at <b>{clockIn(left)}</b></>}</p>
      <div className="alarm-left"><i style={{ transform: 'scaleX(' + Math.min(1, left / Math.max(1, alarm.lengthMs)) + ')' }} /></div>
      <div className="alarm-actions">
        <button className="small-button main" onClick={() => apply({ type: paused ? 'resume' : 'pause' })}>{paused ? 'Resume' : 'Pause'}</button>
        <button className="small-button" onClick={() => apply({ type: 'add', ms: 60_000 })}>+1 min</button>
        <button className="small-button" onClick={() => apply({ type: 'add', ms: 300_000 })}>+5 min</button>
        <button className="small-button" onClick={() => apply({ type: 'stop' })}>Cancel</button>
      </div>
    </>
  )
}

export function Alarm() {
  const [alarm, setAlarm] = useSnapshot(snapshot, ipc.onAlarm, idle)
  const apply = (action: AlarmAction) => void ipc.alarm(action).then(setAlarm).catch(report)
  return (
    <section className="module">
      {alarm.state === 'idle' ? <Dial start={(seconds) => apply({ type: 'start', ms: seconds * 1000 })} />
        : alarm.state === 'ringing' ? (
          <div className="alarm-ringing" role="alert">
            <span className="alarm-bell"><Icon name="bell" size={30} /></span>
            <div><strong>Time's up</strong><small>{spoken(alarm.lengthMs)} alarm</small></div>
            <button className="small-button" onClick={() => apply({ type: 'snooze' })}>Snooze 5 min</button>
            <button className="small-button main" onClick={() => apply({ type: 'stop' })}>Stop</button>
          </div>
        ) : <Countdown alarm={alarm} apply={apply} />}
    </section>
  )
}
