import { useEffect, useState } from 'react'
import { ipc, native, type StatsSnapshot } from '../../ipc'
import { report } from '../../store/shell'
import { Icon, type IconName } from '../../ui/Icon'

export function useStats() {
  const [stats, setStats] = useState<StatsSnapshot>()
  useEffect(() => {
    if (!native) return
    let active = true
    const listener = ipc.onStats((next) => { if (active) setStats(next) })
    void listener.then(() => ipc.stats()).then((next) => { if (active) setStats(next) }).catch(report)
    return () => { active = false; void listener.then((stop) => stop()).catch(report) }
  }, [])
  return stats
}

function rate(bytes: number) {
  if (bytes < 1024) return Math.round(bytes) + ' B/s'
  if (bytes < 1024 * 1024) return (bytes / 1024).toFixed(0) + ' KB/s'
  return (bytes / 1024 / 1024).toFixed(1) + ' MB/s'
}

function percent(value?: number | null) {
  return value == null ? '—' : Math.round(value) + '%'
}

function Meter({ label, icon, value, detail }: { label: string; icon: IconName; value?: number | null; detail: string }) {
  return (
    <div className="meter">
      <span><Icon name={icon} size={14} />{label}</span>
      <strong>{percent(value)}</strong>
      <small>{detail}</small>
      <div className="track"><div style={{ transform: 'scaleX(' + Math.min(1, (value ?? 0) / 100) + ')' }} /></div>
    </div>
  )
}

export function Stats({ stats, kind }: { stats?: StatsSnapshot; kind: 'system' | 'network' }) {
  if (kind === 'network') return (
    <section className="module">
      <h2>Network <span className="module-count">Current transfer rates</span></h2>
      <div className="metric-grid network-rates">
        <div className="meter"><span><Icon name="arrowDown" size={14} />Download</span><strong>{stats ? rate(stats.download) : '—'}</strong></div>
        <div className="meter"><span><Icon name="arrowUp" size={14} />Upload</span><strong>{stats ? rate(stats.upload) : '—'}</strong></div>
      </div>
    </section>
  )
  return (
    <section className="module">
      <h2>System <span className="module-count">Current usage</span></h2>
      <div className="metric-grid">
        <Meter label="CPU" icon="chip" value={stats?.cpu} detail="Processor" />
        <Meter label="Memory" icon="memory" value={stats?.memoryTotal ? stats.memoryUsed / stats.memoryTotal * 100 : null}
          detail={stats?.memoryTotal ? (stats.memoryUsed / 1024 ** 3).toFixed(1) + ' / ' + (stats.memoryTotal / 1024 ** 3).toFixed(1) + ' GB' : 'RAM'} />
        <Meter label="GPU" icon="activity" value={stats?.gpu} detail="Graphics" />
      </div>
    </section>
  )
}

export function DebugStats({ stats }: { stats?: StatsSnapshot }) {
  return stats?.debug ? <div className="debug-stats">DEV <span>BERU CPU {percent(stats.debug.cpu)}</span><span>{Math.round(stats.debug.memory / 1024 ** 2)} MB</span></div> : null
}
