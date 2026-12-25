import { useEffect, useLayoutEffect, useRef, useState, type CSSProperties, type KeyboardEvent } from 'react'
import { AnimatePresence, motion, useIsPresent, useReducedMotion } from 'framer-motion'
import { ipc, moduleNames, native, type Action, type BatteryStatus, type ModuleId } from '../ipc'
import { report, useShell } from '../store/shell'
import { LiveFace, tapped, usePanelGestures } from './LiveFace'
import { Icon, IconButton, type IconName } from './Icon'
import { MediaView, MiniMedia } from '../features/media/Media'
import { Audio } from '../features/audio/Audio'
import { Stats, DebugStats, useStats } from '../features/stats/Stats'
import { Bluetooth } from '../features/bluetooth/Bluetooth'
import { Calculator } from '../features/calculator/Calculator'
import { Clipboard } from '../features/clipboard/Clipboard'
import { Alarm } from '../features/alarm/Alarm'
import { Wifi } from '../features/wifi/Wifi'
import { DuoView, DuoViewButton, duoViewStopped } from '../features/duoview/DuoView'
import { useSnapshot } from '../hooks/useSnapshot'

export const moduleIcons: Record<ModuleId, IconName> = {
  media: 'music', system: 'activity', network: 'traffic', quick: 'bolt',
  output: 'volume', mixer: 'mixer', bluetooth: 'bluetooth', wifi: 'network',
  clipboard: 'clipboard', alarm: 'timer', calculator: 'calculator',
}

export function act(action: Action) {
  void ipc.action(action).catch(report)
}

function Battery({ battery }: { battery?: BatteryStatus | null }) {
  if (!battery) return null
  const { percent, charging, pluggedIn } = battery
  const label = charging ? 'Charging' : pluggedIn ? 'Plugged in' : 'On battery'
  return (
    <span className="battery-status" data-powered={charging || pluggedIn} data-low={percent !== null && percent <= 15}
      title={percent === null ? label : percent + '% · ' + label} aria-label={percent === null ? label : percent + '% battery, ' + label}>
      <Icon name={charging ? 'charging' : 'battery'} size={16} />
      <span>{percent === null ? 'AC' : percent + '%'}</span>
    </span>
  )
}

function QuickActions({ enabled, open }: { enabled: ModuleId[]; open: (id: ModuleId) => void }) {
  return (
    <section aria-label="Quick actions">
      {enabled.includes('calculator') && <div className="row"><Icon name="calculator" size={17} /><span className="name">Calculator</span>
        <button className="small-button" aria-label="Open Calculator" onClick={() => open('calculator')}>Open</button></div>}
      {enabled.includes('output') && <div className="row"><Icon name="volume" size={17} /><span className="name">Sound &amp; display</span>
        <button className="small-button" aria-label="Open Sound &amp; display" onClick={() => open('output')}>Open</button></div>}
      <div className="row"><Icon name="moon" size={17} /><span className="name">Do Not Disturb</span>
        <button className="small-button" title="Open Do Not Disturb settings" onClick={() => void ipc.openWindows('notifications').catch(report)}>Windows settings</button></div>
    </section>
  )
}

export function Panel() {
  const mode = useShell((state) => state.mode)
  useLayoutEffect(() => {
    // A hidden WebView can suspend animation frames. Signal readiness on React's first commit.
    if (native) void ipc.ready().catch(report)
  }, [])
  return (
    <AnimatePresence>
      {(mode === 'mini' || mode === 'expanded') && <PanelContents key="panel" expanded={mode === 'expanded'} />}
    </AnimatePresence>
  )
}

