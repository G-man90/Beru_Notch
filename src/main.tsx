import { createRoot } from 'react-dom/client'
import { ipc, native } from './ipc'
import { useShell, report } from './store/shell'
import { Panel, act } from './ui/Panel'
import { Settings } from './features/settings/Settings'
import { applyTheme } from './theme/applyTheme'
import { BrandMark } from './ui/BrandMark'
import './theme/theme.css'

const view = new URLSearchParams(location.search).get('view')
const root = createRoot(document.getElementById('root')!)

async function start() {
  if (native) {
    let modeReceived = false
    const listeners = await Promise.allSettled([
      view !== 'settings' && ipc.onConfig((config) => useShell.setState({ config })),
      ipc.onMedia((track) => useShell.setState({ track })),
      ipc.onColor((colors) => useShell.setState(colors)),
      ipc.onPin((pinned) => useShell.setState({ pinned })),
      ipc.onMode((mode) => {
        modeReceived = true
        useShell.setState({ mode })
      }),
    ])
    const [config, mode, track] = await Promise.allSettled([ipc.config(), ipc.mode(), ipc.media()])
    useShell.setState({
      ...(!modeReceived ? { mode: mode.status === 'fulfilled' ? mode.value : 'expanded' } : {}),
      ...(config.status === 'fulfilled' ? { config: config.value } : {}),
      ...(track.status === 'fulfilled' ? { track: track.value } : {}),
    })
    const failure = [...listeners, config, mode, track].find((result) => result.status === 'rejected')
    if (failure?.status === 'rejected') report(failure.reason)
  } else {
    useShell.setState({ mode: view === 'mini' ? 'mini' : 'expanded' })
  }

  const state = useShell.getState()
  applyTheme(state.config, state.track, state.accent)
  useShell.subscribe((next, previous) => {
    const musicBackgroundChanged = next.config.background === 'music_gradient'
      && next.track.albumColor !== previous.track.albumColor
    if (next.config !== previous.config || next.track.cover !== previous.track.cover || next.accent !== previous.accent || musicBackgroundChanged) {
      applyTheme(next.config, next.track, next.accent)
    }
  })

  root.render(view === 'settings' ? <Settings /> : <Panel />)
  if (native && view === 'settings') void ipc.ready().catch(report)

  if (native && view !== 'settings') {
    document.addEventListener('keydown', (event) => {
      if (event.key === 'Escape') act('collapse')
    })
  }
}

void start().catch((error: unknown) => {
  root.render(<main className="settings-window"><BrandMark label="BERU" /><p className="error">{String(error)}</p></main>)
  if (native && view !== 'settings') void ipc.ready().catch(report)
})
