/**
 * WebGL2 path matching linkev/PlayStation-3-XMB: Y-down gradient,
 * NDC spline sheet displaced by a 256×64 R32F texture, additive sparks
 * plus the original screen-space sparkle layer (particles.js defaults).
 */
import type { Ps3Frame } from './evaluate'
import { buildParticleSeeds, PARTICLE_DEFAULTS } from './particle-field'
import {
  createSplineReversePipeline,
  SPLINE_TEX_H,
  SPLINE_TEX_W,
  type SplineReverseSettings
} from './spline-reverse'
import { BG_FRAG, BG_VERT, MESH_FRAG, MESH_VERT, SPARK_FRAG, SPARK_VERT } from './shaders'

export type Ps3Renderer = {
  draw(
    frame: Ps3Frame,
    timeSec: number,
    wireframe: boolean,
    reveal?: number,
    particles?: boolean,
  ): void
  resize(cssW: number, cssH: number, dpr: number): void
}

const GRID_RES = 100

/** Ribbon clock only. A little under realtime so the wave reads slower than the spark field. */
const WAVE_TIME_SCALE = 0.7

function compile(gl: WebGL2RenderingContext, type: number, src: string): WebGLShader {
  const sh = gl.createShader(type)
  if (!sh) throw new Error('WebGL2 createShader failed')
  gl.shaderSource(sh, src)
  gl.compileShader(sh)
  if (!gl.getShaderParameter(sh, gl.COMPILE_STATUS)) {
    const log = gl.getShaderInfoLog(sh) ?? 'compile failed'
    gl.deleteShader(sh)
    throw new Error(log)
  }
  return sh
}

function link(gl: WebGL2RenderingContext, vert: string, frag: string): WebGLProgram {
  const vs = compile(gl, gl.VERTEX_SHADER, vert)
  const fs = compile(gl, gl.FRAGMENT_SHADER, frag)
  const prog = gl.createProgram()
  if (!prog) throw new Error('WebGL2 createProgram failed')
  gl.attachShader(prog, vs)
  gl.attachShader(prog, fs)
  gl.linkProgram(prog)
  gl.deleteShader(vs)
  gl.deleteShader(fs)
  if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) {
    const log = gl.getProgramInfoLog(prog) ?? 'link failed'
    gl.deleteProgram(prog)
    throw new Error(log)
  }
  return prog
}

function requireBuffer(gl: WebGL2RenderingContext): WebGLBuffer {
  const buf = gl.createBuffer()
  if (!buf) throw new Error('WebGL2 createBuffer failed')
  return buf
}

function requireTexture(gl: WebGL2RenderingContext): WebGLTexture {
  const tex = gl.createTexture()
  if (!tex) throw new Error('WebGL2 createTexture failed')
  return tex
}

function uloc(gl: WebGL2RenderingContext, program: WebGLProgram, name: string): WebGLUniformLocation | null {
  return gl.getUniformLocation(program, name)
}

/** Degenerate-restart triangle-strip grid in NDC, same layout as linkev. */
function createGrid(res: number): { verts: Float32Array; idx: Uint16Array } {
  const strips = res - 1
  const vertsPerStrip = res * 2
  const verts = new Float32Array(strips * vertsPerStrip * 2)
  let vi = 0
  for (let y = 0; y < strips; y++) {
    for (let x = 0; x < res; x++) {
      const fx = (x / (res - 1)) * 2 - 1
      verts[vi++] = fx
      verts[vi++] = ((y + 1) / (res - 1)) * 2 - 1
      verts[vi++] = fx
      verts[vi++] = (y / (res - 1)) * 2 - 1
    }
  }
  const idx = new Uint16Array(strips * (vertsPerStrip + 2) - 2)
  let ii = 0
  let base = 0
  for (let s = 0; s < strips; s++) {
    if (s > 0) {
      idx[ii++] = base - 1
      idx[ii++] = base
    }
    for (let i = 0; i < vertsPerStrip; i++) idx[ii++] = base + i
    base += vertsPerStrip
  }
  return { verts, idx: idx.subarray(0, ii) }
}

