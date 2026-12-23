import { useState } from 'react'
import { ipc } from '../../ipc'
import { useSnapshot } from '../../hooks/useSnapshot'
import { report } from '../../store/shell'
import { LevelSlider } from './LevelSlider'

export function Brightness() {
  const [brightness, setBrightness] = useSnapshot(ipc.brightness, ipc.onBrightness, null)
  const [draft, setDraft] = useState<number>()

  function commit() {
    if (draft === undefined) return
    const value = draft
    setBrightness(value)
    setDraft(undefined)
    void ipc.setBrightness(value).then(setBrightness).catch((error: unknown) => {
      setBrightness(brightness)
      report(error)
    })
  }

  return <LevelSlider icon="sun" label="Brightness" level={draft ?? brightness ?? undefined}
    title={brightness === null ? 'Brightness unavailable' : 'Screen brightness · Ctrl+Alt+Page Up or Page Down'}
    onChange={(event) => setDraft(event.target.valueAsNumber)} onPointerUp={commit} onKeyUp={commit} onBlur={commit} />
}
