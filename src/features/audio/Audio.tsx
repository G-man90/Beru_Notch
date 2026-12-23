import { useEffect, useState, type CSSProperties } from 'react'
import { ipc, native, type AudioRequest, type AudioSnapshot, type AudioSession } from '../../ipc'
import { report } from '../../store/shell'
import { Icon } from '../../ui/Icon'
import { MasterVolume } from './MasterVolume'
import { Brightness } from './Brightness'

function request(action: AudioRequest) {
  void ipc.audioAction(action).catch(report)
}

function Session({ session }: { session: AudioSession }) {
  const [draft, setDraft] = useState<number>()
  const volume = draft ?? session.volume

  function commit() {
    if (draft === undefined) return
    request({ type: 'volume', id: session.id, volume: draft })
    setDraft(undefined)
  }

  return (
    <div className="mixer-session" data-muted={session.muted}>
      <label>
        <span className="session-name" title={session.name}><Icon name="volume" size={14} /><span>{session.name}</span></span>
        <input className="thin-range" type="range" min="0" max="1" step=".01" value={volume} aria-label={session.name + ' volume'}
          style={{ '--seek-percent': volume * 100 + '%' } as CSSProperties}
          onChange={(event) => setDraft(event.target.valueAsNumber)} onPointerUp={commit} onKeyUp={commit} onBlur={commit} />
        <output>{Math.round(volume * 100)}%</output>
      </label>
      <button className="small-button" aria-label={'Mute ' + session.name} aria-pressed={session.muted}
        onClick={() => request({ type: 'mute', id: session.id, muted: !session.muted })}>{session.muted ? 'Unmute' : 'Mute'}</button>
    </div>
  )
}

export function Audio({ mixer, output }: { mixer?: boolean; output?: boolean }) {
  const [audio, setAudio] = useState<AudioSnapshot>({ defaultOutput: '', outputs: [], sessions: [], master: null })
  useEffect(() => {
    if (!native) return
    let active = true
    const listener = ipc.onAudio((next) => { if (active) setAudio(next) })
    void listener.then(() => ipc.audio()).then((next) => { if (active) setAudio(next) }).catch(report)
    return () => { active = false; void listener.then((stop) => stop()).catch(report) }
  }, [])

  return (
    <>
      {output && <section className="module">
        <h2>Sound &amp; display <button className="small-button" onClick={() => void ipc.openWindows('sound').catch(report)}>Windows sound</button></h2>
        <label className="audio-output">
          <span><Icon name="headphones" size={15} /> Audio output</span>
          <select className="select" aria-label="Default audio output" value={audio.defaultOutput}
            disabled={!audio.outputs.length} onChange={(event) => request({ type: 'output', id: event.target.value })}>
            {!audio.outputs.length && <option value="">No audio outputs</option>}
            {audio.outputs.map((device) => <option key={device.id} value={device.id}>{device.name}</option>)}
          </select>
        </label>
        <div className="display-controls"><MasterVolume /><Brightness /></div>
      </section>}
      {mixer && <section className="module">
        <h2>App mixer {audio.sessions.length > 0 && <span className="module-count">{audio.sessions.length} active {audio.sessions.length === 1 ? 'app' : 'apps'}</span>}</h2>
        {audio.sessions.length ? audio.sessions.map((session) => <Session session={session} key={session.id} />)
          : <p className="empty">Active audio apps appear here.</p>}
      </section>}
    </>
  )
}
