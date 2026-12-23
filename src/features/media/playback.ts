import { ipc, type MediaAction, type Track } from '../../ipc'
import { report } from '../../store/shell'

export function mediaAction(action: MediaAction) {
  void ipc.mediaControl(action).catch(report)
}

export function currentPosition(track: Track) {
  const elapsed = track.playing ? Math.max(0, Date.now() - track.updatedAt) / 1000 * track.rate : 0
  return Math.min(Math.max(track.start, track.position + elapsed), Math.max(track.start, track.end))
}
