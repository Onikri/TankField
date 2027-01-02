// Holograms in the match (ar.rs). Row vectors, as the engine multiplies them.
#pragma pack_matrix(row_major)
cbuffer Frame : register(b0) {
    float4x4 to_clip, to_world;
    float4 eye;      // xyz, tangent of half the lens from bottom to top
    float4 size;     // width, height of the picture; time in seconds; the first shape of this draw
    float4 land;     // left, bottom, cells across, cells up
};
struct Shape {
    uint kind, pattern, first, count;
    float4 color, fill;
    float4 a;        // xyz, radius
    float4 b;        // xyz, width of the line
    float4 turn;     // from, sweep (radians); length of a dash and its gap (0: a whole line); speed of the dashes
    float4 more;     // height, head of an arrow, glow, how much is there (0..1)
    float4 lo, hi;   // bounds in the world
};
Texture2D<float> depth : register(t0);
Texture2D<float> heights : register(t1);
StructuredBuffer<Shape> shapes : register(t2);
StructuredBuffer<float4> points : register(t3);
Texture2DArray<float4> faces : register(t4);
SamplerState smooth_sampler : register(s0);
static const float PI = 3.14159265;

struct V { float4 place : SV_Position; nointerpolation uint shape : SHAPE; float3 world : WORLD; float3 normal : NORMAL; float2 uv : UV; };

float ground(float2 at) { return heights.SampleLevel(smooth_sampler, (at - land.xy + 0.5) / land.zw, 0); }
float3 scene(float2 pixel) {
    float d = depth.Load(int3(pixel, 0));
    float4 p = mul(float4(pixel.x * 2 / size.x - 1, 1 - pixel.y * 2 / size.y, d, 1), to_world);
    return p.xyz / p.w;
}

