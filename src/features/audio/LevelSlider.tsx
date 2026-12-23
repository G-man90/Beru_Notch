import type { CSSProperties, InputHTMLAttributes } from 'react'
import { Icon } from '../../ui/Icon'

type Props = InputHTMLAttributes<HTMLInputElement> & {
  icon: 'volume' | 'sun'
  label: string
  level: number | undefined
}

export function LevelSlider({ icon, label, level, ...input }: Props) {
  const value = level ?? 0
  return (
    <label className="row" title={input.title ?? label}>
      <Icon name={icon} size={17} /><span className="name short">{label}</span>
      <input {...input} className="thin-range" style={{ '--seek-percent': value + '%' } as CSSProperties}
        type="range" min="0" max="100" step="1" aria-label={label} value={value} disabled={level === undefined} />
      <output>{level === undefined ? '—' : Math.round(level) + '%'}</output>
    </label>
  )
}
