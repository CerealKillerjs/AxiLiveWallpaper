/**
 * PS3 XMB day-part clock.
 * Windows come from override BACKGROUND.mnu (NIGHT2DAY 4–6, DAY2NIGHT 18–20)
 * and the four folders yoake / day / higure / night.
 */
import type { Ps3EnvironmentId, Ps3WaveParams } from './types'

export type DayPart = {
  environment: Ps3EnvironmentId
  /** 0 = full day plate, 1 = full night plate. */
  nightBlend: number
  hour: number
}

function wrapHour(hour: number): number {
  const wrapped = hour % 24
  return wrapped < 0 ? wrapped + 24 : wrapped
}

/**
 * Pick the XMB override folder and the night-plate mix for a local hour.
 * `hour` may be fractional (minutes as /60).
 */
export function dayPartForHour(hour: number, params: Ps3WaveParams): DayPart {
  const h = wrapHour(hour)
  const bg = params.background
  const dawn0 = bg.night2dayBegin
  const dawn1 = bg.night2dayEnd
  const dusk0 = bg.day2nightBegin
  const dusk1 = bg.day2nightEnd

  let environment: Ps3EnvironmentId
  if (h >= dusk1 || h < dawn0) environment = 'night'
  else if (h < dawn1) environment = 'yoake'
  else if (h < 16) environment = 'day'
  else environment = 'higure'

  let nightBlend = 0
  if (h >= dusk1 || h < dawn0) nightBlend = 1
  else if (h >= dusk0 && h < dusk1) nightBlend = (h - dusk0) / Math.max(1e-6, dusk1 - dusk0)
  else if (h >= dawn0 && h < dawn1) nightBlend = 1 - (h - dawn0) / Math.max(1e-6, dawn1 - dawn0)

  return { environment, nightBlend, hour: h }
}

/** Advance the PS3 ribbon clock. Unit is seconds (not the PSP 1500-frame wrap). */
export function advancePs3Clock(t: number, dt: number, speed: number): number {
  return t + dt * speed
}
