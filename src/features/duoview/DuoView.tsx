import { useEffect, useState } from 'react'
import { ipc, type DuoViewAction, type DuoViewSnapshot, type DuoViewState, type DuoViewUsage } from '../../ipc'
import { report, useShell } from '../../store/shell'
import { Icon, type IconName } from '../../ui/Icon'

export const duoViewStopped: DuoViewSnapshot = { state: 'stopped', soundOnViewer: false, touch: true }

const titles: Record<DuoViewState, string> = {
  stopped: 'Start DuoView',
  starting: 'DuoView is starting',
  off: 'Open DuoView. The second screen is off',
  waiting: 'DuoView is waiting for your iPad',
  streaming: 'DuoView controls',
}

const clearError = () => useShell.setState({ error: '' })

function run(action: DuoViewAction) {
  clearError()
  void ipc.duoviewAction(action).catch(report)
}

/** One button for the whole trip: start DuoView, open it to connect an iPad, then show its controls. */
export function DuoViewButton({ state, open, toggle }: { state: DuoViewState; open: boolean; toggle: () => void }) {
  // A message about starting DuoView is old once DuoView runs.
  useEffect(() => { if (state !== 'stopped') clearError() }, [state])
  function click() {
    if (state === 'streaming') toggle()
    else if (state === 'stopped') run('start')
    else if (state !== 'starting') run('open')
  }
  return (
    <button type="button" className="icon-button duoview" data-state={state} title={titles[state]} aria-label={titles[state]}
      aria-pressed={state === 'streaming' ? open : undefined} onClick={click}>
      <svg aria-hidden="true" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round">
        <path d="M12.5 15H2V4h17v3M5 19h7.5" />
        <rect className="pad" x="15.5" y="10" width="6.5" height="10" rx="1.2" />
      </svg>
    </button>
  )
}

type Choice = { name: string; on: boolean; action: DuoViewAction }

function Switch({ icon, label, choices }: { icon?: IconName; label: string; choices: Choice[] }) {
  return (
    <div className="row">{icon && <Icon name={icon} size={17} />}<span className="name">{label}</span>
      <div className="segmented" role="group" aria-label={label}>
        {choices.map(({ name, on, action }) =>
          <button type="button" className="small-button" key={action} aria-pressed={on} onClick={() => run(action)}>{name}</button>)}
      </div></div>
  )
}

function Fact({ label, value, detail, warn }: { label: string; value: string; detail: string; warn?: boolean }) {
  return <div data-warn={warn}><dt>{label}</dt><dd><strong>{value}</strong><span>{detail}</span></dd></div>
}

const limits = { low: 4, standard: 8, high: 16 }
const mbps = (value: number) => value.toFixed(value < 9.95 ? 1 : 0) + ' Mbps'

