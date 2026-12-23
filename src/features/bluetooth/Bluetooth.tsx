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
    <section className="module">
      <h2>Bluetooth <button className="small-button" onClick={settings}>Windows settings</button></h2>
      {!devices.length && <p className="empty">Paired devices appear here.</p>}
      <div className="bluetooth-list">
        {devices.map((device) => (
          <div className="device" key={device.id}>
            <div className="device-label"><Icon name="bluetooth" size={15} /><div><strong>{device.name}</strong>
              <small><span className={device.connected ? 'connected' : undefined}>{device.connected ? 'Connected' : device.held ? 'Connecting' : 'Disconnected'}</span>
                {device.battery !== null && ' · ' + device.battery + '% battery'}</small>
            </div></div>
            {device.held || (device.lowEnergy && !device.connected)
              ? <button className="small-button" disabled={busy !== undefined} onClick={() => connect(device)}>{device.held ? 'Disconnect' : 'Connect'}</button>
              : <button className="small-button" onClick={settings}>Manage</button>}
          </div>
        ))}
      </div>
    </section>
  )
}
