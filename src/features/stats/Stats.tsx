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

function Meter({ label, icon, value, note = percent(value) }: { label: string; icon: IconName; value?: number | null; note?: string }) {
  return (
    <div className="row">
      <Icon name={icon} size={17} /><span className="name short">{label}</span>
      <div className="meter"><div style={{ transform: 'scaleX(' + Math.min(1, (value ?? 0) / 100) + ')' }} /></div>
      <output>{note}</output>
    </div>
  )
}

export function Stats({ stats, kind }: { stats?: StatsSnapshot; kind: 'system' | 'network' }) {
  if (kind === 'network') return (
    <section>
      <div className="row"><Icon name="arrowDown" size={17} /><span className="name">Download</span><strong>{stats ? rate(stats.download) : '—'}</strong></div>
      <div className="row"><Icon name="arrowUp" size={17} /><span className="name">Upload</span><strong>{stats ? rate(stats.upload) : '—'}</strong></div>
    </section>
  )
  const memory = stats?.memoryTotal ? stats : undefined
  return (
    <section className="system-meters">
      <Meter label="Processor" icon="chip" value={stats?.cpu} />
      <Meter label="Memory" icon="memory" value={memory && memory.memoryUsed / memory.memoryTotal * 100}
        note={memory && (memory.memoryUsed / 1024 ** 3).toFixed(1) + ' of ' + (memory.memoryTotal / 1024 ** 3).toFixed(1) + ' GB'} />
      <Meter label="Graphics" icon="activity" value={stats?.gpu} />
    </section>
  )
}

export function DebugStats({ stats }: { stats?: StatsSnapshot }) {
  return stats?.debug ? <div className="debug-stats">DEV <span>BERU CPU {percent(stats.debug.cpu)}</span><span>{Math.round(stats.debug.memory / 1024 ** 2)} MB</span></div> : null
}