type DisplaceU = {
  tex: WebGLUniformLocation | null
  time: WebGLUniformLocation | null
  flowSpeed: WebGLUniformLocation | null
  tension: WebGLUniformLocation | null
  damping: WebGLUniformLocation | null
  length: WebGLUniformLocation | null
  spacing: WebGLUniformLocation | null
  perturbation: WebGLUniformLocation | null
  perturbationScale: WebGLUniformLocation | null
  timeStep: WebGLUniformLocation | null
  waveCosAmp: WebGLUniformLocation | null
  waveBias: WebGLUniformLocation | null
  waveHeightScale: WebGLUniformLocation | null
  waveSoftClip: WebGLUniformLocation | null
  ffdScale1: WebGLUniformLocation | null
  ffdScale2: WebGLUniformLocation | null
  ffdOffset: WebGLUniformLocation | null
  ffdYAmp: WebGLUniformLocation | null
  ffdZAmp: WebGLUniformLocation | null
  zDetailScale: WebGLUniformLocation | null
}

function displaceLocs(gl: WebGL2RenderingContext, prog: WebGLProgram): DisplaceU {
  return {
    tex: uloc(gl, prog, 'uSplineTex'),
    time: uloc(gl, prog, 'uTime'),
    flowSpeed: uloc(gl, prog, 'flowSpeed'),
    tension: uloc(gl, prog, 'tension'),
    damping: uloc(gl, prog, 'damping'),
    length: uloc(gl, prog, 'length'),
    spacing: uloc(gl, prog, 'spacing'),
    perturbation: uloc(gl, prog, 'perturbation'),
    perturbationScale: uloc(gl, prog, 'perturbationScale'),
    timeStep: uloc(gl, prog, 'timeStep'),
    waveCosAmp: uloc(gl, prog, 'waveCosAmp'),
    waveBias: uloc(gl, prog, 'waveBias'),
    waveHeightScale: uloc(gl, prog, 'waveHeightScale'),
    waveSoftClip: uloc(gl, prog, 'waveSoftClip'),
    ffdScale1: uloc(gl, prog, 'ffdScale1'),
    ffdScale2: uloc(gl, prog, 'ffdScale2'),
    ffdOffset: uloc(gl, prog, 'ffdOffset'),
    ffdYAmp: uloc(gl, prog, 'ffdYAmp'),
    ffdZAmp: uloc(gl, prog, 'ffdZAmp'),
    zDetailScale: uloc(gl, prog, 'zDetailScale')
  }
}

