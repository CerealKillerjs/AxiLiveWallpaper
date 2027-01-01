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

// A point of the sheet, from -1 to 1 along both sides, on the ribbon.
float3 ribbonAt(float2 a) {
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
    return p;
}

Ribbon RibbonVS(float2 a : POSITION) {
    Ribbon o;
    o.p = ribbonAt(a);
    // OpenGL clips depth to -1..1 and Direct3D to 0..1.
    o.pos = float4(o.p.xy, o.p.z * 0.5 + 0.5, 1);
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

// ---- The change into the tunnel and from the city. The other background arrives in `film`, and the
// ribbon is also a tunnel around us or a sheet over the roofs of the city.

cbuffer Change : register(b1) {
    float kind;          // 1 from the city, 2 into the tunnel
    float viewWidth;     // width of the view of the other background, for a height of 1
    float aspect;
    float fold;          // how far the sheet has become the ribbon
    float4 camera;       // the one of the tunnel: where it is and where it leans
    float4 view[4];      // where the camera of the city looks, and where it is
    float4 swellPhase;
    float4 turn;         // angle of the camera, curl, perspective, stretch
    float4 roll;         // bank, ripples, how far it follows the tunnel, and how soft its edges are
    float4 body;         // drop, glass, how much the corners tell how it faces us, and how thin it is
    float4 threads;      // time of the tunnel, how much its threads shine, and the light at its end
    float4 way[2];       // as U in tunnel.hlsl
    float shown;
    float gleam;
    float extraWhite;
    float cover;         // how much of the plate hides the other background
};
Texture2D film : register(t0);

float4 ChangePlatePS(Plate i) : SV_Target {
    float u = saturate((dot(i.uv, float2(dirX, dirY)) - tMin) / max(tSpan, 1e-6));
    float3 plate = lerp(colorStart, colorEnd, u * u * (3 - 2 * u));
    if (threads.z > 0) {
        float2 q = float2(i.uv.x - 0.5, i.uv.y - 0.5) * float2(aspect, 1) * viewWidth + camera.zw;
        q -= 26 * (way[0].xy + 26 * way[0].zw) * roll.z;
        plate += (float3(0.36, 0.74, 0.82) - plate) * threads.z * (0.45 * exp(-dot(q, q) * 9) + 0.25 * exp(-dot(q, q) * 45));
    }
    return float4(lerp(film.Load(int3(i.pos.xy, 0)).rgb, plate, cover), 1);
}

struct Changing {
    float4 pos : SV_Position;
    float3 p : P;
    float veil : V;
    float asGlass : G;
    float2 facing : F;   // how much it faces us, worked out at the corners, and how much that counts
    float2 lane : L;     // across and along the tunnel
};

// The same height as in the code that moves the roofs.
float swell(float2 w) {
    return 0.72 + 0.26 * sin(w.x * 0.52 + swellPhase.x) + 0.20 * sin(w.y * 0.40 + swellPhase.y)
        + 0.10 * sin((w.x + w.y) * 0.83 + swellPhase.z);
}

// Where the camera of the other background sees a point, which has y down and z ahead.
float2 seenAt(float3 e) {
    float z = max(e.z, 0.35);
    return float2(((e.x - camera.x) / z - camera.z) * 2 / (aspect * viewWidth),
        -((e.y - camera.y) / z - camera.w) * 2 / viewWidth);
}

// How far this column has gone from the roofs to the ribbon.
float foldedAt(float x) { return smoothstep(0, 1, fold * 1.35 - 0.35 * (0.5 - 0.5 * x)); }

float awayAt(float y) { return 1.3 + 30 * pow(max(y * 0.5 + 0.5, 0), 1.7); }

// The same point on the roofs, seen from the camera.
float3 roofAt(float2 a) {
    float away = awayAt(a.y), x = a.x * (2.2 + away * 1.15);
    float2 w = view[3].xz + normalize(view[2].xz) * away + normalize(view[0].xz) * x;
    float3 d = float3(w.x, swell(w), w.y) - view[3].xyz;
    return float3(dot(d, view[0].xyz), dot(d, view[1].xyz), dot(d, view[2].xyz));
}

float3 sheetAt(float2 a) {
    float3 e = roofAt(a);
    return lerp(float3(e.x, -e.y, -e.z) * 0.16, ribbonAt(a), foldedAt(a.x));
}

// The ribbon seen from a camera that goes round until it looks along it, while it curls up around us.
// x to the right, y up, z ahead from the middle of the ribbon, which is 8 away.
float3 tunnelAt(float2 a) {
    float3 r = ribbonAt(a);
    float size = 4 * viewWidth, curl = turn.y;
    float along = lerp(r.x * aspect * size, 15 + a.x * 33, turn.w);
    float around = lerp(-r.z, -a.y, curl), wide = 12.566371 * lerp(0.13, 1, pow(abs(curl), 0.8));
    float angle = around * 3.14159265 * curl;
    // Ripples that run towards us, and close around the tunnel.
    float run = along * 0.42 + roll.y;
    float lift = r.y * size * (1 - curl) + curl * (1 - roll.z)
        * (0.34 * sin(run + 2 * angle) + 0.22 * sin(run * 1.7 - 3 * angle + 1) + 0.12 * sin(run * 2.9 + 5 * angle));
    float2 q = float2(around * wide, lift);
    if (curl > 0.001) {
        float radius = wide / (3.14159265 * curl);
        q = float2((radius - lift) * sin(angle), radius - (radius - lift) * cos(angle));
    }
    q.y += body.x;
    q = float2(q.x * cos(roll.x) - q.y * sin(roll.x), q.x * sin(roll.x) + q.y * cos(roll.x));
    float3 e = float3(along * cos(turn.x) - q.x * sin(turn.x), q.y, along * sin(turn.x) + q.x * cos(turn.x));
    // At the end it is the middle sheet of the tunnel, which bends.
    float z = max(e.z + 8, 0);
    e.xy += z * z * (way[0].xy + z * way[0].zw) * float2(1, -1) * roll.z;
    return e;
}

// a: the place in the sheet, from -1 to 1 along both sides.
Changing ChangeRibbonVS(float2 a : POSITION) {
    Changing o;
    o.p = ribbonAt(a);
    // The depth cuts the rim of the ribbon, and only of the ribbon.
    o.pos = float4(o.p.xy, o.p.z * 0.5 + 0.5, 1);
    o.veil = 1;
    o.asGlass = 0;
    o.facing = 0;
    o.lane = 0;
    if (kind > 1.5) {
        float size = 4 * viewWidth, near = turn.z, s = 0.012;
        float3 e = tunnelAt(a);
        float w = 1 + near * e.z / 8, z = 8 * w;
        o.pos = float4((e.x - near * (camera.x + camera.z * z)) / (size * aspect), (e.y + near * (camera.y + camera.w * z)) / size,
            lerp(o.pos.z, 0.5, saturate(near * 8)) * w, w);
        float3 n = cross(tunnelAt(a + float2(s, 0)) - tunnelAt(a - float2(s, 0)), tunnelAt(a + float2(0, s)) - tunnelAt(a - float2(0, s)));
        o.facing = float2(dot(n / max(length(n), 1e-6), normalize(float3(e.xy * near, near * e.z + 8))), body.z);
        // Nothing just before it reaches us, and fog far away.
        o.veil = lerp(1, smoothstep(0.8, 5.5, z) * exp(-z * z * lerp(0.0022, 0.0038, roll.z)), near)
            * lerp(1, smoothstep(0, 0.22, 1 - abs(a.y)), roll.w);
        // Where the tunnel bends out of sight it melts, as in tunnel.hlsl.
        float2 look = float2(e.x, -e.y) / max(z, 0.5), v = look * z - z * z * (way[0].xy + z * way[0].zw);
        float2 off = look - z * (2 * way[0].xy + 3 * z * way[0].zw);
        o.veil *= lerp(1, smoothstep(0.20, 0.85, dot(v, off) / (length(v) * length(off) + 1e-4)), roll.z);
        o.asGlass = body.y;
        o.lane = float2((-a.y * 3.14159265 + way[1].y) * 1.9098593, e.z + 8);    } else {
        float k = foldedAt(a.x), away = awayAt(a.y), s = 0.02;
        o.pos.xyz = lerp(float3(seenAt(roofAt(a)), 0.5), o.pos.xyz, k);
        float3 here = sheetAt(a);
        float3 n = cross(sheetAt(a + float2(s, 0)) - here, sheetAt(a + float2(0, s)) - here);
        o.facing = float2(n.z / max(length(n), 1e-9), 1 - smoothstep(0.80, 1, k));
        o.p = here;
        o.asGlass = 1 - k;
        // While it folds, its near side melts.
        float melting = smoothstep(0, 0.2, k) * (1 - smoothstep(0.75, 1, k));
        o.veil = lerp(exp(-away * away * 0.0016), 1, k) * lerp(1, smoothstep(0, 0.30, a.y * 0.5 + 0.5), melting);
    }
    return o;
}

float hash(float2 p) {
    float3 q = frac(float3(p.x, p.y, p.x) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return frac((q.x + q.y) * q.z);
}

// The twelve threads of light of tunnel.hlsl, at the same places.
float threadsAt(float2 lane) {
    float t = lane.x, s = lane.y + way[1].x, id = floor(t + 0.5), light = 0;
    float w = max(0.020, fwidth(t) * 2.5);
    for (int i = -1; i <= 1; i++) {
        float k = id + i;
        k -= 12 * floor(k / 12);
        float h = hash(float2(k, 5)), sway = 0.24 * sin(0.1308996 * s + k * 1.9) + 0.03 * sin(0.327249 * s + k * 4.1);
        float x = (t - id - i - sway) * 2.0944;
        float run = frac(s / 32 + threads.x * (0.0300 + 0.0025 * floor(h * 12)) + h * 9), run2 = frac(run + 0.43);
        float shine = 0.26 + 1.5 * pow(1 - run, 9) * smoothstep(0, 0.025, run) + 0.5 * pow(1 - run2, 22) * smoothstep(0, 0.02, run2);
        light += (exp(-x * x / (w * w)) + 0.05 * exp(-x * x / (w * w * 40))) * shine * (0.55 + 0.45 * h);
    }
    return light;
}

float4 ChangeRibbonPS(Changing i) : SV_Target {
    float3 n = normalize(cross(ddx(i.p), -ddy(i.p)));
    float f = max(1 - lerp(n.z, abs(i.facing.x), i.facing.y), 0);
    f *= f;
    float a = fresnelScale * gleam * f * f * ribbonAlpha * shown + extraWhite * (0.35 + f);
    float3 tint = lerp(float3(1, 1, 1), float3(0.50, 0.86, 0.94), i.asGlass * 0.9);
    a = min(a, lerp(1, 0.42, i.asGlass)) * i.veil * (1 - body.w);
    float light = threadsAt(i.lane) * 1.3 * threads.y * i.veil;
    tint = lerp(tint, float3(0.70, 0.96, 1), light / (a + light + 1e-4));
    return float4(tint, min(a + light, 1));
}