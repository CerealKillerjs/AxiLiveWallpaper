/**
 * PS3 XMB wave parameters reconstructed from lines.qrc MNU tables
 * (wiki 4.76 examples) and the 4.91 PUP header. Runtime DMA payloads
 * stay nullable until an SPU LS dump exists.
 */

export type Vec3 = [number, number, number]
export type Vec4 = [number, number, number, number]
export type Rgb = [number, number, number]

export type Ps3EnvironmentId =
  | 'yoake'
  | 'day'
  | 'higure'
  | 'night'
  | 'black'
  | 'bright'
  | 'coldboot1'
  | 'gameboot1'
  | 'initial_setting'
  | 'welcome1'
  | 'music_1'

export type Line1Params = {
  state: number
  shader: number
  damping: number
  length: number
  tension: number
  spacing: number
  thinness: number
  brightness: number
  mipmapBias: number
  fresnel: number
  falloff: number
  timestep: number
  perturbation: number
  pos: Vec3
  ang: Vec3
  angRotDeg: number
  end: Vec3
  ffdScale1: Vec3
  ffdScale2: Vec3
  ffdOffset: Vec3
  ffdParam1: number
}

export type BackgroundParams = {
  stops: [Rgb, Rgb, Rgb, Rgb]
  fovyDeg: number
  colourShader: number
  nightBlend: number
  night2dayBegin: number
  night2dayEnd: number
  day2nightBegin: number
  day2nightEnd: number
  daySpread: number
}

export type HdrParams = {
  enabled: boolean
  exposure: number
  whiteLevel: number
  glareLevel: number
  glareThresh: number
}

export type ParticleParams = {
  emitPerFrame: number
  emitProb: number
  emitVelMin: number
  emitVelMul: number
  emitConeDeg: number
  agingSpeed: number
  agingVariance: number
  friction: number
  gravity: number
  wind: Vec3
  brownianScale: number
  deltaTime: number
  sizeMiddle: number
  sizeNear: number
  sizeFar: number
  globalAlpha: number
  glare: number
}

export type ParticleUiParams = {
  brownian: number
  iconWind: number
  iconWindScl: [number, number]
  dpadScale: [number, number]
  dpadRotMax: number
}

export type MonthTheme = {
  month: number
  filter: Rgb
  day: { angleDeg: number; start: Rgb; end: Rgb }
  night: { angleDeg: number; start: Rgb; end: Rgb }
}

export type Ps3WaveParams = {
  source: { firmware: string; module: string; notes: string[] }
  display: { width: number; height: number }
  time: { unit: 'seconds'; timestepXmb: number }
  spline: {
    tableEntries: number
    kernelIters: number
    b300Bytes: number
    b380Bytes: number
    b300Proxy: number[]
    b380: null
    mesh: { uCount: number; vCount: number }
  }
  camera: {
    kind: 'working-view'
    eye: Vec3
    lookAt: Vec3
    up: Vec3
    fovyDeg: number
    aspect: number
    near: number
    far: number
  }
  line1: Line1Params
  background: BackgroundParams
  hdr: HdrParams
  particles: ParticleParams
  particlesUi: ParticleUiParams
  environments: Record<string, Record<string, unknown>>
  themes: MonthTheme[]
}
