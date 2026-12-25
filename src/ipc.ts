import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'

export type Mode = 'idle' | 'pill' | 'mini' | 'expanded'
export type Action = 'expand' | 'collapse' | 'toggle_pin' | 'settings'

export interface Track {
  title: string
  artist: string
  album: string
  source: string
  sources: string[]
  preferredSource: string | null
  playing: boolean
  canToggle: boolean
  canNext: boolean
  canPrevious: boolean
  canSeek: boolean
  start: number
  end: number
  position: number
  rate: number
  updatedAt: number
  cover: string | null
  albumColor: string | null
}

export interface AudioSession { id: string; name: string; volume: number; muted: boolean }
export interface AudioSnapshot {
  defaultOutput: string
  outputs: { id: string; name: string }[]
  sessions: AudioSession[]
  master: number | null
}
export type AudioRequest = { type: 'output'; id: string }
  | { type: 'volume'; id: string; volume: number }
  | { type: 'mute'; id: string; muted: boolean }

export interface BatteryStatus { percent: number | null; charging: boolean; pluggedIn: boolean }

export interface StatsSnapshot {
  battery: BatteryStatus | null
  cpu: number
  memoryUsed: number
  memoryTotal: number
  gpu: number | null
  download: number
  upload: number
  debug: { cpu: number; memory: number } | null
}

export type MediaAction = { type: 'toggle' | 'next' | 'previous' } | { type: 'seek'; seconds: number }
  | { type: 'source'; id: string | null }

export const emptyTrack: Track = {
  title: '', artist: '', album: '', source: '', sources: [], preferredSource: null, playing: false, canToggle: false, canNext: false,
  canPrevious: false, canSeek: false, start: 0, end: 0, position: 0, rate: 1, updatedAt: 0, cover: null, albumColor: null,
}

export interface ClipboardEntry { id: string; text: string | null; pinned: boolean }
export type ClipboardAction = { type: 'copy' | 'pin'; id: string } | { type: 'clear' }
export interface BluetoothDevice {
  id: string
  name: string
  connected: boolean
  battery: number | null
  lowEnergy: boolean
  held: boolean
}
export interface AlarmSnapshot {
  state: 'idle' | 'running' | 'paused' | 'ringing'
  lengthMs: number
  remainingMs: number
  deadlineMs: number | null
}
export type AlarmAction = { type: 'start' | 'add'; ms: number } | { type: 'pause' | 'resume' | 'snooze' | 'stop' }

export type DuoViewState = 'stopped' | 'starting' | 'off' | 'waiting' | 'streaming'
export interface DuoViewSnapshot { state: DuoViewState; soundOnViewer: boolean; touch: boolean
  /** An older DuoView has no picture settings. */
  resolution?: 'large' | 'balanced' | 'sharp' | null; quality?: 'low' | 'standard' | 'high' | null; fps?: number | null
}
/** `fps` is 0 while nothing on the screen moves. `maxMbps` drops on a weak network. */
export interface DuoViewUsage {
  cpuPercent: number; memoryMb: number
  stream: { width: number; height: number; fps: number; mbps: number; maxMbps: number } | null
  network: { roundTripMs: number; lossPercent: number } | null
}
export type DuoViewAction = 'start' | 'open' | 'quit' | 'sound_laptop' | 'sound_viewer' | 'touch_on' | 'touch_off'
  | 'resolution_large' | 'resolution_balanced' | 'resolution_sharp' | 'quality_low' | 'quality_standard' | 'quality_high' | 'fps_30' | 'fps_60'

export type WifiRadio = 'unavailable' | 'unknown' | 'blocked' | 'off' | 'on'
export interface WifiNetwork {
  name: string
  profile: string | null
  secured: boolean
  signal: number
  connected: boolean
}
export interface WifiSnapshot {
  radio: WifiRadio
  connected: boolean
  ssid: string | null
  networks: WifiNetwork[] | null
}
export type WifiAction =
  | { type: 'status' | 'scan' | 'disconnect' }
  | { type: 'power'; enabled: boolean }
  | { type: 'connect'; profile: string }

export const moduleNames = {
  media: 'Media player', system: 'System', network: 'Network',
  quick: 'Quick actions', output: 'Sound & display', clipboard: 'Clipboard', mixer: 'App mixer',
  bluetooth: 'Bluetooth', alarm: 'Quick alarm', calculator: 'Calculator', wifi: 'Wi-Fi',
}
export type ModuleId = keyof typeof moduleNames

export type Gesture = 'blink' | 'look' | 'wake' | 'tap' | 'music' | 'alarm' | 'peek' | 'charge' | 'low' | 'sleep' | 'split'

export interface Config {
  hoverWidth: number
  dwellMs: number
  hideFullscreen: boolean
  panelWidth: number
  panelHeight: number
  theme: 'dark' | 'light' | 'glass' | 'amoled' | 'custom'
  background: 'theme' | 'solid' | 'gradient' | 'music_gradient' | 'image' | 'album'
  backgroundColor: string
  backgroundTo: string
  backgroundImage: string | null
  accentColor: string
  radius: number
  panelBlur: number
  opacity: number
  modules: { id: ModuleId; enabled: boolean }[]
  glowMode: 'custom' | 'album' | 'music' | 'gradient' | 'music_gradient'
  glowStyle: 'single' | 'mirrored' | 'spectrum' | 'wave' | 'pulse' | 'sweep' | 'level_meter' | 'frequency_lanes' | 'oscilloscope'
    | 'equalizer' | 'led_blocks' | 'beads' | 'helix' | 'comet' | 'ripple' | 'aurora' | 'sparks'
  glowColor: string
  gradient: string[]
  favorites: string[]
  intensity: number
  spread: number
  glowBlur: number
  sensitivity: number
  reactive: boolean
  syncColor: boolean
  iconStyle: 'default' | 'accent' | 'custom' | 'gradient' | 'music_gradient'
  iconColor: string
  iconTo: string
  gesturesEnabled: boolean
  gestureStrength: 'subtle' | 'normal' | 'playful'
  gesturesOff: Gesture[]
  batteryAlerts: boolean
  downloadProgress: boolean
}