// ---- what lies on the ground: the box around it is drawn, every pixel asks what of the ground is there
static const float3 CUBE[8] = { float3(0,0,0), float3(1,0,0), float3(0,1,0), float3(1,1,0), float3(0,0,1), float3(1,0,1), float3(0,1,1), float3(1,1,1) };
// anticlockwise from outside
static const uint SIDES[36] = { 0,2,3, 0,3,1, 4,5,7, 4,7,6, 0,1,5, 0,5,4, 2,6,7, 2,7,3, 0,4,6, 0,6,2, 1,3,7, 1,7,5 };
V decal_vs(uint v : SV_VertexID, uint i : SV_InstanceID) {
    V o = (V)0;
    o.shape = i + (uint)size.w;
    Shape s = shapes[o.shape];
    o.world = lerp(s.lo.xyz, s.hi.xyz, CUBE[SIDES[v]]);
    o.place = mul(float4(o.world, 1), to_clip);
    return o;
}
float segment(float2 p, float2 a, float2 b, out float t) {
    float2 along = b - a, from = p - a;
    t = saturate(dot(from, along) / max(dot(along, along), 1e-6));
    return length(from - along * t);
}
float triangle_of(float2 p, float2 tip, float2 way, float len, float half_wide) {
    // from the tip back; the way is of length 1
    float2 q = p - tip;
    float x = -dot(q, way), y = abs(q.x * way.y - q.y * way.x);
    float2 n = normalize(float2(-half_wide, len));
    return max(max(dot(float2(x, y), n), x - len), -x);
}
float hatch(uint pattern, float2 p, float px, float time) {
    float d = 1e3, k = 1;
    if (pattern == 1) { float u = (p.x + p.y) * 0.7071; d = abs(frac(u / 0.9) - 0.5) * 0.9; k = 0.16; }
    else if (pattern == 2) { float u = abs(frac((p.x + p.y) * 0.7071 / 1.1) - 0.5), v = abs(frac((p.x - p.y) * 0.7071 / 1.1) - 0.5); d = min(u, v) * 1.1; k = 0.09; }
    else if (pattern == 3) { float2 c = (frac(p) - 0.5); d = min(abs(c.x), abs(c.y)); k = 0.05; d = 0.5 - max(abs(c.x), abs(c.y)); }
    else if (pattern == 4) { float2 c = (frac(p / 0.8) - 0.5) * 0.8; d = length(c); k = 0.14; }
    else if (pattern == 5) { float u = (p.x + p.y) * 0.7071 - time * 0.7; d = abs(frac(u / 1.4) - 0.5) * 1.4; k = 0.3; }
    else return 0;
    return 1 - smoothstep(k * 0.5 - px * 0.5, k * 0.5 + px * 0.7, d);
}
// a colour over another one, both with their alpha multiplied in
float4 over(float4 top, float4 below) { return top + below * (1 - top.a); }
float4 ink(float4 color, float k) { return float4(color.rgb * color.a * k, color.a * k); }
// a line at the distance d from its middle: a dark rim, a glow, the line
float4 stroke_of(float d, float wide, float px, float4 color, float glow) {
    float w = max(wide, px * 1.6) * 0.5;
    float body = 1 - smoothstep(w - px * 0.6, w + px * 0.6, d);
    float rim = 1 - smoothstep(w, w + max(px * 2.0, 0.05), d);
    float light = glow * exp(-max(d - w, 0) / max(0.16, px * 2)) * 0.45;
    float4 o = float4(0, 0, 0, rim * 0.42 * color.a);
    o = over(float4(color.rgb * color.a * light, color.a * light * 0.25), o);
    return over(ink(color, body), o);
}
float dashes(float along, float len, float gap, float speed, float px) {
    if (len <= 0) return 1;
    float all = len + gap, u = frac((along - size.z * speed) / all) * all;
    float e = abs(u - len * 0.5) - len * 0.5;
    return 1 - smoothstep(-px * 0.5, px * 0.5, e);
}
float4 decal_ps(V i) : SV_Target {
    Shape s = shapes[i.shape];
    float3 p = scene(i.place.xy);
    float g = ground(p.xy);
    // under water: where the way of the eye meets the ground the game goes by
    [unroll] for (int k = 0; k < 3; k++) if (p.z < g - 0.01) { p += (eye.xyz - p) * saturate((g - p.z) / max(eye.z - p.z, 1e-3)); g = ground(p.xy); }
    float2 lean = float2(ground(p.xy + float2(0.5, 0)) - ground(p.xy - float2(0.5, 0)), ground(p.xy + float2(0, 0.5)) - ground(p.xy - float2(0, 0.5)));
    float allowed = 0.28 + min(length(lean), 2.5) * 0.75;
    float there = 1 - smoothstep(allowed, allowed + 0.12, p.z - g);
    if (there <= 0 || any(p.xy < s.lo.xy) || any(p.xy > s.hi.xy)) discard;
    float far = distance(p, eye.xyz);
    float px = far * 2 * eye.w / size.y / max(0.35, (eye.z - p.z) / far);
    float2 q = p.xy - s.a.xy;
    float glow = s.more.z, wide = s.b.w, r = s.a.w;
    float4 o = 0;
    if (s.kind == 0) { // a ring or a piece of it, with what it encloses
        float l = length(q), turn = atan2(q.y, q.x);
        float d = l - r, part = 1;
        float at = frac((turn - s.turn.x) / (2 * PI)) * 2 * PI;
        if (s.turn.y < 2 * PI - 1e-3) { float side = min(at, 2 * PI - at) * r; part = at <= s.turn.y ? 1 : 1 - smoothstep(0, px * 1.5, min(at - s.turn.y, 2 * PI - at) * r); }
        float inside = 1 - smoothstep(-px, px, d);
        float body = lerp(0.45, 1, saturate(exp(d / max(r * 0.35, 0.3))));
        o = ink(s.fill, inside * body * (s.pattern == 0 ? 1 : 0.55 + 0.9 * hatch(s.pattern, p.xy, px, size.z)));
        // whole dashes around
        float len = s.turn.z, gap = s.b.z;
        if (len > 0) { float n = max(1, round(2 * PI * r / (len + gap))); float k = 2 * PI * r / n / (len + gap); len *= k; gap *= k; }
        part *= dashes((turn + PI) * r, len, gap, s.turn.w, px);
        o = over(stroke_of(abs(d), wide, px, s.color, glow) * part, o);
    } else if (s.kind == 1) { // a way through points, with a head at its end
        float best = 1e6, along = 0, gone = 0, t;
        uint n = s.count;
        float2 last = points[s.first + n - 1].xy, before = points[s.first + n - 2].xy;
        float2 way = normalize(last - before + 1e-5);
        float head = s.more.y;
        for (uint k = 1; k < n; k++) {
            float2 a = points[s.first + k - 1].xy, b = points[s.first + k].xy;
            float len = distance(a, b);
            if (k == n - 1 && head > 0) b -= way * min(head * 0.8, len);
            float d = segment(p.xy, a, b, t);
            if (d < best) { best = d; along = gone + t * distance(a, b); }
            gone += len;
        }
        float part = dashes(along, s.turn.z, s.b.z, s.turn.w, px);
        // it grows out of nothing at its beginning when it has a head
        float come = head > 0 ? saturate(0.25 + along / max(gone * 0.35, 0.01)) : 1;
        o = stroke_of(best, wide, px, s.color, glow) * part * come;
        if (head > 0) o = over(stroke_of(max(triangle_of(p.xy, last, way, head, head * 0.62), 0), 0.02, px, s.color, glow), o);
    } else if (s.kind == 2) { // an area with corners
        uint n = s.count;
        float2 c = points[s.first].xy;
        float d = dot(p.xy - c, p.xy - c), side = 1, along = 0, gone = 0;
        for (uint k = 0, j = n - 1; k < n; j = k, k++) {
            float2 a = points[s.first + k].xy, b = points[s.first + j].xy, e = b - a, w = p.xy - a;
            float t = saturate(dot(w, e) / max(dot(e, e), 1e-6));
            float2 h = w - e * t;
            if (dot(h, h) < d) { d = dot(h, h); along = gone + (1 - t) * length(e); }
            gone += length(e);
            bool3 cond = bool3(p.y >= a.y, p.y < b.y, e.x * w.y > e.y * w.x);
            if (all(cond) || all(!cond)) side = -side;
        }
        d = side * sqrt(d);
        float inside = 1 - smoothstep(-px, px, d);
        o = ink(s.fill, inside * lerp(0.5, 1, exp(min(d, 0) / 1.5)) * (s.pattern == 0 ? 1 : 0.55 + 0.9 * hatch(s.pattern, p.xy, px, size.z)));
        o = over(stroke_of(abs(d), wide, px, s.color, glow) * dashes(along, s.turn.z, s.b.z, s.turn.w, px), o);
    } else if (s.kind == 3) { // a slice: turn.x its middle, turn.y half of its opening
        float2 way = float2(cos(s.turn.x), sin(s.turn.x));
        float2 l = float2(abs(q.x * way.y - q.y * way.x), dot(q, way));
        float2 c = float2(sin(s.turn.y), cos(s.turn.y));
        float round_side = length(l) - r;
        float straight = length(l - c * clamp(dot(l, c), 0, r));
        float d = max(round_side, straight * sign(c.y * l.x - c.x * l.y));
        float inside = 1 - smoothstep(-px, px, d);
        o = ink(s.fill, inside * lerp(0.35, 1, saturate(length(q) / r)) * (s.pattern == 0 ? 1 : 0.55 + 0.9 * hatch(s.pattern, p.xy, px, size.z)));
        o = over(stroke_of(abs(d), wide, px, s.color, glow), o);
    } else if (s.kind == 4) { // a ruler: a line with a sign at every unit, a longer one at every fifth
        float t, d = segment(p.xy, s.a.xy, s.b.xy, t), len = distance(s.a.xy, s.b.xy), u = t * len;
        o = stroke_of(d, wide, px, s.color, glow);
        float2 way = (s.b.xy - s.a.xy) / max(len, 1e-4);
        float x = dot(q, way), y = abs(q.x * way.y - q.y * way.x), mark = round(x);
        if (mark >= 0 && mark <= len + 1e-3) {
            float tall = fmod(mark, 5) == 0 ? 0.55 : 0.26;
            float d2 = max(abs(x - mark), max(y - tall, 0));
            o = over(stroke_of(d2, wide * 0.8, px, s.color, 0), o);
        }
        float ends = min(max(abs(x), max(y - 0.8, 0)), max(abs(x - len), max(y - 0.8, 0)));
        o = over(stroke_of(ends, wide, px, s.color, glow), o);
    } else if (s.kind == 5) { // a cross
        float t, d = min(segment(q, float2(-r, -r) * 0.7071, float2(r, r) * 0.7071, t), segment(q, float2(-r, r) * 0.7071, float2(r, -r) * 0.7071, t));
        o = stroke_of(d, wide, px, s.color, glow);
    } else if (s.kind == 6) { // a round picture: turn.x is how the camera is turned, turn.y the number of the picture
        float2 across = float2(cos(s.turn.x), sin(s.turn.x)), away = float2(-across.y, across.x);
        float l = length(q), d = l - r;
        float4 face = faces.SampleLevel(smooth_sampler, float3(float2(dot(q, across), -dot(q, away)) / (2 * r) + 0.5, s.turn.y), 0);
        float inside = 1 - smoothstep(-px, px, d);
        o = float4(face.rgb * face.a, face.a) * inside;
        o = over(stroke_of(abs(d), wide, px, s.color, glow), o);
    }
    o *= there * s.more.w;
    if (o.a <= 0.002) discard;
    return o;
}

