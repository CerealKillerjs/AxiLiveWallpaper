/**
 * Screen-space sparkles from linkev/PlayStation-3-XMB (MIT).
 * Defaults are PARTICLE_SETTINGS in ps3xmbwave/particles-settings.js.
 * Seeds follow particles.js: z = pow(random, 8) + 0.1, so almost all points stay dust-sized.
 */

/** Published look, with a slightly thinner field than the original 2000 motes. */
export const PARTICLE_DEFAULTS = {
  count: 1500,
  opacity: 0.75,
  sizeBase: 2.6,
  sizeVar: 1.5,
  flowSpeed: 0.18,
} as const;

/** Integer mix. A sine hash lays sequential seeds on visible curves. */
function hash01(n: number): number {
  let x = Math.imul(n | 0, 0x9e3779b1);
  x = Math.imul(x ^ (x >>> 16), 0x7feb352d);
  x = Math.imul(x ^ (x >>> 15), 0x846ca68b);
  x = (x ^ (x >>> 16)) >>> 0;
  return x / 4294967296;
}

/** Interleaved vec3 seeds: x, y, sizeRand. */
export function buildParticleSeeds(count = PARTICLE_DEFAULTS.count): Float32Array {
  const out = new Float32Array(count * 3);
  for (let i = 0; i < count; i++) {
    const a = hash01(i + 1);
    const b = hash01(i + 0x85ebca6b);
    const c = hash01(i + 0xc2b2ae35);
    out[i * 3] = a;
    out[i * 3 + 1] = b;
    out[i * 3 + 2] = Math.pow(c, 8) + 0.1;
  }
  return out;
}
