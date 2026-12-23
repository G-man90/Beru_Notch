import { useEffect, useState, type CSSProperties } from 'react'
import { ipc, type MediaAction, type Track } from '../../ipc'
import { report, useShell } from '../../store/shell'
import { Icon, IconButton } from '../../ui/Icon'

export function Artwork({ track, size = 26 }: { track: Track; size?: number }) {
  return <div className="art">{track.cover ? <img src={track.cover} alt="" /> : <Icon name="music" size={size} />}</div>
}

export function mediaAction(action: MediaAction) {
  void ipc.mediaControl(action).catch(report)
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

function SourceBadge({ track }: { track: Track }) {
  if (!track.sources.length && !track.source) return null
  const name = sourceName(track.source)
  const glyph = name === 'Spotify' ? 'streaming' : /edge|chrome|firefox|brave/i.test(name) ? 'browser' : 'music'
  return (
    <label className="media-source" data-source={glyph} title={name}>
      <Icon name={glyph} size={12} />
      <select aria-label="Media source" value={track.preferredSource ?? ''}
        onChange={(event) => mediaAction({ type: 'source', id: event.target.value || null })}>
        <option value="">Automatic · {name}</option>
        {track.sources.map((id) => <option key={id} value={id}>{sourceName(id)}</option>)}
      </select>
    </label>
  )
}

export function Transport({ track }: { track: Track }) {
  return (
    <div className="transport" onClick={(event) => event.stopPropagation()}>
      <IconButton icon="prev" title="Previous track" click={() => mediaAction({ type: 'previous' })} disabled={!track.canPrevious} />
      <IconButton icon={track.playing ? 'pause' : 'play'} title={track.playing ? 'Pause' : 'Play'}
        click={() => mediaAction({ type: 'toggle' })} disabled={!track.canToggle} />
      <IconButton icon="next" title="Next track" click={() => mediaAction({ type: 'next' })} disabled={!track.canNext} />
    </div>
  )
}

function formatTime(seconds: number) {
  const total = Math.floor(Math.max(0, seconds))
  return Math.floor(total / 60) + ':' + String(total % 60).padStart(2, '0')
}

function currentPosition(track: Track) {
  const elapsed = track.playing ? Math.max(0, Date.now() - track.updatedAt) / 1000 * track.rate : 0
  return Math.min(Math.max(track.start, track.position + elapsed), Math.max(track.start, track.end))
}

export function Progress({ track, seek = false }: { track: Track; seek?: boolean }) {
  const [position, setPosition] = useState(() => currentPosition(track))
  const mode = useShell((state) => state.mode)
  const [scrub, setScrub] = useState<number>()
  useEffect(() => {
    setScrub(undefined)
    setPosition(currentPosition(track))
    if (!track.playing || mode === 'idle' || track.end <= track.start) return
    const interval = window.setInterval(() => setPosition(currentPosition(track)), 250)
    return () => window.clearInterval(interval)
  }, [track, mode])

  const duration = Math.max(0, track.end - track.start)
  const shownPosition = scrub ?? position
  const percent = duration ? Math.min(1, Math.max(0, (shownPosition - track.start) / duration)) : 0

  function commit() {
    if (scrub === undefined) return
    setPosition(scrub)
    setScrub(undefined)
    mediaAction({ type: 'seek', seconds: scrub })
  }

  if (!seek) return <div className="track" role="progressbar" aria-label="Playback progress" aria-valuenow={Math.round(percent * 100)}><div style={{ transform: 'scaleX(' + percent + ')' }} /></div>

  return (
    <div className="scrubber">
      <time aria-label="Elapsed time">{formatTime(shownPosition - track.start)}</time>
      <input aria-label="Playback position" type="range" min={track.start} max={Math.max(track.end, track.start + 1)}
        style={{ '--seek-percent': percent * 100 + '%' } as CSSProperties}
        step={.1} value={shownPosition} disabled={!track.canSeek || duration === 0}
        onChange={(event) => setScrub(event.target.valueAsNumber)} onPointerUp={commit} onKeyUp={commit} onBlur={commit} />
      <time aria-label="Time remaining">−{formatTime(track.end - shownPosition)}</time>
    </div>
  )
}

export function MediaCard({ expanded, expand }: { expanded: boolean; expand: () => void }) {
  const track = useShell((state) => state.track)
  const artist = track.artist || (track.title ? 'Windows media' : 'Media from Windows appears here')
  if (expanded) {
    return (
      <section className="media-feature" aria-label="Media controls" data-playing={track.playing}>
        <div className="media-feature-title">
          <div className="media-cover"><Artwork track={track} /><SourceBadge track={track} /></div>
          <div className="media-copy">
            <h1 title={track.title}>{track.title || 'Nothing playing'}</h1>
            <p title={artist}>{artist}</p>
            {track.album && <p className="media-album" title={track.album}>{track.album}</p>}
          </div>
          {track.playing && <svg className="media-wave" viewBox="0 0 64 18" aria-hidden="true">
            <path d="M1 10C8 10 9 5 16 5S25 14 32 14 41 4 48 4 56 10 63 10" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" />
          </svg>}
        </div>
        <Progress track={track} seek />
        <Transport track={track} />
      </section>
    )
  }
  return (
    <div>
      <section className="media" onClick={expand}>
        <Artwork track={track} />
        <div className="media-copy"><h1>{track.title || 'Nothing playing'}</h1><p>{artist}</p></div>
        <Transport track={track} />
      </section>
      <Progress track={track} />
    </div>
  )
}
