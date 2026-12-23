import { useEffect, useState } from 'react'
import { native } from '../ipc'
import { report } from '../store/shell'

export function useSnapshot<T>(
  get: () => Promise<T>,
  subscribe: (receive: (value: T) => void) => Promise<() => void>,
  initial: T,
) {
  const [value, setValue] = useState(initial)
  useEffect(() => {
    if (!native) return
    let active = true
    let received = false
    const listener = subscribe((next) => { received = true; if (active) setValue(next) })
    void listener.then(get).then((next) => { if (active && !received) setValue(next) }).catch(report)
    return () => {
      active = false
      void listener.then((stop) => stop()).catch(report)
    }
  }, [get, subscribe])
  return [value, setValue] as const
}
