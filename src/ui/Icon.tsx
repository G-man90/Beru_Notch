const paths = {
  sun: 'M12 7a5 5 0 1 1 0 10 5 5 0 0 1 0-10Zm0-5v2m0 16v2M2 12h2m16 0h2M5 5l1.5 1.5m11 11L19 19m0-14-1.5 1.5m-11 11L5 19',
  bolt: 'm13 2-8 12h6l-1 8 9-12h-6l1-8Z',
  battery: 'M3 7h16v10H3zm18 3v4M6 10h7v4H6',
  charging: 'M3 6h17v12H3zm19 4v4m-9-6-4 5h4l-2 3',
  chip: 'M7 7h10v10H7zm3-4v4m4-4v4m-4 10v4m4-4v4M3 10h4m-4 4h4m10-4h4m-4 4h4',
  memory: 'M3 7h18v10H3zm4 3v4m5-4v4m5-4v4m-10 3v3m5-3v3m5-3v3',
  headphones: 'M4 13v-2a8 8 0 0 1 16 0v2M4 13h4v7H6a2 2 0 0 1-2-2zm16 0h-4v7h2a2 2 0 0 0 2-2z',
  external: 'M13 4h7v7m0-7-9 9m8 1v6H4V5h6',
  browser: 'M22 12a10 10 0 1 1-20 0 10 10 0 0 1 20 0ZM2 12h20M12 2a17 17 0 0 1 0 20 17 17 0 0 1 0-20Z',
  streaming: 'M4 9c5-3 11-3 16 0M6 13c4-2 8-2 12 0m-10 4c3-1 5-1 8 0',
  arrowDown: 'M12 4v16m-5-5 5 5 5-5',
  arrowUp: 'M12 20V4m-5 5 5-5 5 5',
  grid: 'M4 4h6v6H4zm10 0h6v6h-6zM4 14h6v6H4zm10 0h6v6h-6z',
  calculator: 'M6 3h12a1 1 0 0 1 1 1v16a1 1 0 0 1-1 1H6a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1Zm2 4h8m-8 4h1m3 0h1m3 0h.01M8 15h1m3 0h1m3 0h.01M8 18h1m3 0h1m3 0h.01',
  music: 'M9 18V5l12-2v13M9 18a3 2.5 0 1 1-6 0 3 2.5 0 0 1 6 0Zm12-2a3 2.5 0 1 1-6 0 3 2.5 0 0 1 6 0ZM9 9l12-2',
  expand: 'M9 4H4v5m11-5h5v5m0 6v5h-5M4 15v5h5',
  close: 'm6 6 12 12M6 18 18 6',
  settings: 'M4 7h16M4 17h16M8 4v6m8 4v6',
  chevron: 'm8 10 4 4 4-4',
  play: 'm9 5 11 7-11 7Z',
  pause: 'M9 5v14m6-14v14',
  next: 'm5 5 11 7-11 7ZM19 5v14',
  prev: 'm19 5-11 7 11 7ZM5 5v14',
  activity: 'M2 12h5l3-7 4 14 3-7h5',
  network: 'M4 9a12 12 0 0 1 16 0M7 12a8 8 0 0 1 10 0m-7 3a3 3 0 0 1 4 0m-2 4h.01',
  traffic: 'M8 20V4m-4 4 4-4 4 4m4-4v16m-4-4 4 4 4-4',
  moon: 'M20.8 15.4A8.7 8.7 0 0 1 8.6 3.2 9.2 9.2 0 1 0 20.8 15.4Z',
  monitor: 'M3 4h18v13H3zM8 21h8m-4-4v4',
  volume: 'M4 9h4l5-4v14l-5-4H4zM16 8a6 6 0 0 1 0 8m3-11a10 10 0 0 1 0 14',
  bluetooth: 'M7 7l10 10-5 4V3l5 4L7 17',
  clipboard: 'M9 5H5v16h14V5h-4M9 3h6v4H9z',
  timer: 'M9 3h6m-3 5v5l3 2m5-2a8 8 0 1 1-16 0 8 8 0 0 1 16 0Z',
  arrow: 'M5 12h13m-5-5 5 5-5 5',
  pin: 'm8 3 8 0-1 7 3 3v2H6v-2l3-3-1-7Zm4 12v6',
  check: 'm5 12 4 4L19 6',
}

export type IconName = keyof typeof paths

const brandMark = new URL('../assets/beru.svg', import.meta.url).href

export function BrandMark({ label = '' }: { label?: string }) {
  return <img className="brand-mark" src={brandMark} alt={label} />
}

export function Icon({ name, size = 18 }: { name: IconName; size?: number }) {
  return <svg aria-hidden="true" width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round"><path d={paths[name]} /></svg>
}

export function IconButton({ icon, title, click, disabled, pressed }: {
  icon: IconName; title: string; click: () => void; disabled?: boolean; pressed?: boolean
}) {
  return <button type="button" className="icon-button" aria-label={title} aria-pressed={pressed} title={title} onClick={click} disabled={disabled}><Icon name={icon} /></button>
}