export const defaults: Config = {
  hoverWidth: 200, dwellMs: 150, hideFullscreen: true, panelWidth: 620, panelHeight: 300,
  theme: 'dark', background: 'theme', backgroundColor: '#201c22', backgroundTo: '#36222d',
  backgroundImage: null, accentColor: '#ff9569', radius: 25, panelBlur: 22, opacity: 1,
  modules: (Object.keys(moduleNames) as ModuleId[]).map((id) => ({ id, enabled: true })),
  glowMode: 'album', glowStyle: 'single', glowColor: '#ff9569', gradient: ['#ff9569', '#b797ff'], favorites: [],
  intensity: .95, spread: 1, glowBlur: .65, sensitivity: 1, reactive: true, syncColor: true,
  iconStyle: 'default', iconColor: '#ff9569', iconTo: '#b797ff',
  gesturesEnabled: true, gestureStrength: 'normal', gesturesOff: [],
  batteryAlerts: true, downloadProgress: true,
}

export const ipc = {
  action: (action: Action) => invoke<void>('shell_action', { action }),
  panelHeight: (height: number) => invoke<void>('panel_height', { height }),
  mode: () => invoke<Mode>('panel_mode'),
  ready: () => invoke<void>('panel_ready'),
  config: () => invoke<Config>('get_config'),
  media: () => invoke<Track>('media_snapshot'),
  brightness: () => invoke<number | null>('display_brightness'),
  setBrightness: (value: number) => invoke<number | null>('display_brightness', { value }),
  onBrightness: (change: (level: number | null) => void) => listen<number>('brightness', ({ payload }) => change(payload)),
  masterVolume: (value?: number) => invoke<number>('master_volume', { value }),
  audio: () => invoke<AudioSnapshot>('audio_snapshot'),
  audioAction: (action: AudioRequest) => invoke<void>('audio_action', { action }),
  onAudio: (change: (audio: AudioSnapshot) => void) => listen<AudioSnapshot>('audio', ({ payload }) => change(payload)),
  stats: () => invoke<StatsSnapshot>('stats_snapshot'),
  onStats: (change: (stats: StatsSnapshot) => void) => listen<StatsSnapshot>('stats', ({ payload }) => change(payload)),
  mediaControl: (action: MediaAction) => invoke<void>('media_control', { action }),
  onMedia: (change: (track: Track) => void) => listen<Track>('media', ({ payload }) => change(payload)),
  onLevels: (change: (bands: number[] | null) => void) => listen<number[] | null>('audio-levels', ({ payload }) => change(payload)),
  onColor: (change: (colors: { accent: string; musicColor: string | null }) => void) =>
    listen<{ accent: string; musicColor: string | null }>('glow-color', ({ payload }) => change(payload)),
  clipboard: () => invoke<ClipboardEntry[]>('clipboard_snapshot'),
  clipboardThumbnail: (id: string) => invoke<string>('clipboard_thumbnail', { id }),
  clipboardAction: (action: ClipboardAction) => invoke<ClipboardEntry[]>('clipboard_action', { action }),
  onClipboard: (change: (items: ClipboardEntry[]) => void) => listen<ClipboardEntry[]>('clipboard', ({ payload }) => change(payload)),
  bluetooth: () => invoke<BluetoothDevice[]>('bluetooth_snapshot'),
  bluetoothSet: (id: string, connect: boolean) => invoke<void>('bluetooth_set', { id, connect }),
  onBluetooth: (change: (devices: BluetoothDevice[]) => void) => listen<BluetoothDevice[]>('bluetooth', ({ payload }) => change(payload)),
  alarm: (action?: AlarmAction) => invoke<AlarmSnapshot>('quick_alarm', { action }),
  onAlarm: (change: (alarm: AlarmSnapshot) => void) => listen<AlarmSnapshot>('alarm', ({ payload }) => change(payload)),
  onDownloaded: (change: () => void) => listen('downloaded', change),
  duoview: () => invoke<DuoViewSnapshot>('duoview_snapshot'),
  duoviewAction: (action: DuoViewAction) => invoke<void>('duoview_action', { action }),
  duoviewUsage: () => invoke<DuoViewUsage | null>('duoview_usage'),
  onDuoview: (change: (duoview: DuoViewSnapshot) => void) => listen<DuoViewSnapshot>('duoview', ({ payload }) => change(payload)),
  onSplit: (change: () => void) => listen('split', change),
  wifi: (action: WifiAction) => invoke<WifiSnapshot>('wifi_control', { action }),
  openWindows: (target: 'sound' | 'bluetooth' | 'wifi' | 'notifications') => invoke<void>('windows_settings', { target }),
  save: (value: Config) => invoke<Config>('save_config', { value }),
  onPin: (change: (pinned: boolean) => void) => listen<boolean>('panel-pin', ({ payload }) => change(payload)),
  onMode: (change: (mode: Mode) => void) => listen<Mode>('panel-mode', ({ payload }) => change(payload)),
  onConfig: (change: (config: Config) => void) => listen<Config>('config', ({ payload }) => change(payload)),
}

export const native = '__TAURI_INTERNALS__' in window
