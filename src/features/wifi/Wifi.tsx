import { useCallback, useEffect, useRef, useState } from 'react'
import { ipc, native, type WifiAction, type WifiNetwork, type WifiSnapshot } from '../../ipc'
import { Icon } from '../../ui/Icon'

function statusText(state: WifiSnapshot | null) {
  if (!native) return 'Available in the Windows app'
  if (!state) return 'Wi-Fi status unavailable'
  switch (state.radio) {
    case 'unavailable': return 'No Wi-Fi adapter found'
    case 'unknown': return state.connected ? 'Connected' : 'Wi-Fi status unavailable'
    case 'blocked': return 'Wi-Fi is blocked by hardware'
    case 'off': return 'Wi-Fi is off'
    case 'on': return state.connected ? 'Connected' : 'Not connected'
  }
}

export function Wifi() {
  const [state, setState] = useState<WifiSnapshot | null>(null)
  const [networks, setNetworks] = useState<WifiNetwork[] | null>(null)
  const [busy, setBusy] = useState<WifiAction['type'] | null>(null)
  const [error, setError] = useState('')
  const inFlight = useRef(false)
  const connected = useRef<boolean | null>(null)
  const run = useCallback(async (action: WifiAction) => {
    if (!native || inFlight.current) return
    inFlight.current = true
    setBusy(action.type)
    if (action.type !== 'status') setError('')

    function show(next: WifiSnapshot) {
      setState(next)
      if (next.networks) setNetworks(next.networks)
      else if (next.radio !== 'on' || next.connected !== connected.current || action.type === 'disconnect') setNetworks(null)
      connected.current = next.connected
    }

    try {
      show(await ipc.wifi(action))
      if (action.type === 'status') setError((previous) => previous.startsWith('Status: ') ? '' : previous)
    } catch (reason) {
      setError((action.type === 'status' ? 'Status: ' : '') + String(reason))
      if (action.type !== 'status') {
        try { show(await ipc.wifi({ type: 'status' })) } catch { /* Keep the action error visible. */ }
      }
    } finally {
      inFlight.current = false
      setBusy(null)
    }
  }, [])

  useEffect(() => {
    const refresh = () => void run({ type: 'status' })
    refresh()
    window.addEventListener('focus', refresh)
    return () => window.removeEventListener('focus', refresh)
  }, [run])

  const on = state?.radio === 'on'
  const canPower = on || state?.radio === 'off'
  const ssid = state?.connected ? state.ssid ?? networks?.find((item) => item.connected)?.name : undefined
  const nearby = networks?.filter((item) => !item.connected)
  const status = busy === 'status' && !state ? 'Checking Wi-Fi…'
    : busy === 'scan' ? 'Scanning…'
    : busy === 'connect' ? 'Connecting…'
    : busy === 'disconnect' ? 'Disconnecting…'
    : busy === 'power' ? 'Updating Wi-Fi…'
    : statusText(state)
  const settings = () => void ipc.openWindows('wifi').catch((reason: unknown) => setError(String(reason)))
  return (
    <section aria-label="Wi-Fi controls">
      <div className="row">
        <Icon name="network" size={17} /><span className="name" title={ssid}>{ssid ?? 'Wi-Fi'}</span>
        <small role="status">{status}</small>
        {on && state?.connected && <button className="small-button" disabled={busy !== null} onClick={() => void run({ type: 'disconnect' })}>Disconnect</button>}
        {canPower && <button className="small-button" aria-label="Wi-Fi power" aria-pressed={on}
          disabled={busy !== null} onClick={() => void run({ type: 'power', enabled: !on })}>{on ? 'On' : 'Off'}</button>}
      </div>
      {on && nearby && (nearby.length === 0 ? <p className="empty">No other networks found.</p> :
        <ul className="module-list wifi-networks" aria-label="Nearby Wi-Fi networks">
          {nearby.map((item, index) => (
            <li className="row" key={index}>
              <Icon name="network" size={17} /><span className="name" title={item.name}>{item.name}</span>
              <small>{item.secured ? 'Secured' : 'Open'}, {item.signal}%</small>
              {item.profile ? <button className="small-button" disabled={busy !== null} aria-label={'Connect to ' + item.name}
                onClick={() => { if (item.profile) void run({ type: 'connect', profile: item.profile }) }}>Connect</button> : null}
            </li>
          ))}
        </ul>)}
      <div className="module-foot">
        {on && nearby?.some((item) => !item.profile) && <small>Join new networks in Windows settings.</small>}
        {on && <button className="small-button" disabled={busy !== null} onClick={() => void run({ type: 'scan' })}>Scan</button>}
        <button className="small-button" disabled={!native} onClick={settings}>Windows settings</button>
      </div>
      {error && <p className="wifi-error" role="alert">{error}</p>}
    </section>
  )
}
