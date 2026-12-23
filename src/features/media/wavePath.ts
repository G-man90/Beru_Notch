export const width = 60
export const height = 26
const steps = 48
const bandCount = 8

export type WaveState = { bands: number[]; peak: number; phase: number }

export const newWave = (): WaveState => ({ bands: Array<number>(bandCount).fill(0), peak: .08, phase: 0 })

/** Moves the wave towards the latest levels. `null` means there is no audio signal to follow. */
export function advance(wave: WaveState, levels: number[] | null, seconds: number) {
  const loudest = levels ? Math.max(...levels) : 0
  // The peak falls slowly, so quiet tracks still fill the wave and loud ones do not clip.
  wave.peak = Math.max(.02, loudest, wave.peak * Math.exp(-seconds / 4))
  for (let band = 0; band < bandCount; band++) {
    const target = levels ? Math.sqrt(Math.min(1, levels[band] / wave.peak)) : .3
    const rate = target > wave.bands[band] ? 26 : 9
    wave.bands[band] += (target - wave.bands[band]) * (1 - Math.exp(-seconds * rate))
  }
  const bass = (wave.bands[0] + wave.bands[1] + wave.bands[2]) / 3
  wave.phase += seconds * (2.4 + bass * 5)
}

/** Bass shapes the left of the line and treble the right. Both ends rest on the centre. */
export function path({ bands, phase }: WaveState) {
  let result = ''
  for (let step = 0; step <= steps; step++) {
    const along = step / steps
    const position = along * (bandCount - 1)
    const band = Math.min(bandCount - 2, Math.floor(position))
    const blend = (1 - Math.cos((position - band) * Math.PI)) / 2
    const level = bands[band] * (1 - blend) + bands[band + 1] * blend
    const taper = Math.sin(along * Math.PI) ** .6
    const y = height / 2 + Math.sin(along * Math.PI * 5 - phase) * level * taper * (height / 2 - 2)
    result += (step ? 'L' : 'M') + (1 + along * (width - 2)).toFixed(1) + ' ' + y.toFixed(2)
  }
  return result
}
