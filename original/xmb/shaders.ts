/**
 * WebGL2 sources matching linkev/PlayStation-3-XMB (MIT).
 * The ribbon follows ps3xmbwave/spline.js. Sparks follow particles.js:
 * soft additive points in screen space, not glued to the ribbon.
 */

export const BG_VERT = `#version 300 es
precision highp float;
in vec2 aPos;
out vec2 vUvYDown;
void main() {
  vUvYDown = vec2(aPos.x * 0.5 + 0.5, 1.0 - (aPos.y * 0.5 + 0.5));
  gl_Position = vec4(aPos, 0.0, 1.0);
}
`

export const BG_FRAG = `#version 300 es
precision highp float;
in vec2 vUvYDown;
out vec4 oColor;
uniform vec3 uColorStart;
uniform vec3 uColorEnd;
uniform vec2 uDir;
uniform float uTMin;
uniform float uTSpan;
uniform vec2 uResolution;
uniform float uReveal;
uniform float uFade;
uniform float uSink;

float revealEdge() {
  return mix(1.16, -1.42, clamp(uReveal, 0.0, 1.0));
}
float revealMask(float ndcX) {
  float edge = revealEdge();
  return smoothstep(edge, edge + 0.32, ndcX);
}
float revealGleam(float ndcX) {
  float edge = revealEdge() + 0.12;
  return exp(-pow((ndcX - edge) * 3.6, 2.0));
}

void main() {
  float t = dot(vUvYDown, uDir);
  float u = clamp((t - uTMin) / max(uTSpan, 1e-6), 0.0, 1.0);
  float g = u * u * (3.0 - 2.0 * u);
  float ndcX = (gl_FragCoord.x / max(uResolution.x, 1.0)) * 2.0 - 1.0;
  float mask = revealMask(ndcX);
  // The gleam rides the revealed edge, then dies so it cannot park on the left.
  float gleam = revealGleam(ndcX);
  gleam *= 1.0 - smoothstep(0.7, 0.92, clamp(uReveal, 0.0, 1.0));
  vec3 plateColor = mix(uColorStart, uColorEnd, g);
  float fade = clamp(uFade, 0.0, 1.0);
  // Boot fades the plate in from black. A wallpaper handoff fades it toward the halo sky instead.
  vec3 halo = vec3(0.019607843, 0.02745098, 0.047058824);
  vec3 boot = (mix(vec3(0.0), plateColor, mask) + vec3(gleam * 0.28) * mask) * fade;
  vec3 sunk = mix(halo, plateColor, fade) + vec3(gleam * 0.28) * mask * fade;
  vec3 color = mix(boot, sunk, step(0.5, uSink));
  oColor = vec4(color, 1.0);
}
`

/** Same displacement the ribbon mesh uses — sparks sample this so they stick. */
const WAVE_DISPLACE_GLSL = `
uniform sampler2D uSplineTex;
uniform float uTime;
uniform float flowSpeed;
uniform float tension;
uniform float damping;
uniform float length;
uniform float spacing;
uniform float perturbation;
uniform float perturbationScale;
uniform float timeStep;
uniform float waveCosAmp;
uniform float waveBias;
uniform float waveHeightScale;
uniform float waveSoftClip;
uniform float ffdYAmp;
uniform float ffdZAmp;
uniform float zDetailScale;
uniform vec3 ffdScale1;
uniform vec3 ffdScale2;
uniform vec3 ffdOffset;

vec3 ps3WavePoint(vec2 aPos) {
  vec3 p = vec3(aPos.x, 0.0, aPos.y);
  vec2 uv = (aPos + 1.0) * 0.5;
  p.y = texture(uSplineTex, uv).r;
  vec3 ffd1 = p * ffdScale1 + ffdOffset;
  vec3 ffd2 = p * ffdScale2 + ffdOffset;
  p.y += sin(ffd1.x + uTime * flowSpeed) * ffdYAmp;
  p.z += cos(ffd2.z + uTime * flowSpeed) * ffdZAmp;
  float baseWave = cos(p.x * 2.0 - uTime * 0.5 * timeStep) * waveCosAmp + waveBias;
  baseWave *= (1.0 - damping);
  baseWave += tension * sin(p.x * length + uTime * flowSpeed * timeStep * 0.25);
  float structured = perturbation * perturbationScale * (
    sin((p.x * length * 6.0 + p.z * 0.5) * spacing * 0.01 + uTime * flowSpeed * timeStep * 0.7) * 0.5 +
    sin((p.x * length * 10.0 - p.z * 0.8) * spacing * 0.005 - uTime * flowSpeed * timeStep * 0.35) * 0.25
  );
  float totalWave = (baseWave + structured) * waveHeightScale;
  totalWave = waveSoftClip * tanh(totalWave / max(waveSoftClip, 1e-4));
  p.y -= totalWave;
  vec2 uv2 = uv;
  uv2.x = fract(uv2.x - uTime * flowSpeed * 0.04 * timeStep);
  p.z -= texture(uSplineTex, uv2).r * zDetailScale;
  return p;
}
`

export const MESH_VERT = `#version 300 es
precision highp float;
in vec2 aPos;
${WAVE_DISPLACE_GLSL}
out vec3 vPos;
void main() {
  vec3 p = ps3WavePoint(aPos);
  gl_Position = vec4(p, 1.0);
  vPos = p;
}
`

