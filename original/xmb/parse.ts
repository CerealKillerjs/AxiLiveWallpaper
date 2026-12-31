/**
 * Validate wave-params-ps3.json. Throws Error naming the failing field.
 */
import type {
  BackgroundParams,
  HdrParams,
  Line1Params,
  MonthTheme,
  ParticleParams,
  ParticleUiParams,
  Ps3WaveParams,
  Rgb,
  Vec3
} from './types'

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value)
}

function expectRecord(value: unknown, field: string): Record<string, unknown> {
  if (!isRecord(value)) throw new Error(field)
  return value
}

function expectNumber(value: unknown, field: string): number {
  if (typeof value !== 'number' || !Number.isFinite(value)) throw new Error(field)
  return value
}

function expectString(value: unknown, field: string): string {
  if (typeof value !== 'string') throw new Error(field)
  return value
}

function expectArray(value: unknown, field: string): unknown[] {
  if (!Array.isArray(value)) throw new Error(field)
  return value
}

function expectBoolean(value: unknown, field: string): boolean {
  if (typeof value !== 'boolean') throw new Error(field)
  return value
}

function expectVec3(value: unknown, field: string): Vec3 {
  const arr = expectArray(value, field)
  if (arr.length !== 3) throw new Error(field)
  return [
    expectNumber(arr[0], `${field}[0]`),
    expectNumber(arr[1], `${field}[1]`),
    expectNumber(arr[2], `${field}[2]`)
  ]
}

function expectRgb(value: unknown, field: string): Rgb {
  return expectVec3(value, field)
}

function expectLine1(value: unknown, field: string): Line1Params {
  const o = expectRecord(value, field)
  return {
    state: expectNumber(o.state, `${field}.state`),
    shader: expectNumber(o.shader, `${field}.shader`),
    damping: expectNumber(o.damping, `${field}.damping`),
    length: expectNumber(o.length, `${field}.length`),
    tension: expectNumber(o.tension, `${field}.tension`),
    spacing: expectNumber(o.spacing, `${field}.spacing`),
    thinness: expectNumber(o.thinness, `${field}.thinness`),
    brightness: expectNumber(o.brightness, `${field}.brightness`),
    mipmapBias: expectNumber(o.mipmapBias, `${field}.mipmapBias`),
    fresnel: expectNumber(o.fresnel, `${field}.fresnel`),
    falloff: expectNumber(o.falloff, `${field}.falloff`),
    timestep: expectNumber(o.timestep, `${field}.timestep`),
    perturbation: expectNumber(o.perturbation, `${field}.perturbation`),
    pos: expectVec3(o.pos, `${field}.pos`),
    ang: expectVec3(o.ang, `${field}.ang`),
    angRotDeg: expectNumber(o.angRotDeg, `${field}.angRotDeg`),
    end: expectVec3(o.end, `${field}.end`),
    ffdScale1: expectVec3(o.ffdScale1, `${field}.ffdScale1`),
    ffdScale2: expectVec3(o.ffdScale2, `${field}.ffdScale2`),
    ffdOffset: expectVec3(o.ffdOffset, `${field}.ffdOffset`),
    ffdParam1: expectNumber(o.ffdParam1, `${field}.ffdParam1`)
  }
}

function expectBackground(value: unknown, field: string): BackgroundParams {
  const o = expectRecord(value, field)
  const stops = expectArray(o.stops, `${field}.stops`)
  if (stops.length !== 4) throw new Error(`${field}.stops`)
  return {
    stops: [
      expectRgb(stops[0], `${field}.stops[0]`),
      expectRgb(stops[1], `${field}.stops[1]`),
      expectRgb(stops[2], `${field}.stops[2]`),
      expectRgb(stops[3], `${field}.stops[3]`)
    ],
    fovyDeg: expectNumber(o.fovyDeg, `${field}.fovyDeg`),
    colourShader: expectNumber(o.colourShader, `${field}.colourShader`),
    nightBlend: expectNumber(o.nightBlend, `${field}.nightBlend`),
    night2dayBegin: expectNumber(o.night2dayBegin, `${field}.night2dayBegin`),
    night2dayEnd: expectNumber(o.night2dayEnd, `${field}.night2dayEnd`),
    day2nightBegin: expectNumber(o.day2nightBegin, `${field}.day2nightBegin`),
    day2nightEnd: expectNumber(o.day2nightEnd, `${field}.day2nightEnd`),
    daySpread: expectNumber(o.daySpread, `${field}.daySpread`)
  }
}

