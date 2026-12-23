import { useEffect, useState } from 'react'
import { moduleNames, type ModuleId, type Track } from '../../ipc'
import { useShell } from '../../store/shell'
import { BrandMark } from '../../ui/BrandMark'
import { Icon, IconButton, type IconName } from '../../ui/Icon'
import { currentPosition, mediaAction } from './playback'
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

function Progress({ track }: { track: Track }) {
  const mode = useShell((state) => state.mode)
  const [, tick] = useState(0)
  const duration = Math.max(0, track.end - track.start)
  useEffect(() => {
    if (!track.playing || mode === 'idle' || !duration) return
    const interval = window.setInterval(() => tick((count) => count + 1), 250)
    return () => window.clearInterval(interval)
  }, [track.playing, mode, duration])
  const share = duration ? Math.min(1, (currentPosition(track) - track.start) / duration) : 0
  return (
    <div className="track" role="progressbar" aria-label="Playback progress" aria-valuenow={Math.round(share * 100)}>
      <div style={{ transform: 'scaleX(' + share + ')' }} />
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
          <BrandMark />
          <div><h2>Nothing playing</h2><p>Start a song in Spotify, a browser or any media app and it shows up here.</p></div>
        </div>
        {jumps.length > 0 && <div className="jumps">
          {jumps.map(([id, label, icon]) =>
            <button className="small-button" key={id} title={moduleNames[id]} onClick={() => open(id)}><Icon name={icon} size={15} />{label}</button>)}
        </div>}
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

export function MiniMedia({ expand }: { expand: () => void }) {
  const track = useShell((state) => state.track)
  return (
    <div>
      <section className="media" onClick={expand}>
        <Artwork track={track} />
        <div className="media-copy"><h1>{track.title || 'Nothing playing'}</h1>
          <p>{track.artist || (track.title ? 'Windows media' : 'Media from Windows appears here')}</p></div>
        <Transport track={track} />
      </section>
      <Progress track={track} />
    </div>
  )
}
