/**
 * Per-frame PS3 backdrop + the MIT linkev spline knobs.
 * Geometry lives on the GPU (NDC sheet); this only picks month plates.
 */
import { dayPartForHour } from './clock'
import { LINKEV_SPLINE_SETTINGS } from './spline-reverse'
import type { SplineReverseSettings } from './spline-reverse'
import type { ParticleParams, ParticleUiParams, Ps3EnvironmentId, Ps3WaveParams, Rgb } from './types'

export type Ps3Frame = {
  clearA: Rgb
  clearB: Rgb
  angleDeg: number
  dir: [number, number]
  tMin: number
  tSpan: number
  spline: SplineReverseSettings
  particles: ParticleParams
  particlesUi: ParticleUiParams
}

function mix(a: number, b: number, t: number): number {
  return a * (1 - t) + b * t
}

function mixRgb(a: Rgb, b: Rgb, t: number): Rgb {
  return [mix(a[0], b[0], t), mix(a[1], b[1], t), mix(a[2], b[2], t)]
}

function hexRgb(r: number, g: number, b: number): Rgb {
  return [r / 255, g / 255, b / 255]
}

/** DDS-tool angles assume Y-down UVs, matching linkev/ps3xmbwave. */
function angleToDirYDown(angleDeg: number): [number, number] {
  const rad = (angleDeg * Math.PI) / 180
  return [Math.cos(rad), Math.sin(rad)]
}

function computeDirRange(dirX: number, dirY: number): { tMin: number; tSpan: number } {
  const t00 = 0 * dirX + 0 * dirY
  const t10 = 1 * dirX + 0 * dirY
  const t01 = 0 * dirX + 1 * dirY
  const t11 = 1 * dirX + 1 * dirY
  const tMin = Math.min(t00, t10, t01, t11)
  const tMax = Math.max(t00, t10, t01, t11)
  return { tMin, tSpan: Math.max(1e-6, tMax - tMin) }
}

/**
 * Month plate + the published linkev wave settings.
 * LINE1 MNU still drives brightness/fresnel on night overrides.
 */
export function evaluatePs3Frame(
  _tSec: number,
  month: number,
  hour: number,
  params: Ps3WaveParams,
  environment?: Ps3EnvironmentId
): Ps3Frame {
  const part = dayPartForHour(hour, params)
  const env = environment ?? part.environment
  const theme = params.themes[Math.min(11, Math.max(0, month - 1))]
  const dayPlate = theme?.day ?? { start: hexRgb(197, 197, 197), end: hexRgb(201, 201, 201), angleDeg: 90 }
  const nightPlate = theme?.night ?? { start: hexRgb(181, 181, 181), end: hexRgb(0, 0, 0), angleDeg: 90 }
  const blend = env === 'night' ? 1 : env === 'yoake' || env === 'higure' ? part.nightBlend : 0
  const clearA = mixRgb(dayPlate.start, nightPlate.start, blend)
  const clearB = mixRgb(dayPlate.end, nightPlate.end, blend)
  const angleDeg = mix(dayPlate.angleDeg, nightPlate.angleDeg, blend)
  const dir = angleToDirYDown(angleDeg)
  const range = computeDirRange(dir[0], dir[1])

  const spline: SplineReverseSettings = { ...LINKEV_SPLINE_SETTINGS }
  if (env === 'night') {
    spline.brightness = 0.9
    spline.fresnelScale = 0.55
  }

  return {
    clearA,
    clearB,
    angleDeg,
    dir,
    tMin: range.tMin,
    tSpan: range.tSpan,
    spline,
    particles: params.particles,
    particlesUi: params.particlesUi
  }
}