function expectHdr(value: unknown, field: string): HdrParams {
  const o = expectRecord(value, field)
  return {
    enabled: expectBoolean(o.enabled, `${field}.enabled`),
    exposure: expectNumber(o.exposure, `${field}.exposure`),
    whiteLevel: expectNumber(o.whiteLevel, `${field}.whiteLevel`),
    glareLevel: expectNumber(o.glareLevel, `${field}.glareLevel`),
    glareThresh: expectNumber(o.glareThresh, `${field}.glareThresh`)
  }
}

function expectParticles(value: unknown, field: string): ParticleParams {
  const o = expectRecord(value, field)
  return {
    emitPerFrame: expectNumber(o.emitPerFrame, `${field}.emitPerFrame`),
    emitProb: expectNumber(o.emitProb, `${field}.emitProb`),
    emitVelMin: expectNumber(o.emitVelMin, `${field}.emitVelMin`),
    emitVelMul: expectNumber(o.emitVelMul, `${field}.emitVelMul`),
    emitConeDeg: expectNumber(o.emitConeDeg, `${field}.emitConeDeg`),
    agingSpeed: expectNumber(o.agingSpeed, `${field}.agingSpeed`),
    agingVariance: expectNumber(o.agingVariance, `${field}.agingVariance`),
    friction: expectNumber(o.friction, `${field}.friction`),
    gravity: expectNumber(o.gravity, `${field}.gravity`),
    wind: expectVec3(o.wind, `${field}.wind`),
    brownianScale: expectNumber(o.brownianScale, `${field}.brownianScale`),
    deltaTime: expectNumber(o.deltaTime, `${field}.deltaTime`),
    sizeMiddle: expectNumber(o.sizeMiddle, `${field}.sizeMiddle`),
    sizeNear: expectNumber(o.sizeNear, `${field}.sizeNear`),
    sizeFar: expectNumber(o.sizeFar, `${field}.sizeFar`),
    globalAlpha: expectNumber(o.globalAlpha, `${field}.globalAlpha`),
    glare: expectNumber(o.glare, `${field}.glare`)
  }
}

function expectParticleUi(value: unknown, field: string): ParticleUiParams {
  const o = expectRecord(value, field)
  const scl = expectArray(o.iconWindScl, `${field}.iconWindScl`)
  const dpad = expectArray(o.dpadScale, `${field}.dpadScale`)
  if (scl.length !== 2 || dpad.length !== 2) throw new Error(field)
  return {
    brownian: expectNumber(o.brownian, `${field}.brownian`),
    iconWind: expectNumber(o.iconWind, `${field}.iconWind`),
    iconWindScl: [
      expectNumber(scl[0], `${field}.iconWindScl[0]`),
      expectNumber(scl[1], `${field}.iconWindScl[1]`)
    ],
    dpadScale: [
      expectNumber(dpad[0], `${field}.dpadScale[0]`),
      expectNumber(dpad[1], `${field}.dpadScale[1]`)
    ],
    dpadRotMax: expectNumber(o.dpadRotMax, `${field}.dpadRotMax`)
  }
}

function expectTheme(value: unknown, field: string): MonthTheme {
  const o = expectRecord(value, field)
  const day = expectRecord(o.day, `${field}.day`)
  const night = expectRecord(o.night, `${field}.night`)
  return {
    month: expectNumber(o.month, `${field}.month`),
    filter: expectRgb(o.filter, `${field}.filter`),
    day: {
      angleDeg: expectNumber(day.angleDeg, `${field}.day.angleDeg`),
      start: expectRgb(day.start, `${field}.day.start`),
      end: expectRgb(day.end, `${field}.day.end`)
    },
    night: {
      angleDeg: expectNumber(night.angleDeg, `${field}.night.angleDeg`),
      start: expectRgb(night.start, `${field}.night.start`),
      end: expectRgb(night.end, `${field}.night.end`)
    }
  }
}

