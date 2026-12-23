import { useEffect, useLayoutEffect, useRef, useState, type CSSProperties } from 'react'
import { AnimatePresence, motion, useIsPresent, useReducedMotion } from 'framer-motion'
import { ipc, moduleNames, native, type Action, type BatteryStatus, type ModuleId } from '../ipc'
import { report, useShell } from '../store/shell'
import { BrandMark, Icon, IconButton, type IconName } from './Icon'
import { MediaCard } from '../features/media/Media'
import { Audio } from '../features/audio/Audio'
import { Stats, DebugStats, useStats } from '../features/stats/Stats'
import { Bluetooth } from '../features/bluetooth/Bluetooth'
import { Calculator } from '../features/calculator/Calculator'
import { Clipboard } from '../features/clipboard/Clipboard'
import { Focus } from '../features/focus/Focus'
import { Wifi } from '../features/wifi/Wifi'

export const moduleIcons: Record<ModuleId, IconName> = {
  media: 'music', system: 'activity', network: 'traffic', quick: 'bolt',
  output: 'volume', mixer: 'settings', bluetooth: 'bluetooth', wifi: 'network',
  clipboard: 'clipboard', focus: 'timer', calculator: 'calculator',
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

function QuickActions({ openCalculator, openSound }: { openCalculator?: () => void; openSound?: () => void }) {
  return (
    <section className="module" aria-label="Quick actions">
      <h2>Quick actions</h2>
      <div className="quick-module">
        {openCalculator && <button onClick={openCalculator}><Icon name="calculator" size={17} /><span>Calculator<small>Open keypad</small></span></button>}
        {openSound && <button onClick={openSound}><Icon name="volume" size={17} /><span>Sound &amp; display<small>Volume and brightness</small></span></button>}
        <button title="Open Do Not Disturb settings" onClick={() => void ipc.openWindows('notifications').catch(report)}>
          <Icon name="moon" size={17} /><span>Do Not Disturb<small>Windows settings</small></span><Icon name="external" size={12} />
        </button>
      </div>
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
  const albumColor = useShell((state) => state.track.albumColor)
  const reduced = useReducedMotion()
  const stats = useStats()
  const [view, setView] = useState<ModuleId>('media')
  const active = modules.filter(({ enabled }) => enabled)
  const selected = active.some(({ id }) => id === view) ? view : active[0]?.id
  const body = useRef<HTMLDivElement>(null)
  const panel = useRef<HTMLElement>(null)

  useLayoutEffect(() => {
    if (body.current) body.current.scrollTop = 0
    const tab = panel.current?.querySelector<HTMLButtonElement>('.notch-nav [aria-current=page]')
    const nav = tab?.parentElement
    if (tab && nav && nav.scrollWidth > nav.clientWidth) {
      nav.scrollLeft = tab.offsetLeft - (nav.clientWidth - tab.offsetWidth) / 2
    }
  }, [expanded, modules, selected])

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
      case 'media': return <MediaCard expanded expand={() => act('expand')} />
      case 'system': return <Stats stats={stats} kind="system" />
      case 'network': return <Stats stats={stats} kind="network" />
      case 'output': return <Audio output />
      case 'mixer': return <Audio mixer />
      case 'bluetooth': return <Bluetooth />
      case 'wifi': return <Wifi />
      case 'clipboard': return <Clipboard />
      case 'focus': return <Focus />
      case 'quick': return <QuickActions
        openCalculator={active.some(({ id }) => id === 'calculator') ? () => setView('calculator') : undefined}
        openSound={active.some(({ id }) => id === 'output') ? () => setView('output') : undefined} />
      case 'calculator': return <Calculator active />
    }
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
      <main className={'notch ' + (expanded ? 'dashboard' : 'mini')} data-view={expanded ? selected : undefined} ref={panel}
        style={expanded && selected === 'media' && albumColor ? { '--media-art-color': albumColor } as CSSProperties : undefined}>
        <header className="notch-head">
          <div className="notch-head-left">
            <BrandMark label="BERU" />
            {expanded && active.length > 0 && <nav className="notch-nav" aria-label="Notch modules">
              {active.map(({ id }) =>
                <button type="button" className="icon-button" key={id} aria-label={moduleNames[id]} title={moduleNames[id]}
                  aria-current={id === selected ? 'page' : undefined} aria-controls="notch-view" onClick={() => setView(id)}><Icon name={moduleIcons[id]} size={15} /></button>)}
            </nav>}
          </div>
          <div className="head-actions">
            <Battery battery={stats?.battery} />
            {!expanded && <IconButton icon="expand" title="Expand dashboard" click={() => act('expand')} />}
            <IconButton icon="pin" title={pinned ? 'Unpin panel' : 'Pin panel'} pressed={pinned} click={() => act('toggle_pin')} />
            <IconButton icon="settings" title="Settings" click={() => act('settings')} />
            <IconButton icon="close" title="Close panel" click={() => act('collapse')} />
          </div>
        </header>
        {expanded ? (
          <div className="dashboard-pages">
            <div className="dashboard-body" id="notch-view" role="region" aria-label={selected ? moduleNames[selected] : 'Notch'} ref={body}>
              {selected ? <div key={selected} className={'notch-view view-' + selected}>{widget(selected)}</div> :
                <p className="empty">Choose which views to show in Settings.</p>}
            </div>
            {active.length > 1 && <nav className="page-dots" aria-label="Module pages">
              {active.map(({ id }, index) => (
                <button type="button" key={id} title={moduleNames[id]} aria-label={moduleNames[id]} aria-controls="notch-view"
                  aria-current={id === selected ? 'page' : undefined} onClick={() => setView(id)} onKeyDown={(event) => {
                    const direction = event.key === 'ArrowDown' ? 1 : event.key === 'ArrowUp' ? -1 : 0
                    if (!direction) return
                    event.preventDefault()
                    const next = (index + direction + active.length) % active.length
                    setView(active[next].id)
                    event.currentTarget.parentElement?.querySelectorAll('button')[next]?.focus({ preventScroll: true })
                  }} />
              ))}
            </nav>}
          </div>
        ) : (
          active.some(({ id }) => id === 'media') ? <MediaCard expanded={false} expand={() => act('expand')} /> :
            <button className="small-button mini-open" onClick={() => act('expand')}>Open BERU</button>
        )}
        {expanded && selected === 'system' && <DebugStats stats={stats} />}
        {error && <p className="error" role="alert">{error}</p>}
      </main>
    </motion.div>
  )
}