function PanelContents({ expanded }: { expanded: boolean }) {
  const present = useIsPresent()
  const pinned = useShell((state) => state.pinned)
  const error = useShell((state) => state.error)
  const modules = useShell((state) => state.config.modules)
  // The album sets the panel's colour, unless the accent is set by hand in Settings.
  const art = useShell(({ config, track, accent }) => !config.syncColor ? config.accentColor
    : track.title ? track.albumColor ?? accent ?? config.glowColor : '#6d5a86')
  const reduced = useReducedMotion()
  const stats = useStats()
  usePanelGestures(expanded, stats?.battery)
  const [view, setView] = useState<ModuleId>('media')
  const [duoview] = useSnapshot(ipc.duoview, ipc.onDuoview, duoViewStopped)
  const [controls, setControls] = useState(false)
  const [peek, setPeek] = useState<ModuleId>()
  const active = modules.filter(({ enabled }) => enabled)
  const enabled = active.map(({ id }) => id)
  const selected = active.some(({ id }) => id === view) ? view : active[0]?.id
  const connected = duoview.state === 'streaming'
  const second = controls && connected
  const body = useRef<HTMLDivElement>(null)
  const panel = useRef<HTMLElement>(null)

  useLayoutEffect(() => {
    if (body.current) body.current.scrollTop = 0
  }, [expanded, modules, selected, second])

  useEffect(() => {
    if (!connected) setControls(false)
  }, [connected])

  useEffect(() => {
    const node = panel.current
    const ids = modules.filter(({ enabled }) => enabled).map(({ id }) => id)
    if (!node || !present || !expanded || ids.length < 2) return
    let lastWheel = -Infinity
    let distance = 0
    let switched = false

    const wheel = (event: WheelEvent) => {
      const target = event.target
      if (!(target instanceof Element) || !event.deltaY || !event.cancelable || event.ctrlKey ||
        event.shiftKey || Math.abs(event.deltaX) > Math.abs(event.deltaY) ||
        target.closest('input, select, textarea, [contenteditable]')) return

      for (let element: Element | null = target; element && element !== node; element = element.parentElement) {
        if (element.scrollHeight > element.clientHeight + 1 && /^(auto|scroll)$/.test(getComputedStyle(element).overflowY)) return
      }

      event.preventDefault()
      const now = performance.now()
      if (now - lastWheel > 175) {
        distance = 0
        switched = false
      }
      lastWheel = now
      if (switched) return
      const unit = event.deltaMode === WheelEvent.DOM_DELTA_LINE ? 16
        : event.deltaMode === WheelEvent.DOM_DELTA_PAGE ? node.clientHeight : 1
      const delta = event.deltaY * unit
      if (Math.sign(delta) !== Math.sign(distance)) distance = 0
      distance += delta
      if (Math.abs(distance) < 28) return

      switched = true
      const direction = Math.sign(distance)
      setControls(false)
      setView((current) => {
        const index = Math.max(0, ids.indexOf(current))
        return ids[(index + direction + ids.length) % ids.length]
      })
    }

    node.addEventListener('wheel', wheel, { passive: false })
    return () => node.removeEventListener('wheel', wheel)
  }, [expanded, modules, present])

  useEffect(() => {
    const node = panel.current
    if (!native || !present || !node) return
    let last = 0
    const resize = new ResizeObserver(([entry]) => {
      const height = Math.ceil(entry.borderBoxSize[0]?.blockSize ?? node.offsetHeight)
      if (height > 0 && height !== last) {
        last = height
        void ipc.panelHeight(height).catch(report)
      }
    })
    resize.observe(node)
    return () => resize.disconnect()
  }, [present, expanded])

  function widget(id: ModuleId) {
    switch (id) {
      case 'media': return <MediaView enabled={enabled} open={setView} />
      case 'system': return <Stats stats={stats} kind="system" />
      case 'network': return <Stats stats={stats} kind="network" />
      case 'output': return <Audio output />
      case 'mixer': return <Audio mixer />
      case 'bluetooth': return <Bluetooth />
      case 'wifi': return <Wifi />
      case 'clipboard': return <Clipboard />
      case 'alarm': return <Alarm />
      case 'quick': return <QuickActions enabled={enabled} open={setView} />
      case 'calculator': return <Calculator active />
    }
  }

  function show(id: ModuleId) {
    setView(id)
    setControls(false)
  }

  function arrow(event: KeyboardEvent<HTMLDivElement>) {
    const direction = { ArrowRight: 1, ArrowLeft: -1 }[event.key]
    if (!direction || !selected) return
    event.preventDefault()
    const next = (enabled.indexOf(selected) + direction + enabled.length) % enabled.length
    show(enabled[next])
    event.currentTarget.querySelectorAll('button')[next]?.focus({ preventScroll: true })
  }

  return (
    <motion.div className={'notch-frame ' + (expanded ? 'dashboard-frame' : 'mini-frame')}
      initial={reduced ? false : { opacity: .78, scaleY: expanded ? .83 : .94 }}
      animate={reduced ? { opacity: 1, scaleY: 1 } : expanded
        ? { opacity: [.78, 1, 1, 1], scaleY: [.83, 1, .966, 1] }
        : { opacity: 1, scaleY: 1 }}
      exit={{ opacity: 0, scaleY: reduced ? 1 : .96, transition: { duration: reduced ? 0 : .1 } }}
      transition={reduced ? { duration: 0 } : expanded
        ? { duration: .29, times: [0, .51, .73, 1], ease: ['easeOut', 'easeInOut', 'easeOut'] }
        : { duration: .14, ease: 'easeOut' }}>
      <main className={'notch ' + (expanded ? 'dashboard' : 'mini')} data-view={expanded ? second ? 'duoview' : selected : undefined} ref={panel}
        onClick={(event) => tapped(event.target)}
        style={{ '--art': art } as CSSProperties}>
        {expanded ? (
          <>
            <header className="notch-head">
              <LiveFace label="BERU" />
              <h1 className="notch-title" data-peek={peek !== undefined && (second || peek !== selected)}>
                {peek ? moduleNames[peek] : second ? 'DuoView' : selected ? moduleNames[selected] : 'BERU'}</h1>
              <div className="head-actions">
                <Battery battery={stats?.battery} />
                <DuoViewButton state={duoview.state} open={second} toggle={() => setControls(!second)} />
                <IconButton icon="pin" title={pinned ? 'Unpin panel' : 'Pin panel'} pressed={pinned} click={() => act('toggle_pin')} />
                <IconButton icon="settings" title="Settings" click={() => act('settings')} />
                <IconButton icon="close" title="Close panel" click={() => act('collapse')} />
              </div>
            </header>
            {active.length > 1 && <div className="tabs" role="tablist" aria-label="Notch modules"
              style={{ '--count': active.length } as CSSProperties} onKeyDown={arrow} onPointerLeave={() => setPeek(undefined)}>
              {active.map(({ id }) =>
                <button type="button" role="tab" key={id} aria-label={moduleNames[id]} title={moduleNames[id]} aria-controls="notch-view"
                  aria-selected={!second && id === selected} tabIndex={id === selected ? 0 : -1}
                  onPointerEnter={() => setPeek(id)} onClick={() => show(id)}><Icon name={moduleIcons[id]} size={16} /></button>)}
            </div>}
            <div className="dashboard-body" id="notch-view" role="tabpanel" aria-label={second ? 'DuoView' : selected ? moduleNames[selected] : 'Notch'} ref={body}>
              {second ? <div key="duoview" className="notch-view view-duoview"><DuoView duoview={duoview} /></div>
                : selected ? <div key={selected} className={'notch-view view-' + selected}>{widget(selected)}</div> :
                <p className="empty">Choose which views to show in Settings.</p>}
            </div>
          </>
        ) : (
          <MiniMedia expand={() => act('expand')} />
        )}
        {expanded && !second && selected === 'system' && <DebugStats stats={stats} />}
        {error && <p className="error" role="alert">{error}</p>}
      </main>
    </motion.div>
  )
}
