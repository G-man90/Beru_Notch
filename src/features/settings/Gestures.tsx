import type { Config, Gesture } from '../../ipc'
import { gestureNames, gestureOn, strengths } from '../../ui/gestures'
import { LiveFace, play } from '../../ui/LiveFace'

export function Gestures({ config, change }: {
  config: Config; change: <K extends keyof Config>(key: K, value: Config[K]) => void
}) {
  const { gesturesEnabled: enabled, gesturesOff: off } = config
  const still = window.matchMedia('(prefers-reduced-motion: reduce)').matches

  return (
    <section className="settings-card">
      <h2>Gestures</h2>
      <div className="icon-setting">
        <div className="gesture-stage"><LiveFace /></div>
        <div>
          <label className="setting-toggle">Use gestures
            <input type="checkbox" checked={enabled} onChange={(event) => change('gesturesEnabled', event.target.checked)} /></label>
          <div className="lively" role="group" aria-label="How lively">
            <span>How lively</span>
            {(Object.keys(strengths) as Config['gestureStrength'][]).map((id) =>
              <button type="button" className="small-button" key={id} disabled={!enabled} aria-pressed={config.gestureStrength === id}
                onClick={() => { change('gestureStrength', id); play('tap') }}>{strengths[id][0]}</button>)}
          </div>
        </div>
      </div>
      {still && <p className="muted">Animation effects are off in Windows, so BERU stays still.</p>}
      <div className="gesture-list">
        {(Object.keys(gestureNames) as Gesture[]).map((id) => {
          const [name, text] = gestureNames[id]
          return (
            <div className="gesture" key={id}>
              <label htmlFor={'gesture-' + id}><strong>{name}</strong><span>{text}</span></label>
              {id === 'look' ? <small>Move your cursor</small> :
                <button type="button" className="small-button" aria-label={'Play ' + name} disabled={!enabled || still} onClick={() => play(id)}>Play</button>}
              <input type="checkbox" id={'gesture-' + id} disabled={!enabled} checked={enabled ? gestureOn(config, id) : !off.includes(id)}
                onChange={(event) => change('gesturesOff', event.target.checked ? off.filter((item) => item !== id) : [...off, id])} />
            </div>
          )
        })}
      </div>
    </section>
  )
}
