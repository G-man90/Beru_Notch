import { useEffect, useRef } from 'react'
import { ipc, moduleNames, native, type ModuleId, type Track } from '../../ipc'
import { useShell } from '../../store/shell'
import { Icon, IconButton, type IconName } from '../../ui/Icon'
import { mediaAction } from './playback'
import { Seek } from './Seek'

function Artwork({ track, size = 26 }: { track: Track; size?: number }) {
  return <div className="art">{track.cover ? <img src={track.cover} alt="" /> : <Icon name="music" size={size} />}</div>
}

function sourceName(id: string) {
  if (/spotify/i.test(id)) return 'Spotify'
  if (/msedge/i.test(id)) return 'Microsoft Edge'
  if (/chrome/i.test(id)) return 'Google Chrome'
  if (/firefox/i.test(id)) return 'Firefox'
  if (/brave/i.test(id)) return 'Brave'
  if (/windowsmedia|zunemusic/i.test(id)) return 'Media Player'
  return id.split(/[\\/]/).pop()?.split('!')[0].replace(/\.exe$/i, '') || 'Windows media'
}

function Source({ track }: { track: Track }) {
  if (!track.sources.length && !track.source) return null
  const name = sourceName(track.source)
  const glyph = name === 'Spotify' ? 'streaming' : /edge|chrome|firefox|brave/i.test(name) ? 'browser' : 'music'
  return (
    <label className="media-source" title="Choose the media source">
      <Icon name={glyph} size={14} /><span>{name}</span>
      <select aria-label="Media source" value={track.preferredSource ?? ''}
        onChange={(event) => mediaAction({ type: 'source', id: event.target.value || null })}>
        <option value="">Automatic · {name}</option>
        {track.sources.map((id) => <option key={id} value={id}>{sourceName(id)}</option>)}
      </select>
    </label>
  )
}

function Transport({ track }: { track: Track }) {
  return (
    <div className="transport" onClick={(event) => event.stopPropagation()}>
      <IconButton icon="prev" solid title="Previous track" click={() => mediaAction({ type: 'previous' })} disabled={!track.canPrevious} />
      <IconButton icon={track.playing ? 'pause' : 'play'} solid={!track.playing} title={track.playing ? 'Pause' : 'Play'}
        click={() => mediaAction({ type: 'toggle' })} disabled={!track.canToggle} />
      <IconButton icon="next" solid title="Next track" click={() => mediaAction({ type: 'next' })} disabled={!track.canNext} />
    </div>
  )
}

const shortcuts: [ModuleId, string, IconName][] = [
  ['output', 'Sound', 'volume'], ['alarm', 'Alarm', 'timer'], ['clipboard', 'Clipboard', 'clipboard'],
]

export function MediaView({ enabled, open }: { enabled: ModuleId[]; open: (id: ModuleId) => void }) {
  const track = useShell((state) => state.track)
  if (!track.title) {
    const jumps = shortcuts.filter(([id]) => enabled.includes(id))
    return (
      <section aria-label="Media controls">
        <div className="quiet">
          <div className="quiet-copy"><h2>Nothing playing</h2><p>Play a song and it shows up here.</p></div>
        {jumps.length > 0 && <div className="jumps">
          {jumps.map(([id, label, icon]) =>
            <button className="small-button" key={id} title={moduleNames[id]} onClick={() => open(id)}><Icon name={icon} size={15} />{label}</button>)}
        </div>}
        </div>
      </section>
    )
  }
  const artist = track.artist || 'Windows media'
  return (
    <section aria-label="Media controls">
      <div className="now">
        <Artwork track={track} size={34} />
        <div className="now-copy">
          <h2 title={track.title}>{track.title}</h2>
          <p title={track.album ? artist + ' · ' + track.album : artist}>{artist}</p>
          <div className="now-controls"><Transport track={track} /><Source track={track} /></div>
        </div>
      </div>
      <Seek track={track} />
    </section>
  )
}

const bars = Array.from({ length: 8 }, (_, index) => index)

/** The same eight bars as the song-change drop-down, driven by the same levels. */
function MiniWave({ playing }: { playing: boolean }) {
  const wave = useRef<HTMLDivElement>(null)
  useEffect(() => {
    const element = wave.current
    if (!native || !playing || !element) return
    const listener = ipc.onLevels((bands) => {
      element.dataset.live = String(!!bands)
      bars.forEach((index) => {
        const bar = element.children[index] as HTMLElement
        bar.style.height = bands ? 4 + 24 * Math.sqrt(Math.min(1, Math.max(0, bands[index] ?? 0))) + 'px' : ''
      })
    })
    return () => {
      void listener.then((stop) => stop(), () => {})
      element.dataset.live = 'false'
      bars.forEach((index) => { (element.children[index] as HTMLElement).style.height = '' })
    }
  }, [playing])
  return <div className="player-wave" data-playing={playing} aria-hidden="true" ref={wave}>{bars.map((index) => <i key={index} />)}</div>
}

export function MiniMedia({ expand }: { expand: () => void }) {
  const track = useShell((state) => state.track)
  return (
    <section className="player" aria-label="Media controls">
      <button type="button" className="player-open" aria-label="Open BERU" onClick={expand} />
      <Artwork track={track} size={22} />
      <div className="player-copy">
        <h1>{track.title || 'Nothing playing'}</h1>
        <p>{track.artist || (track.title ? 'Now playing' : 'Click to open BERU')}</p>
      </div>
      <MiniWave playing={track.playing} />
      <Transport track={track} />
    </section>
  )
}
