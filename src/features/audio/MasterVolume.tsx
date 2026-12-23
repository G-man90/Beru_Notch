import { useEffect, useRef, useState } from 'react'
import { ipc, native } from '../../ipc'
import { report } from '../../store/shell'
import { LevelSlider } from './LevelSlider'

export function MasterVolume() {
  const [volume, setVolume] = useState<number>()
  const queued = useRef<number | undefined>(undefined)
  const sending = useRef(false)
  useEffect(() => {
    if (!native) return
    let active = true
    void ipc.masterVolume().then((value) => { if (active && !sending.current) setVolume(value * 100) }).catch(report)
    const listener = ipc.onAudio((value) => {
      if (active && !sending.current && value.master !== null) setVolume(value.master * 100)
    })
    return () => { active = false; void listener.then((stop) => stop()).catch(report) }
  }, [])

  async function change(value: number) {
    setVolume(value)
    queued.current = value
    if (sending.current) return
    sending.current = true
    try {
      while (queued.current !== undefined) {
        const next = queued.current
        queued.current = undefined
        const actual = await ipc.masterVolume(next / 100)
        if (queued.current === undefined) setVolume(actual * 100)
      }
    } catch (error) {
      queued.current = undefined
      report(error)
    } finally {
      sending.current = false
    }
  }

  return <LevelSlider icon="volume" label="Volume" level={volume}
    onChange={(event) => void change(event.target.valueAsNumber)} />
}
