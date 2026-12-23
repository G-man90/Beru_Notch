import { create } from 'zustand'
import { defaults, emptyTrack, type Config, type Mode, type Track } from '../ipc'

type Shell = {
  mode: Mode
  pinned: boolean
  config: Config
  error: string
  track: Track
  accent: string | null
  musicColor: string | null
}

export const useShell = create<Shell>(() => ({ mode: 'idle', pinned: false, config: defaults, error: '', track: emptyTrack, accent: null, musicColor: null }))

export const report = (error: unknown) => {
  useShell.setState({ error: String(error) })
}
