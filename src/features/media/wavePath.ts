export const height = 30
const bandCount = 8

export type WaveState = { bands: number[]; peak: number; phase: number }

export const newWave = (): WaveState => ({ bands: Array<number>(bandCount).fill(0), peak: .08, phase: 0 })

/** Moves the wave towards the latest levels. `null` levels mean there is no audio signal to follow. */
export function advance(wave: WaveState, levels: number[] | null, playing: boolean, seconds: number) {
  const loudest = levels ? Math.max(...levels) : 0
  // The peak falls slowly, so quiet tracks still fill the wave and loud ones do not clip.
  wave.peak = Math.max(.02, loudest, wave.peak * Math.exp(-seconds / 4))
  for (let band = 0; band < bandCount; band++) {
    const target = !playing ? 0 : levels ? Math.sqrt(Math.min(1, levels[band] / wave.peak)) : .3
    const rate = target > wave.bands[band] ? 26 : 9
    wave.bands[band] += (target - wave.bands[band]) * (1 - Math.exp(-seconds * rate))
  }
  const bass = (wave.bands[0] + wave.bands[1] + wave.bands[2]) / 3
  wave.phase += seconds * (2.4 + bass * 5)
}

export const settled = (wave: WaveState) => wave.bands.every((band) => band < .004)

/** Draws the played part, from the left edge to `end`. Bass shapes the left of the bar and treble the right. */
export function path({ bands, phase }: WaveState, end: number, width: number) {
  let result = ''
  for (let x = 2; x <= end; x += 2) {
    const position = x / width * (bandCount - 1)
    const band = Math.min(bandCount - 2, Math.floor(position))
    const blend = (1 - Math.cos((position - band) * Math.PI)) / 2
    const level = bands[band] * (1 - blend) + bands[band + 1] * blend
    const taper = Math.min(1, x / 24, (end - x) / 14)
    result += (result ? 'L' : 'M') + x + ' ' + (height / 2 + Math.sin(x * .16 - phase) * level * taper * 11).toFixed(2)
  }
  return result || 'M2 ' + height / 2 + 'h1'
}