export function createPs3Renderer(gl: WebGL2RenderingContext): Ps3Renderer {
  gl.getExtension('OES_texture_float_linear')
  gl.getExtension('EXT_color_buffer_float')

  const bgProg = link(gl, BG_VERT, BG_FRAG)
  const waveProg = link(gl, MESH_VERT, MESH_FRAG)
  const sparkProg = link(gl, SPARK_VERT, SPARK_FRAG)
  const pipeline = createSplineReversePipeline()
  const splineData = new Float32Array(SPLINE_TEX_W * SPLINE_TEX_H)

  const quad = requireBuffer(gl)
  gl.bindBuffer(gl.ARRAY_BUFFER, quad)
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 1, -1, -1, 1, 1, 1]), gl.STATIC_DRAW)

  const grid = createGrid(GRID_RES)
  const gridPos = requireBuffer(gl)
  const gridIdx = requireBuffer(gl)
  gl.bindBuffer(gl.ARRAY_BUFFER, gridPos)
  gl.bufferData(gl.ARRAY_BUFFER, grid.verts, gl.STATIC_DRAW)
  gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, gridIdx)
  gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, grid.idx, gl.STATIC_DRAW)

  const splineTex = requireTexture(gl)
  gl.bindTexture(gl.TEXTURE_2D, splineTex)
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE)
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE)
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR)
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR)
  gl.texImage2D(gl.TEXTURE_2D, 0, gl.R32F, SPLINE_TEX_W, SPLINE_TEX_H, 0, gl.RED, gl.FLOAT, splineData)

  const sparkBuf = requireBuffer(gl)
  gl.bindBuffer(gl.ARRAY_BUFFER, sparkBuf)
  gl.bufferData(gl.ARRAY_BUFFER, buildParticleSeeds(PARTICLE_DEFAULTS.count), gl.STATIC_DRAW)

  const locBgPos = gl.getAttribLocation(bgProg, 'aPos')
  const locWavePos = gl.getAttribLocation(waveProg, 'aPos')
  const locSeed = gl.getAttribLocation(sparkProg, 'aSeed')

  const bgU = {
    colorStart: uloc(gl, bgProg, 'uColorStart'),
    colorEnd: uloc(gl, bgProg, 'uColorEnd'),
    dir: uloc(gl, bgProg, 'uDir'),
    tMin: uloc(gl, bgProg, 'uTMin'),
    tSpan: uloc(gl, bgProg, 'uTSpan'),
    resolution: uloc(gl, bgProg, 'uResolution'),
    reveal: uloc(gl, bgProg, 'uReveal'),
    fade: uloc(gl, bgProg, 'uFade'),
    sink: uloc(gl, bgProg, 'uSink')
  }

  const waveU = displaceLocs(gl, waveProg)
  const meshLook = {
    opacity: uloc(gl, waveProg, 'opacity'),
    brightness: uloc(gl, waveProg, 'brightness'),
    fresnelPower: uloc(gl, waveProg, 'fresnelPower'),
    fresnelScale: uloc(gl, waveProg, 'fresnelScale'),
    reveal: uloc(gl, waveProg, 'uReveal'),
    exit: uloc(gl, waveProg, 'uExit')
  }
  const sparkU = {
    time: uloc(gl, sparkProg, 'uTime'),
    flowSpeed: uloc(gl, sparkProg, 'flowSpeed'),
    ratio: uloc(gl, sparkProg, 'ratio'),
    opacity: uloc(gl, sparkProg, 'particleOpacity'),
    sizeBase: uloc(gl, sparkProg, 'ptSizeBase'),
    sizeVar: uloc(gl, sparkProg, 'ptSizeVar'),
    reveal: uloc(gl, sparkProg, 'uReveal'),
    exit: uloc(gl, sparkProg, 'uExit'),
    pointScale: uloc(gl, sparkProg, 'uPointScale')
  }

  function bindDisplace(u: DisplaceU, s: SplineReverseSettings, timeSec: number): void {
    gl.uniform1i(u.tex, 0)
    gl.uniform1f(u.time, timeSec)
    gl.uniform1f(u.flowSpeed, s.flowSpeed)
    gl.uniform1f(u.tension, s.tension)
    gl.uniform1f(u.damping, s.damping)
    gl.uniform1f(u.length, s.length)
    gl.uniform1f(u.spacing, s.spacing)
    gl.uniform1f(u.perturbation, s.perturbation)
    gl.uniform1f(u.perturbationScale, s.perturbationScale)
    gl.uniform1f(u.timeStep, s.timeStep)
    gl.uniform1f(u.waveCosAmp, s.waveCosAmp)
    gl.uniform1f(u.waveBias, s.waveBias)
    gl.uniform1f(u.waveHeightScale, s.waveHeightScale)
    gl.uniform1f(u.waveSoftClip, s.waveSoftClip)
    gl.uniform3f(u.ffdScale1, s.ffdScale1X, s.ffdScale1Y, s.ffdScale1Z)
    gl.uniform3f(u.ffdScale2, s.ffdScale2X, s.ffdScale2Y, s.ffdScale2Z)
    gl.uniform3f(u.ffdOffset, s.ffdOffsetX, s.ffdOffsetY, s.ffdOffsetZ)
    gl.uniform1f(u.ffdYAmp, s.ffdYAmp)
    gl.uniform1f(u.ffdZAmp, s.ffdZAmp)
    gl.uniform1f(u.zDetailScale, s.zDetailScale)
  }

  let pointScale = 1

  return {
    resize(cssW, cssH, dpr) {
      pointScale = Math.min(Math.max(dpr, 1), 2)
      const w = Math.max(1, Math.round(cssW * dpr))
      const h = Math.max(1, Math.round(cssH * dpr))
      gl.canvas.width = w
      gl.canvas.height = h
      gl.viewport(0, 0, w, h)
    },
    draw(frame, timeSec, wireframe, reveal = 1, particles = true, plate = 1, exit = false, sink = false) {
      const sweep = Math.min(1, Math.max(0, reveal))
      const leaving = exit ? 1 : 0
      const fade = Math.min(1, Math.max(0, plate))
      const halo = [5 / 255, 7 / 255, 12 / 255]
      const waveTime = timeSec * WAVE_TIME_SCALE
      pipeline.writeDisplacementTexture(frame.spline, waveTime, splineData, SPLINE_TEX_W, SPLINE_TEX_H)
      gl.bindTexture(gl.TEXTURE_2D, splineTex)
      gl.texSubImage2D(
        gl.TEXTURE_2D,
        0,
        0,
        0,
        SPLINE_TEX_W,
        SPLINE_TEX_H,
        gl.RED,
        gl.FLOAT,
        splineData
      )

      gl.disable(gl.DEPTH_TEST)
      gl.disable(gl.CULL_FACE)
      gl.disable(gl.BLEND)
      // The plate fades in before the logo. The ribbon still waits for the boot sweep.
      const clearA = sink
        ? [
            frame.clearA[0] * fade + halo[0] * (1 - fade),
            frame.clearA[1] * fade + halo[1] * (1 - fade),
            frame.clearA[2] * fade + halo[2] * (1 - fade),
          ]
        : frame.clearA
      gl.clearColor(clearA[0], clearA[1], clearA[2], 1)
      gl.clear(gl.COLOR_BUFFER_BIT)

      gl.useProgram(bgProg)
      gl.bindBuffer(gl.ARRAY_BUFFER, quad)
      gl.enableVertexAttribArray(locBgPos)
      gl.vertexAttribPointer(locBgPos, 2, gl.FLOAT, false, 0, 0)
      gl.uniform3f(bgU.colorStart, frame.clearA[0], frame.clearA[1], frame.clearA[2])
      gl.uniform3f(bgU.colorEnd, frame.clearB[0], frame.clearB[1], frame.clearB[2])
      gl.uniform2f(bgU.dir, frame.dir[0], frame.dir[1])
      gl.uniform1f(bgU.tMin, frame.tMin)
      gl.uniform1f(bgU.tSpan, frame.tSpan)
      gl.uniform2f(bgU.resolution, gl.canvas.width, gl.canvas.height)
      gl.uniform1f(bgU.reveal, 1)
      gl.uniform1f(bgU.fade, fade)
      gl.uniform1f(bgU.sink, sink ? 1 : 0)
      gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4)

      gl.enable(gl.BLEND)
      // Blend the ribbon color only. Keeping destination alpha at 1 stops the
      // page behind the canvas from lighting the wave after the intro.
      gl.blendFuncSeparate(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA, gl.ZERO, gl.ONE)
      gl.useProgram(waveProg)
      gl.activeTexture(gl.TEXTURE0)
      gl.bindTexture(gl.TEXTURE_2D, splineTex)
      bindDisplace(waveU, frame.spline, waveTime)
      gl.uniform1f(meshLook.opacity, frame.spline.opacity)
      gl.uniform1f(meshLook.brightness, frame.spline.brightness)
      gl.uniform1f(meshLook.fresnelPower, frame.spline.fresnelPower)
      gl.uniform1f(meshLook.fresnelScale, frame.spline.fresnelScale)
      gl.uniform1f(meshLook.reveal, sweep)
      gl.uniform1f(meshLook.exit, leaving)
      gl.bindBuffer(gl.ARRAY_BUFFER, gridPos)
      gl.enableVertexAttribArray(locWavePos)
      gl.vertexAttribPointer(locWavePos, 2, gl.FLOAT, false, 0, 0)
      gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, gridIdx)
      gl.drawElements(
        wireframe ? gl.LINE_STRIP : gl.TRIANGLE_STRIP,
        grid.idx.length,
        gl.UNSIGNED_SHORT,
        0
      )

      if (particles) {
        gl.blendFuncSeparate(gl.ONE, gl.ONE, gl.ZERO, gl.ONE)
        gl.useProgram(sparkProg)
        const aspect = gl.canvas.width / Math.max(1, gl.canvas.height)
        gl.uniform1f(sparkU.time, timeSec + 180)
        gl.uniform1f(sparkU.flowSpeed, PARTICLE_DEFAULTS.flowSpeed)
        gl.uniform1f(sparkU.ratio, Math.max(1, Math.min(aspect, 2)) * 0.375)
        gl.uniform1f(sparkU.opacity, PARTICLE_DEFAULTS.opacity)
        gl.uniform1f(sparkU.sizeBase, PARTICLE_DEFAULTS.sizeBase)
        gl.uniform1f(sparkU.sizeVar, PARTICLE_DEFAULTS.sizeVar)
        gl.uniform1f(sparkU.pointScale, pointScale)
        gl.uniform1f(sparkU.reveal, sweep)
        gl.uniform1f(sparkU.exit, leaving)
        gl.bindBuffer(gl.ARRAY_BUFFER, sparkBuf)
        gl.enableVertexAttribArray(locSeed)
        gl.vertexAttribPointer(locSeed, 3, gl.FLOAT, false, 0, 0)
        gl.drawArrays(gl.POINTS, 0, PARTICLE_DEFAULTS.count)
        gl.blendFuncSeparate(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA, gl.ZERO, gl.ONE)
      }
    }
  }
}