export const MESH_FRAG = `#version 300 es
precision highp float;
in vec3 vPos;
out vec4 oColor;
uniform float opacity;
uniform float brightness;
uniform float fresnelPower;
uniform float fresnelScale;
uniform float uReveal;
uniform float uExit;

float revealEdge() {
  return mix(1.16, -1.42, clamp(uReveal, 0.0, 1.0));
}
float revealMask(float ndcX) {
  float edge = revealEdge();
  float mask = smoothstep(edge, edge + 0.32, ndcX);
  // Exit keeps the edge moving from the right to the left, and hides the ribbon behind it.
  return mix(mask, 1.0 - mask, step(0.5, uExit));
}
float revealGleam(float ndcX) {
  float edge = revealEdge() + 0.12;
  return exp(-pow((ndcX - edge) * 3.6, 2.0));
}

void main() {
  vec3 dx = dFdx(vPos);
  vec3 dy = dFdy(vPos);
  vec3 N = normalize(cross(dx, dy));
  float F = fresnelScale * pow(1.0 + dot(vec3(0.0, 0.0, -1.0), N), fresnelPower);
  float mask = revealMask(vPos.x);
  float gleam = revealGleam(vPos.x);
  float alpha = F * opacity * brightness * mask;
  vec3 rgb = vec3(1.0) + vec3(gleam * 0.85);
  oColor = vec4(rgb, alpha);
}
`

/**
 * Full-screen spark field. Homes are scattered; each mote drifts on its own
 * phase so the field does not bunch into diagonal streams.
 */
export const SPARK_VERT = `#version 300 es
precision highp float;
in vec3 aSeed;
uniform float uTime;
uniform float flowSpeed;
uniform float ptSizeBase;
uniform float ptSizeVar;
uniform float uPointScale;
out float vAlpha;
out float vNdcX;
out float vFocus;
void main() {
  float time = uTime * flowSpeed;
  float u = aSeed.y * 2.0 - 1.0;
  float y0 = sign(u) * pow(abs(u), 1.45) * 0.98;

  // Mix the seed so period and phase are not a smooth function of position.
  // A smooth field bunches motes into traveling diagonal lines.
  float n1 = fract(aSeed.x * 91.17 + aSeed.y * 47.91 + aSeed.z * 13.37);
  float n2 = fract(aSeed.y * 67.13 + aSeed.x * 19.49 + aSeed.z * 83.21);
  float n3 = fract(aSeed.x * 43.77 + aSeed.y * 29.33 + n1 * 11.71);
  float n4 = fract(aSeed.y * 53.17 + n2 * 37.13 + n3 * 17.91);
  float wx = 0.16 + n1 * 0.52;
  float wy = 0.12 + n2 * 0.44;
  float px = n3 * 6.2831853;
  float py = n4 * 6.2831853;
  float x = (aSeed.x * 2.0 - 1.0) * 0.9 + sin(time * wx + px) * (0.04 + n2 * 0.07) + sin(time * wy * 1.618 + py) * (0.028 + n1 * 0.05);
  float y = mix(aSeed.y * 2.0 - 1.0, y0, 0.18) * 0.9 + cos(time * wy + py) * (0.035 + n3 * 0.06) + cos(time * wx * 1.414 + px) * (0.022 + n4 * 0.045);

  // A few motes open into soft bokeh discs. Almost all stay small sparks.
  float focus = pow(n1, 14.0);
  vFocus = focus;

  float depth = clamp((aSeed.z - 0.1) / 1.0, 0.0, 1.0);
  float bokeh = mix(1.0, 3.4, focus);
  gl_PointSize = (aSeed.z * ptSizeVar + ptSizeBase) * mix(0.85, 1.2, depth) * bokeh * uPointScale;

  float twinkle = 0.42 + 0.58 * abs(sin(time * 0.7 + n4 * 30.0));
  float presence = mix(1.0, 0.55, smoothstep(0.62, 1.05, abs(y)));
  float edge = smoothstep(1.08, 0.92, abs(x)) * smoothstep(1.08, 0.92, abs(y));
  vAlpha = twinkle * twinkle * presence * mix(0.7, 1.0, depth) * edge;
  vNdcX = x;
  gl_Position = vec4(x, y, 0.0, 1.0);
}
`

export const SPARK_FRAG = `#version 300 es
precision highp float;
in float vAlpha;
in float vNdcX;
in float vFocus;
out vec4 oColor;
uniform float particleOpacity;
uniform float uReveal;
uniform float uExit;

float revealEdge() {
  return mix(1.16, -1.42, clamp(uReveal, 0.0, 1.0));
}
float revealMask(float ndcX) {
  float edge = revealEdge();
  float mask = smoothstep(edge, edge + 0.32, ndcX);
  return mix(mask, 1.0 - mask, step(0.5, uExit));
}

void main() {
  vec2 c = gl_PointCoord * 2.0 - 1.0;
  float d = dot(c, c);
  if (d > 1.0) discard;
  // Sharp sparks stay tight. Out-of-focus motes become wide, soft discs with a faint rim.
  float sharp = mix(7.2, 1.35, vFocus);
  float disc = exp(-d * sharp);
  float rim = smoothstep(0.58, 0.88, sqrt(d)) * (1.0 - smoothstep(0.88, 1.0, sqrt(d)));
  float sparkle = disc + rim * vFocus * 0.22;
  float a = vAlpha * particleOpacity * sparkle * mix(1.0, 0.38, vFocus) * revealMask(vNdcX);
  oColor = vec4(vec3(a), 1.0);
}
`
