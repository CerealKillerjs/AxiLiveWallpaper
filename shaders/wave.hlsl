// The wave, background and light dust of original/xmb/shaders.ts, for Direct3D 11.
//
// Terms of the original that never change a pixel are left out:
// - The gleam of the ribbon only adds to pure white, which the target already clamps to 1.
// - The background always gets reveal = 1, so its mask is 1 and its gleam is 0.
// The settings of the wave that never change are constants, and each phase that grows with
// time arrives already wrapped, so the motion stays smooth after days of running.
// Run shaders/build.sh after changing this file.

cbuffer Frame : register(b0) {
    float4 phase;        // flow, cos carrier, tension, first ripple
    float ripple2;       // second ripple
    float scroll;        // horizontal scroll of the depth detail, 0..1
    float reveal;
    float fade;
    float3 colorStart; float dirX;
    float3 colorEnd;   float dirY;
    float tMin;
    float tSpan;
    float ribbonAlpha;   // opacity * brightness
    float fresnelScale;
    float2 pixel;        // size of a pixel in clip space
    float sparkTime;
    float pointScale;
};
Texture2D<float> heights : register(t0);
SamplerState linearClamp : register(s0);

static const float LENGTH = 0.306001, SPACING = 407.658, TENSION = 0.12, DAMPING = 0.0001;
static const float PERTURBATION = 0.0998587 * 0.07, SOFT_CLIP = 0.22;

float revealMask(float x) {
    float edge = lerp(1.16, -1.42, saturate(reveal));
    return smoothstep(edge, edge + 0.32, x);
}

// ---- Background

struct Plate { float4 pos : SV_Position; float2 uv : UV; };

Plate PlateVS(uint id : SV_VertexID) {
    Plate o;
    o.uv = float2((id << 1) & 2, id & 2);
    o.pos = float4(o.uv.x * 2 - 1, 1 - o.uv.y * 2, 0, 1);
    return o;
}

float4 PlatePS(Plate i) : SV_Target {
    float u = saturate((dot(i.uv, float2(dirX, dirY)) - tMin) / max(tSpan, 1e-6));
    return float4(lerp(colorStart, colorEnd, u * u * (3 - 2 * u)) * saturate(fade), 1);
}

// ---- Ribbon

struct Ribbon { float4 pos : SV_Position; float3 p : P; };

Ribbon RibbonVS(float2 a : POSITION) {
    float3 p = float3(a.x, 0, a.y);
    float2 uv = (a + 1) * 0.5;
    p.y = heights.SampleLevel(linearClamp, uv, 0);
    float ffd1 = p.x * 5.67726;
    float ffd2 = p.z * 2.88782;
    p.y += sin(ffd1 + phase.x) * 0.05;
    p.z += cos(ffd2 + phase.x) * 0.06;
    float base = cos(p.x * 2 - phase.y) * 0.09 - 0.1;
    base *= 1 - DAMPING;
    base += TENSION * sin(p.x * LENGTH + phase.z);
    float ripples = PERTURBATION * (
        sin((p.x * LENGTH * 6 + p.z * 0.5) * SPACING * 0.01 + phase.w) * 0.5 +
        sin((p.x * LENGTH * 10 - p.z * 0.8) * SPACING * 0.005 - ripple2) * 0.25);
    p.y -= SOFT_CLIP * tanh((base + ripples) * 0.5 / SOFT_CLIP);
    p.z -= heights.SampleLevel(linearClamp, float2(frac(uv.x - scroll), uv.y), 0) * 0.08;
    Ribbon o;
    // OpenGL clips depth to -1..1 and Direct3D to 0..1.
    o.pos = float4(p.xy, p.z * 0.5 + 0.5, 1);
    o.p = p;
    return o;
}

float4 RibbonPS(Ribbon i) : SV_Target {
    // In OpenGL the screen's Y axis points up.
    float3 n = normalize(cross(ddx(i.p), -ddy(i.p)));
    float f = max(1 - n.z, 0);
    f *= f;
    return float4(1, 1, 1, fresnelScale * f * f * ribbonAlpha * revealMask(i.p.x));
}

// ---- Light dust. Each instance is one point sprite.

struct Spark {
    float4 pos : SV_Position;
    float2 c : C;
    nointerpolation float alpha : A;
    nointerpolation float focus : F;
};

Spark SparkVS(float3 seed : POSITION, uint id : SV_VertexID) {
    float time = sparkTime * 0.18;
    float u = seed.y * 2 - 1;
    float y0 = sign(u) * pow(abs(u), 1.45) * 0.98;
    float n1 = frac(seed.x * 91.17 + seed.y * 47.91 + seed.z * 13.37);
    float n2 = frac(seed.y * 67.13 + seed.x * 19.49 + seed.z * 83.21);
    float n3 = frac(seed.x * 43.77 + seed.y * 29.33 + n1 * 11.71);
    float n4 = frac(seed.y * 53.17 + n2 * 37.13 + n3 * 17.91);
    float wx = 0.16 + n1 * 0.52;
    float wy = 0.12 + n2 * 0.44;
    float px = n3 * 6.2831853;
    float py = n4 * 6.2831853;
    float x = (seed.x * 2 - 1) * 0.9 + sin(time * wx + px) * (0.04 + n2 * 0.07) + sin(time * wy * 1.618 + py) * (0.028 + n1 * 0.05);
    float y = lerp(seed.y * 2 - 1, y0, 0.18) * 0.9 + cos(time * wy + py) * (0.035 + n3 * 0.06) + cos(time * wx * 1.414 + px) * (0.022 + n4 * 0.045);

    float focus = pow(n1, 14);
    float depth = saturate(seed.z - 0.1);
    float size = (seed.z * 1.5 + 2.6) * lerp(0.85, 1.2, depth) * lerp(1, 3.4, focus) * pointScale;
    float twinkle = 0.42 + 0.58 * abs(sin(time * 0.7 + n4 * 30));
    float presence = lerp(1, 0.55, smoothstep(0.62, 1.05, abs(y)));
    // The original asks for smoothstep(1.08, 0.92, v), which falls from 1 to 0.
    float edge = (1 - smoothstep(0.92, 1.08, abs(x))) * (1 - smoothstep(0.92, 1.08, abs(y)));

    Spark o;
    o.c = float2(id & 1, id >> 1) * 2 - 1;
    o.pos = float4(float2(x, y) + o.c * size * 0.5 * pixel, 0.5, 1);
    o.focus = focus;
    o.alpha = twinkle * twinkle * presence * lerp(0.7, 1, depth) * edge * 0.75 * lerp(1, 0.38, focus) * revealMask(x);
    return o;
}

float4 SparkPS(Spark i) : SV_Target {
    float d = dot(i.c, i.c);
    if (d > 1) discard;
    float r = sqrt(d);
    float disc = exp(-d * lerp(7.2, 1.35, i.focus));
    float rim = smoothstep(0.58, 0.88, r) * (1 - smoothstep(0.88, 1, r));
    float a = i.alpha * (disc + rim * i.focus * 0.22);
    return float4(a, a, a, 1);
}
