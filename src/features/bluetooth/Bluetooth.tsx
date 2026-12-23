import { useState } from 'react'
import { ipc, type BluetoothDevice } from '../../ipc'
import { useSnapshot } from '../../hooks/useSnapshot'
import { report } from '../../store/shell'
import { Icon } from '../../ui/Icon'

export function Bluetooth() {
  const [devices] = useSnapshot<BluetoothDevice[]>(ipc.bluetooth, ipc.onBluetooth, [])
  const [busy, setBusy] = useState<string>()
  function connect(device: BluetoothDevice) {
    setBusy(device.id)
    void ipc.bluetoothSet(device.id, !device.held).catch(report).finally(() => setBusy(undefined))
  }
  function settings() { void ipc.openWindows('bluetooth').catch(report) }
  return (
    <section>
      {!devices.length && <p className="empty">Paired devices appear here.</p>}
      <div className="module-list">
        {devices.map((device) => (
          <div className="row" key={device.id}>
            <Icon name="bluetooth" size={17} /><span className="name" title={device.name}>{device.name}</span>
            <small>{device.connected ? 'Connected' : device.held ? 'Connecting' : 'Not connected'}{device.battery !== null && ', ' + device.battery + '%'}</small>
            {device.held || (device.lowEnergy && !device.connected)
              ? <button className="small-button" disabled={busy !== undefined} onClick={() => connect(device)}>{device.held ? 'Disconnect' : 'Connect'}</button>
              : <button className="small-button" aria-label={'Manage ' + device.name} onClick={settings}>Manage</button>}
          </div>
        ))}
      </div>
      <div className="module-foot"><button className="small-button" onClick={settings}>Windows settings</button></div>
    </section>
  )
}