function Usage({ duoview: { resolution, quality } }: { duoview: DuoViewSnapshot }) {
  const [usage, setUsage] = useState<DuoViewUsage | null>()
  const [shown, setShown] = useState(resolution)
  const changing = shown !== resolution

  useEffect(() => {
    let timer = 0
    let active = true
    async function ask() {
      const next = await ipc.duoviewUsage().catch(() => null)
      if (!active) return
      setUsage(next)
      timer = window.setTimeout(ask, 1000)
    }
    void ask()
    return () => { active = false; window.clearTimeout(timer) }
  }, [])

  // The iPad picture pauses for about a second when its size changes.
  useEffect(() => {
    const timer = window.setTimeout(() => setShown(resolution), 1500)
    return () => window.clearTimeout(timer)
  }, [resolution])

  const stream = usage?.stream
  const network = usage?.network
  const limit = quality ? limits[quality] : 0
  const still = stream ? stream.fps < .5 : false
  const cut = stream ? stream.maxMbps < limit * .95 : false
  const weak = network ? network.lossPercent >= 2 || network.roundTripMs >= 60 : false
  const wait = usage === undefined ? 'Checking' : 'No reading'
  const delay = network && Math.round(network.roundTripMs) + ' ms delay'
  const lost = network && network.lossPercent >= .5 ? `, ${Math.round(network.lossPercent)}% lost` : ''
  return (
    <dl className="duoview-usage">
      <Fact label="DuoView is using" value={usage ? Math.round(usage.cpuPercent) + '% CPU' : wait}
        detail={usage ? Math.round(usage.memoryMb) + ' MB of memory' : ''} />
      {changing ? <Fact label="Picture" value="Changing" detail="Back in a second" />
        : <Fact label="Picture" value={!stream ? wait : still ? 'Still' : Math.round(stream.fps) + ' FPS'}
          detail={!stream ? '' : still ? 'Nothing is moving' : stream.width + ' × ' + stream.height} />}
      <Fact label="Data" value={stream ? mbps(stream.mbps) : wait}
        detail={!stream ? '' : cut ? `Cut to ${+stream.maxMbps.toFixed(1)} from ${limit} Mbps` : `Up to ${limit} Mbps`} />
      <Fact label="Connection" value={!network ? usage ? 'Checking' : wait : weak ? 'Weak' : 'Good'}
        detail={network ? delay + lost : ''} warn={weak} />
    </dl>
  )
}

function Picture({ duoview }: { duoview: DuoViewSnapshot }) {
  const { resolution, quality, fps } = duoview
  return (
    <>
      <Usage duoview={duoview} />
      <Switch label="Resolution" choices={[
        { name: 'Large text', on: resolution === 'large', action: 'resolution_large' },
        { name: 'Balanced', on: resolution === 'balanced', action: 'resolution_balanced' },
        { name: 'Sharp', on: resolution === 'sharp', action: 'resolution_sharp' }]} />
      <Switch label="Picture quality" choices={[
        { name: 'Low', on: quality === 'low', action: 'quality_low' },
        { name: 'Standard', on: quality === 'standard', action: 'quality_standard' },
        { name: 'High', on: quality === 'high', action: 'quality_high' }]} />
      <Switch label="Frame rate" choices={[
        { name: '30 FPS', on: fps === 30, action: 'fps_30' }, { name: '60 FPS', on: fps === 60, action: 'fps_60' }]} />
    </>
  )
}

function Controls({ duoview: { soundOnViewer, touch } }: { duoview: DuoViewSnapshot }) {
  return (
    <>
      <Switch icon="volume" label="Play sound on" choices={[
        { name: 'Laptop', on: !soundOnViewer, action: 'sound_laptop' }, { name: 'Second screen', on: soundOnViewer, action: 'sound_viewer' }]} />
      <Switch icon="touch" label="Touch on the iPad" choices={[
        { name: 'On', on: touch, action: 'touch_on' }, { name: 'Off', on: !touch, action: 'touch_off' }]} />
      <div className="row"><Icon name="external" size={17} /><span className="name">DuoView window</span>
        <button type="button" className="small-button" onClick={() => run('open')}>Open DuoView</button></div>
      <div className="row"><Icon name="power" size={17} /><span className="name">Second screen <small>iPad connected</small></span>
        <button type="button" className="small-button" onClick={() => run('quit')}>Quit DuoView</button></div>
    </>
  )
}

export function DuoView({ duoview }: { duoview: DuoViewSnapshot }) {
  const [picture, setPicture] = useState(false)
  if (!duoview.resolution) return <section><Controls duoview={duoview} /></section>
  return (
    <section>
      <div className="segmented duoview-pages" role="group" aria-label="DuoView pages">
        <button type="button" className="small-button" aria-pressed={!picture} onClick={() => setPicture(false)}>Controls</button>
        <button type="button" className="small-button" aria-pressed={picture} onClick={() => setPicture(true)}>Picture and usage</button>
      </div>
      {picture ? <Picture duoview={duoview} /> : <Controls duoview={duoview} />}
    </section>
  )
}