// ---- what stands in the air
V solid_vs(uint v : SV_VertexID, uint i : SV_InstanceID) {
    V o = (V)0;
    o.shape = i + (uint)size.w;
    Shape s = shapes[o.shape];
    static const float2 QUAD[6] = { float2(0,0), float2(1,0), float2(0,1), float2(0,1), float2(1,0), float2(1,1) };
    uint quad = v / 6;
    float2 c = QUAD[v % 6];
    if (s.kind == 10) { // a dome of 64 x 20 pieces
        float u = ((quad % 64) + c.x) / 64, h = ((quad / 64) + c.y) / 20;
        float turn = u * 2 * PI, up = h * PI * 0.5;
        o.normal = float3(cos(turn) * cos(up), sin(turn) * cos(up), sin(up));
        o.world = s.a.xyz + o.normal * float3(s.a.w, s.a.w, s.more.x);
        if (h == 0) o.world.z = min(o.world.z, ground(o.world.xy)) - 0.3;
        o.normal = normalize(o.normal / float3(s.a.w, s.a.w, max(s.more.x, 0.1)));
        o.uv = float2(u, h);
    } else if (s.kind == 11) { // a line through the air, of 48 pieces, its broad side to the eye
        float t = (quad + c.x) / 48, side = c.y * 2 - 1;
        float3 way = s.b.xyz - s.a.xyz;
        float3 at = s.a.xyz + way * t;
        at.z += 4 * t * (1 - t) * s.more.x;
        float3 along = normalize(way + float3(0, 0, 4 * (1 - 2 * t) * s.more.x) + 1e-5);
        float3 look = at - eye.xyz;
        float px = length(look) * 2 * eye.w / size.y;
        float w = max(s.b.w, px * 2.2) * 3;
        o.world = at + normalize(cross(along, look)) * side * w * 0.5;
        o.uv = float2(t * length(way), side);
        o.normal = float3(length(way), 0, 0);
    } else if (s.kind == 12) { // a wall over a ring or over the sides of an area, 96 pieces
        float t = (quad + c.x) / 96;
        float2 at;
        if (s.count == 0) { at = s.a.xy + s.a.w * float2(cos(t * 2 * PI), sin(t * 2 * PI)); o.uv.x = t * 2 * PI * s.a.w; }
        else { float k = t * s.count; uint n = min((uint)k, s.count - 1); float2 x = points[s.first + n].xy, y = points[s.first + (n + 1) % s.count].xy; at = lerp(x, y, k - n); o.uv.x = distance(x, y) * (k - n); }
        o.world = float3(at, ground(at) - 0.1 + c.y * s.more.x);
        o.uv.y = c.y;
    } else { // a flat ring over the ground
        o.uv = (c * 2 - 1) * (s.a.w + s.b.w + 0.4);
        o.world = s.a.xyz + float3(o.uv, 0);
    }
    o.place = mul(float4(o.world, 1), to_clip);
    return o;
}
float4 solid_ps(V i) : SV_Target {
    Shape s = shapes[i.shape];
    float3 behind = scene(i.place.xy);
    float mine = distance(i.world, eye.xyz), gap = distance(behind, eye.xyz) - mine;
    float seen = saturate(gap / 0.25 + 0.3);
    float px = mine * 2 * eye.w / size.y;
    float3 look = normalize(eye.xyz - i.world);
    float4 o = 0;
    if (s.kind == 10) {
        float rim = pow(1 - saturate(abs(dot(normalize(i.normal), look))), 2.2);
        float r = s.a.w;
        float cu = i.uv.x * 24, cv = i.uv.y * 6;
        float lines = max(1 - smoothstep(0.02, 0.02 + 1.5 * px, abs(frac(cv + 0.5) - 0.5) / 6 * r * 1.57), (i.uv.y < 0.84 ? 1 : 0) * (1 - smoothstep(0.02, 0.02 + 1.5 * px, abs(frac(cu + 0.5) - 0.5) / 24 * 6.28 * r * cos(i.uv.y * PI * 0.5))));
        float sweep = pow(saturate(1 - abs(frac(i.uv.y * 0.8 - size.z * 0.12) - 0.5) * 6), 2) * 0.35;
        float touch = exp(-abs(gap) * 3.5) * step(-0.3, gap);
        float k = s.fill.a * (0.35 + rim * 1.6 + sweep) + s.color.a * (lines * (0.18 + rim * 0.5) + rim * 0.35 + touch * 0.8);
        o = float4(lerp(s.fill.rgb, s.color.rgb, saturate(rim + lines * 0.6 + touch)) * k, k * 0.55);
    } else if (s.kind == 11) {
        float v = abs(i.uv.y), core = 1 - smoothstep(0.26, 0.40, v), halo = pow(saturate(1 - v), 2.2) * s.more.z * 0.6;
        float part = dashes(i.uv.x, s.turn.z, s.turn.y, s.turn.w, px * 2);
        float ends = smoothstep(0, 0.6, i.uv.x) * smoothstep(0, 0.6, i.normal.x - i.uv.x);
        float pulse = 1 + 0.9 * pow(saturate(1 - abs(frac(i.uv.x / 7 - size.z * 0.55) - 0.5) * 8), 2);
        float k = s.color.a * (core * part * pulse + halo) * lerp(0.35, 1, ends);
        float dark = (1 - smoothstep(0.40, 0.62, v)) * part * 0.4 * s.color.a;
        o = over(float4(s.color.rgb * k, saturate(k * 0.8)), float4(0, 0, 0, dark));
        seen = lerp(0.22, 1, seen); // through a body it is still seen, faintly
    } else if (s.kind == 12) {
        float up = 1 - i.uv.y;
        float bars = 0.75 + 0.25 * smoothstep(0.35, 0.5, abs(frac(i.uv.x * 0.8) - 0.5)) + 0.5 * pow(saturate(1 - abs(frac(i.uv.y - size.z * 0.25) - 0.5) * 7), 2);
        float k = s.fill.a * up * up * bars + s.color.a * exp(-i.uv.y * s.more.x * 5);
        o = float4(s.fill.rgb * k, k * 0.6);
    } else {
        float d = length(i.uv) - s.a.w, turn = atan2(i.uv.y, i.uv.x);
        o = stroke_of(abs(d), s.b.w, px * 1.5, s.color, s.more.z) * dashes((turn + PI) * s.a.w, s.turn.z, s.turn.y, s.turn.w, px);
    }
    o *= seen * s.more.w;
    if (o.a <= 0.002) discard;
    return o;
}

// SPDX-License-Identifier: CPAL-1.0
// The contents of this file are subject to the Common Public Attribution License Version 1.0 (the
// "License"); you may not use this file except in compliance with the License. You may obtain a
// copy of the License at https://github.com/Onikri/TankField/blob/main/LICENSE. The License is
// based on the Mozilla Public License Version 1.1 but Sections 14 and 15 have been added to cover
// use of software over a computer network and provide for limited attribution for the Original
// Developer. In addition, Exhibit A has been modified to be consistent with Exhibit B.
// Software distributed under the License is distributed on an "AS IS" basis, WITHOUT WARRANTY OF
// ANY KIND, either express or implied. See the License for the specific language governing rights
// and limitations under the License.
// The Original Code is Tank Field (the original project code by Onikri).
// The Initial Developer of the Original Code is Onikri.
// All portions of the code written by Onikri are Copyright (c) 2026-2027 Onikri.
// All Rights Reserved.
