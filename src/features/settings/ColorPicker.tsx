import { useState, type PointerEvent } from 'react'

function rgbToHsv(hex: string) {
  const [r, g, b] = [1, 3, 5].map((offset) => parseInt(hex.slice(offset, offset + 2), 16) / 255)
  const max = Math.max(r, g, b)
  const difference = max - Math.min(r, g, b)
  let hue = 0
  if (difference) {
    if (max === r) hue = (g - b) / difference
    else if (max === g) hue = (b - r) / difference + 2
    else hue = (r - g) / difference + 4
  }
  return { hue: (hue * 60 + 360) % 360, saturation: max ? difference / max : 0, brightness: max }
}

function hsvToHex(hue: number, saturation: number, brightness: number) {
  const channel = (offset: number) => {
    const segment = (offset + hue / 60) % 6
    const value = brightness - brightness * saturation * Math.max(0, Math.min(segment, 4 - segment, 1))
    return Math.round(value * 255).toString(16).padStart(2, '0')
  }
  return '#' + channel(5) + channel(3) + channel(1)
}

export function ColorPicker({ value, change }: { value: string; change: (value: string) => void }) {
  const [input, setInput] = useState<string>()
  const { hue, saturation, brightness } = rgbToHsv(value)
  const angle = hue * Math.PI / 180

  function select(event: PointerEvent<HTMLDivElement>) {
    const bounds = event.currentTarget.getBoundingClientRect()
    const x = (event.clientX - bounds.left) / bounds.width * 2 - 1
    const y = (event.clientY - bounds.top) / bounds.height * 2 - 1
    const nextHue = (Math.atan2(y, x) * 180 / Math.PI + 360) % 360
    change(hsvToHex(nextHue, Math.min(1, Math.hypot(x, y)), brightness || 1))
  }

  return (
    <div className="color-picker">
      <div className="color-wheel" tabIndex={0} role="slider" aria-label="Hue" aria-valuenow={Math.round(hue)} aria-valuemin={0} aria-valuemax={360}
        onPointerDown={(event) => { event.currentTarget.setPointerCapture(event.pointerId); select(event) }}
        onPointerMove={(event) => { if (event.currentTarget.hasPointerCapture(event.pointerId)) select(event) }}
        onKeyDown={(event) => {
          const step = event.key === 'ArrowRight' || event.key === 'ArrowUp' ? 8
            : event.key === 'ArrowLeft' || event.key === 'ArrowDown' ? -8 : 0
          if (step) { event.preventDefault(); change(hsvToHex((hue + step + 360) % 360, saturation || 1, brightness || 1)) }
        }}>
        <span style={{ left: (50 + 46 * Math.cos(angle) * saturation) + '%', top: (50 + 46 * Math.sin(angle) * saturation) + '%', background: value }} />
      </div>
      <div className="color-values">
        <label>Hex color<input className="hex-field" spellCheck={false} aria-label="Glow hex color" maxLength={7} value={input ?? value}
          onChange={(event) => {
            const next = event.target.value
            setInput(next)
            if (/^#[0-9a-f]{6}$/i.test(next)) change(next.toLowerCase())
          }} onBlur={() => setInput(undefined)} /></label>
        <label>Brightness<input type="range" min="0" max="1" step=".01" value={brightness}
          onChange={(event) => change(hsvToHex(hue, saturation, event.target.valueAsNumber))} /></label>
      </div>
    </div>
  )
}