export function parsePs3WaveParams(value: unknown): Ps3WaveParams {
  const root = expectRecord(value, 'root')
  const source = expectRecord(root.source, 'source')
  const display = expectRecord(root.display, 'display')
  const time = expectRecord(root.time, 'time')
  const spline = expectRecord(root.spline, 'spline')
  const mesh = expectRecord(spline.mesh, 'spline.mesh')
  const camera = expectRecord(root.camera, 'camera')
  const notes = expectArray(source.notes, 'source.notes').map((n, i) =>
    expectString(n, `source.notes[${i}]`)
  )
  const proxy = expectArray(spline.b300Proxy, 'spline.b300Proxy').map((n, i) =>
    expectNumber(n, `spline.b300Proxy[${i}]`)
  )
  if (proxy.length !== 16) throw new Error('spline.b300Proxy')
  if (spline.b380 !== null) throw new Error('spline.b380')

  const themes = expectArray(root.themes, 'themes').map((t, i) =>
    expectTheme(t, `themes[${i}]`)
  )
  if (themes.length !== 12) throw new Error('themes')

  const environmentsRaw = expectRecord(root.environments, 'environments')
  const environments: Record<string, Record<string, unknown>> = {}
  for (const [key, value] of Object.entries(environmentsRaw)) {
    environments[key] = expectRecord(value, `environments.${key}`)
  }

  return {
    source: {
      firmware: expectString(source.firmware, 'source.firmware'),
      module: expectString(source.module, 'source.module'),
      notes
    },
    display: {
      width: expectNumber(display.width, 'display.width'),
      height: expectNumber(display.height, 'display.height')
    },
    time: {
      unit: 'seconds',
      timestepXmb: expectNumber(time.timestepXmb, 'time.timestepXmb')
    },
    spline: {
      tableEntries: expectNumber(spline.tableEntries, 'spline.tableEntries'),
      kernelIters: expectNumber(spline.kernelIters, 'spline.kernelIters'),
      b300Bytes: expectNumber(spline.b300Bytes, 'spline.b300Bytes'),
      b380Bytes: expectNumber(spline.b380Bytes, 'spline.b380Bytes'),
      b300Proxy: proxy,
      b380: null,
      mesh: {
        uCount: expectNumber(mesh.uCount, 'spline.mesh.uCount'),
        vCount: expectNumber(mesh.vCount, 'spline.mesh.vCount')
      }
    },
    camera: {
      kind: 'working-view',
      eye: expectVec3(camera.eye, 'camera.eye'),
      lookAt: expectVec3(camera.lookAt, 'camera.lookAt'),
      up: expectVec3(camera.up, 'camera.up'),
      fovyDeg: expectNumber(camera.fovyDeg, 'camera.fovyDeg'),
      aspect: expectNumber(camera.aspect, 'camera.aspect'),
      near: expectNumber(camera.near, 'camera.near'),
      far: expectNumber(camera.far, 'camera.far')
    },
    line1: expectLine1(root.line1, 'line1'),
    background: expectBackground(root.background, 'background'),
    hdr: expectHdr(root.hdr, 'hdr'),
    particles: expectParticles(root.particles, 'particles'),
    particlesUi: expectParticleUi(root.particlesUi, 'particlesUi'),
    environments,
    themes
  }
}

/** Deep-merge a named override onto root LINE1 / HDR / particles. */
export function line1ForEnvironment(
  params: Ps3WaveParams,
  env: string
): Line1Params {
  const line = { ...params.line1, pos: [...params.line1.pos] as Vec3 }
  const over = params.environments[env]
  if (!over || !isRecord(over)) return line
  const L = over.line1
  if (!isRecord(L)) return line
  if (typeof L.damping === 'number') line.damping = L.damping
  if (typeof L.spacing === 'number') line.spacing = L.spacing
  if (typeof L.brightness === 'number') line.brightness = L.brightness
  if (typeof L.fresnel === 'number') line.fresnel = L.fresnel
  if (typeof L.falloff === 'number') line.falloff = L.falloff
  if (typeof L.timestep === 'number') line.timestep = L.timestep
  if (typeof L.perturbation === 'number') line.perturbation = L.perturbation
  if (typeof L.angRotDeg === 'number') line.angRotDeg = L.angRotDeg
  if (typeof L.ffdParam1 === 'number') line.ffdParam1 = L.ffdParam1
  if (typeof L.posX === 'number') line.pos = [L.posX, line.pos[1], line.pos[2]]
  if (typeof L.posZ === 'number') line.pos = [line.pos[0], line.pos[1], L.posZ]
  if (typeof L.ffdScale2X === 'number') {
    line.ffdScale2 = [L.ffdScale2X, line.ffdScale2[1], line.ffdScale2[2]]
  }
  if (typeof L.ffdScale2Y === 'number') {
    line.ffdScale2 = [line.ffdScale2[0], L.ffdScale2Y, line.ffdScale2[2]]
  }
  if (typeof L.ffdScale2Z === 'number') {
    line.ffdScale2 = [line.ffdScale2[0], line.ffdScale2[1], L.ffdScale2Z]
  }
  return line
}

export function hdrForEnvironment(params: Ps3WaveParams, env: string): HdrParams {
  const hdr = { ...params.hdr }
  const over = params.environments[env]
  if (!over || !isRecord(over)) return hdr
  const H = over.hdr
  if (!isRecord(H)) return hdr
  if (typeof H.exposure === 'number') hdr.exposure = H.exposure
  if (typeof H.glareLevel === 'number') hdr.glareLevel = H.glareLevel
  if (typeof H.glareThresh === 'number') hdr.glareThresh = H.glareThresh
  if (typeof H.whiteLevel === 'number') hdr.whiteLevel = H.whiteLevel
  return hdr
}
