import type { Config, Track } from '../ipc'

export function applyTheme(config: Config, track: Track, accent: string | null) {
  const root = document.documentElement
  root.dataset.theme = config.theme
  root.dataset.background = config.background
  const background = config.background === 'image' ? config.backgroundImage : config.background === 'album' ? track.cover : null
  root.style.setProperty('--accent', config.syncColor ? accent ?? config.glowColor : config.accentColor)
  root.style.setProperty('--custom-accent', config.accentColor)
  root.style.setProperty('--custom-fill', config.backgroundColor)
  const endColor = config.background === 'music_gradient'
    ? track.albumColor ?? config.backgroundTo
    : config.backgroundTo
  root.style.setProperty('--background-end', endColor)
  root.style.setProperty('--background-image', background ? 'url(' + background + ')' : 'none')
  root.style.setProperty('--radius', config.radius + 'px')
  root.style.setProperty('--panel-blur', config.panelBlur + 'px')
  root.style.setProperty('--panel-opacity', Math.round(config.opacity * 100) + '%')
  root.style.setProperty('--notch-max-height', config.panelHeight + 'px')
  root.style.setProperty('--shadow-strength', Math.min(72, config.intensity * 40) + '%')
  root.style.setProperty('--shadow-spread', Math.round(config.spread * 24) + 'px')
}
