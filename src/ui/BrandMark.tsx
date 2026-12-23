import { useEffect, useId, useState, type CSSProperties, type Ref } from 'react'
import type { Config, Track } from '../ipc'
import { useShell } from '../store/shell'

type Pair = [string, string]

const original: Pair = ['#b87aff', '#7631d3']

/** The two strongest colors in a cover, or one color twice when the cover has a single hue. */
async function coverColors(cover: string): Promise<Pair | null> {
  const image = new Image()
  image.src = cover
  await image.decode()
  const canvas = document.createElement('canvas')
  canvas.width = canvas.height = 32
  const context = canvas.getContext('2d')
  if (!context) return null
  context.drawImage(image, 0, 0, 32, 32)
  const { data } = context.getImageData(0, 0, 32, 32)
  const bins = Array.from({ length: 12 }, () => ({ weight: 0, rgb: [0, 0, 0] }))
  for (let i = 0; i < data.length; i += 4) {
    const rgb = [data[i], data[i + 1], data[i + 2]]
    const [r, g, b] = rgb
    const high = Math.max(...rgb)
    const range = high - Math.min(...rgb)
    // Grey and near-black pixels have no useful hue.
    if (range < 28 || high < 50) continue
    const hue = high === r ? (g - b) / range + 6 : high === g ? (b - r) / range + 2 : (r - g) / range + 4
    const bin = bins[Math.floor(hue * 2) % 12]
    bin.weight += range
    rgb.forEach((channel, index) => { bin.rgb[index] += channel * range })
  }
  const score = (index: number) => bins[index].weight
  const first = bins.reduce((best, _, index) => score(index) > score(best) ? index : best, 0)
  if (!score(first)) return null
  const apart = (index: number) => Math.min((index - first + 12) % 12, (first - index + 12) % 12) >= 2
  const second = bins.reduce((best, _, index) => apart(index) && score(index) > (best === first ? score(first) * .06 : score(best)) ? index : best, first)
  const color = (index: number) => '#' + bins[index].rgb.map((sum) => Math.round(sum / score(index)).toString(16).padStart(2, '0')).join('')
  return [color(first), color(second)]
}

function useCoverColors(cover: string | null, active: boolean) {
  const [found, setFound] = useState<{ cover: string; colors: Pair | null }>()
  useEffect(() => {
    if (!cover || !active) return
    let current = true
    const done = (colors: Pair | null) => { if (current) setFound({ cover, colors }) }
    coverColors(cover).then(done, () => done(null))
    return () => { current = false }
  }, [cover, active])
  return active && found?.cover === cover ? found.colors : null
}

/** The main color of the chosen color mode. BERU reports it while the glow runs; the rest is for before that. */
function mainColor(config: Config, track: Track, accent: string | null, musicColor: string | null) {
  if (config.glowMode === 'custom' || config.glowMode === 'music_gradient') return config.glowColor
  if (config.glowMode === 'gradient') return config.gradient[0]
  return accent ?? (config.glowMode === 'music' ? musicColor : null) ?? track.albumColor ?? config.glowColor
}

export function BrandMark({ label, ref }: { label?: string; ref?: Ref<SVGSVGElement> }) {
  const id = useId()
  const { config, track, accent, musicColor } = useShell()
  const style = config.iconStyle
  const cover = useCoverColors(track.cover, style === 'music_gradient')
  const main = mainColor(config, track, accent, musicColor)
  const pair: Pair = style === 'accent' ? [main, main]
    : style === 'custom' ? [config.iconColor, config.iconColor]
      : style === 'gradient' ? [config.iconColor, config.iconTo]
        : style === 'music_gradient' && track.title ? cover ?? (track.albumColor ? [track.albumColor, track.albumColor] : original)
          : original
  return (
    <svg ref={ref} className="brand-mark" viewBox="9 10 46 46" role={label ? 'img' : undefined} aria-label={label} aria-hidden={!label}
      data-tone={pair === original ? undefined : pair[0] === pair[1] ? 'single' : 'pair'}
      style={{ '--face': pair[0], '--face-to': pair[1] } as CSSProperties}>
      <defs><linearGradient id={id} x1="24%" y1="0%" x2="76%" y2="100%"><stop /><stop offset="1" /></linearGradient></defs>
      <g>
        <path className="face" d="M13 30 20 32 22 13 30 24H34L42 13 44 32 51 30 49 42Q44 52 32 53 20 52 15 42Z"
          fill={`url(#${id})`} strokeWidth="1.3" strokeLinejoin="round" />
        <path className="eyes" d="M19 34 29 37 28 43Q21 44 19 34Z" />
        <path className="eyes" d="M45 34 35 37 36 43Q43 44 45 34Z" />
      </g>
    </svg>
  )
}
