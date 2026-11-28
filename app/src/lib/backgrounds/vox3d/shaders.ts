// Шейдеры 3D-фона: трассировка лучей по сетке блоков (как Minecraft с шейдерами), затем свечение, лучи солнца и тонкоррекция.

export const VS = /* glsl */ `#version 300 es
in vec2 aPos;
out vec2 vUv;
void main() {
  vUv = aPos * 0.5 + 0.5;
  gl_Position = vec4(aPos, 0.0, 1.0);
}`;

export const SCENE_FS = /* glsl */ `#version 300 es
precision highp float;
precision highp int;
precision highp usampler3D;
precision highp usampler2D;
in vec2 vUv;
out vec4 oColor;

uniform usampler3D uWorld;
// занятость кубов 4×4×4: 0 — внутри только воздух, луч перескакивает куб целиком
uniform usampler3D uBrick;
uniform ivec3 uSize;
uniform sampler2D uAtlas;
uniform usampler2D uMat;
uniform vec2 uRes;
uniform vec3 uCamPos;
uniform mat3 uCamRot;
uniform float uFov;
uniform float uTime;

uniform vec3 uSunDir;
uniform vec3 uSunCol;
uniform vec3 uZenith;
uniform vec3 uHorizon;
uniform vec3 uGround;
uniform vec3 uFogCol;
uniform float uFogDensity;
uniform float uFogHeight;
uniform vec3 uAmbUp;
uniform vec3 uAmbDown;
uniform float uSunSize;
uniform float uMoon;
uniform float uStars;
uniform float uAurora;
uniform vec3 uAur1;
uniform vec3 uAur2;
uniform float uClouds;
uniform float uCloudY;
uniform vec3 uCloudCol;
uniform vec3 uWaterCol;
uniform float uGlow;

uniform int uSteps;
uniform int uShadowSteps;
uniform int uReflect;

uniform vec4 uLightPos[16];
uniform vec4 uLightCol[16];
uniform int uLightN;

const int F_CUTOUT = 1;
const int F_WATER = 2;
const int F_LAVA = 4;
const int F_GLASS = 8;

float hash12(vec2 p) { vec3 p3 = fract(vec3(p.xyx) * .1031); p3 += dot(p3, p3.yzx + 33.33); return fract((p3.x + p3.y) * p3.z); }
float hash13(vec3 p3) { p3 = fract(p3 * .1031); p3 += dot(p3, p3.zyx + 31.32); return fract((p3.x + p3.y) * p3.z); }
float vnoise(vec2 p) {
  vec2 i = floor(p), f = fract(p);
  f = f * f * (3.0 - 2.0 * f);
  return mix(mix(hash12(i), hash12(i + vec2(1, 0)), f.x), mix(hash12(i + vec2(0, 1)), hash12(i + vec2(1, 1)), f.x), f.y);
}
float fbm(vec2 p) { float v = 0.0, a = 0.5; for (int i = 0; i < 4; i++) { v += vnoise(p) * a; p *= 2.03; a *= 0.5; } return v; }

int matAt(ivec3 c) {
  if (any(lessThan(c, ivec3(0))) || any(greaterThanEqual(c, uSize))) return 0;
  return int(texelFetch(uWorld, c, 0).r);
}
uvec4 matInfo(int m) { return texelFetch(uMat, ivec2(m * 2, 0), 0); }
float matGlow(int m) { return float(texelFetch(uMat, ivec2(m * 2 + 1, 0), 0).r) / 255.0; }
bool solid(ivec3 c) {
  int m = matAt(c);
  if (m == 0) return false;
  int f = int(matInfo(m).a);
  return (f & (F_WATER | F_LAVA | F_GLASS)) == 0;
}

// клетка текстуры грани: face 0 — бок, 1 — верх, 2 — низ
vec4 atlasTexel(int m, int face, vec2 uv) {
  uvec4 mi = matInfo(m);
  int tile = int(face == 1 ? mi.g : face == 2 ? mi.b : mi.r);
  ivec2 t = ivec2(clamp(floor(uv * 16.0), 0.0, 15.0));
  return texelFetch(uAtlas, ivec2((tile % 16) * 16 + t.x, (tile / 16) * 16 + t.y), 0);
}
void faceUv(vec3 hp, vec3 n, out vec2 uv, out int face) {
  if (abs(n.y) > 0.5) { uv = fract(hp.xz); face = n.y > 0.0 ? 1 : 2; }
  else if (abs(n.x) > 0.5) { uv = vec2(fract(hp.z * sign(-n.x) ), 1.0 - fract(hp.y)); face = 0; }
  else { uv = vec2(fract(hp.x * sign(n.z)), 1.0 - fract(hp.y)); face = 0; }
}

struct Hit { bool ok; float t; ivec3 c; vec3 n; int m; };

bool boxRange(vec3 ro, vec3 rd, out float t0, out float t1) {
  vec3 inv = 1.0 / rd;
  vec3 a = (vec3(0.0) - ro) * inv, b = (vec3(uSize) - ro) * inv;
  vec3 lo = min(a, b), hi = max(a, b);
  t0 = max(max(lo.x, lo.y), lo.z);
  t1 = min(min(hi.x, hi.y), hi.z);
  return t1 > max(t0, 0.0);
}

// mode: 0 — обычный, 1 — тень (листва непрозрачна, вода/стекло пропускают), 2 — сквозь воду
Hit trace(vec3 ro, vec3 rd, int maxSteps, int mode) {
  Hit h; h.ok = false; h.m = 0; h.t = 1e9;
  rd = mix(rd, sign(rd) * 1e-5 + rd, step(abs(rd), vec3(1e-5)));
  float t0, t1;
  if (!boxRange(ro, rd, t0, t1)) return h;
  float t = max(t0, 0.0);
  vec3 p = ro + rd * (t + 1e-4);
  ivec3 c = clamp(ivec3(floor(p)), ivec3(0), uSize - 1);
  vec3 st = sign(rd);
  ivec3 is = ivec3(st);
  vec3 inv = 1.0 / rd;
  vec3 tMax = (vec3(c) + max(st, 0.0) - ro) * inv;
  vec3 tDelta = abs(inv);
  vec3 n = vec3(0.0);
  if (t0 > 0.0) { vec3 lo = min((vec3(0.0) - ro) * inv, (vec3(uSize) - ro) * inv); n = t0 == lo.x ? vec3(-st.x, 0, 0) : t0 == lo.y ? vec3(0, -st.y, 0) : vec3(0, 0, -st.z); }
  for (int i = 0; i < 640; i++) {
    if (i >= maxSteps) break;
    ivec3 bc = c >> 2;
    if (texelFetch(uBrick, bc, 0).r == 0u) {
      // пустой куб: сразу к его выходу
      vec3 bmin = vec3(bc * 4);
      vec3 te3 = (bmin + max(st, 0.0) * 4.0 - ro) * inv;
      float te;
      if (te3.x < te3.y && te3.x < te3.z) { te = te3.x; n = vec3(-st.x, 0, 0); }
      else if (te3.y < te3.z) { te = te3.y; n = vec3(0, -st.y, 0); }
      else { te = te3.z; n = vec3(0, 0, -st.z); }
      t = te;
      vec3 q = ro + rd * (t + 1e-3);
      c = ivec3(floor(q));
      if (n.x != 0.0) c.x = st.x > 0.0 ? bc.x * 4 + 4 : bc.x * 4 - 1;
      else if (n.y != 0.0) c.y = st.y > 0.0 ? bc.y * 4 + 4 : bc.y * 4 - 1;
      else c.z = st.z > 0.0 ? bc.z * 4 + 4 : bc.z * 4 - 1;
      if (any(lessThan(c, ivec3(0))) || any(greaterThanEqual(c, uSize))) break;
      tMax = (vec3(c) + max(st, 0.0) - ro) * inv;
      continue;
    }
    int m = matAt(c);
    if (m != 0) {
      int f = int(matInfo(m).a);
      bool skip = false;
      if (mode == 1 && (f & (F_WATER | F_GLASS)) != 0) skip = true;
      if (mode == 2 && (f & F_WATER) != 0) skip = true;
      if (!skip && (f & F_CUTOUT) != 0 && mode != 1) {
        vec2 uv; int face; vec3 hp = ro + rd * t;
        faceUv(hp, n, uv, face);
        if (atlasTexel(m, face, uv).a < 0.5) skip = true;
      }
      if (!skip) { h.ok = true; h.t = t; h.c = c; h.n = n; h.m = m; return h; }
    }
    if (tMax.x < tMax.y && tMax.x < tMax.z) { t = tMax.x; tMax.x += tDelta.x; c.x += is.x; n = vec3(-st.x, 0, 0); }
    else if (tMax.y < tMax.z) { t = tMax.y; tMax.y += tDelta.y; c.y += is.y; n = vec3(0, -st.y, 0); }
    else { t = tMax.z; tMax.z += tDelta.z; c.z += is.z; n = vec3(0, 0, -st.z); }
    if (any(lessThan(c, ivec3(0))) || any(greaterThanEqual(c, uSize))) break;
  }
  return h;
}

// мягкое затенение углов (как «плавное освещение» Minecraft)
float vertexAo(bool s1, bool s2, bool cr) { return (s1 && s2) ? 0.0 : 3.0 - float(s1) - float(s2) - float(cr); }
float blockAo(ivec3 c, vec3 n, vec3 hp) {
  ivec3 o = c + ivec3(n);
  ivec3 a, b; vec2 uv;
  if (abs(n.x) > 0.5) { a = ivec3(0, 1, 0); b = ivec3(0, 0, 1); uv = fract(hp.yz); }
  else if (abs(n.y) > 0.5) { a = ivec3(1, 0, 0); b = ivec3(0, 0, 1); uv = fract(hp.xz); }
  else { a = ivec3(1, 0, 0); b = ivec3(0, 1, 0); uv = fract(hp.xy); }
  bool ap = solid(o + a), an = solid(o - a), bp = solid(o + b), bn = solid(o - b);
  float v00 = vertexAo(an, bn, solid(o - a - b));
  float v10 = vertexAo(ap, bn, solid(o + a - b));
  float v01 = vertexAo(an, bp, solid(o - a + b));
  float v11 = vertexAo(ap, bp, solid(o + a + b));
  float v = mix(mix(v00, v10, uv.x), mix(v01, v11, uv.x), uv.y) / 3.0;
  return 0.35 + 0.65 * v;
}

vec3 sky(vec3 rd, vec3 ro) {
  float y = rd.y;
  vec3 c = y > 0.0 ? mix(uHorizon, uZenith, pow(clamp(y, 0.0, 1.0), 0.55)) : mix(uHorizon, uGround, clamp(-y * 3.0, 0.0, 1.0));
  float sd = max(dot(rd, uSunDir), 0.0);
  // диск, ореол, широкое свечение
  float disc = smoothstep(1.0 - uSunSize, 1.0 - uSunSize * 0.7, sd);
  c += uSunCol * (disc * (uMoon > 0.5 ? 1.6 : 12.0) + pow(sd, 40.0) * 0.35 + pow(sd, 8.0) * 0.07);
  if (uMoon > 0.5 && disc > 0.0) {
    vec2 q = floor((rd.xz - uSunDir.xz) * 900.0);
    c -= uSunCol * disc * 0.35 * step(0.7, hash12(q));
  }
  if (uStars > 0.0 && y > 0.0) {
    vec3 q = floor(rd * 420.0);
    float s = hash13(q);
    float tw = 0.6 + 0.4 * sin(uTime * (1.0 + 3.0 * hash13(q + 7.0)) + s * 40.0);
    c += vec3(0.85, 0.9, 1.0) * step(0.9975, s) * tw * uStars * smoothstep(0.0, 0.25, y) * 1.6;
  }
  if (uAurora > 0.0 && y > 0.02) {
    vec3 acc = vec3(0.0);
    for (int k = 0; k < 6; k++) {
      float hgt = 1.0 + float(k) * 0.18;
      vec2 p = rd.xz / (rd.y + 0.12) * hgt;
      float band = fbm(vec2(p.x * 0.6 + uTime * 0.03, p.y * 0.25 - uTime * 0.02 + float(k) * 0.3));
      float cur = smoothstep(0.42, 0.6, band) * (0.6 + 0.4 * sin(p.x * 3.0 + uTime * 0.4 + float(k)));
      float rays = 0.6 + 0.4 * vnoise(vec2(p.x * 22.0, uTime * 0.3));
      acc += mix(uAur1, uAur2, float(k) / 5.0) * cur * rays * (1.0 - float(k) / 7.0);
    }
    c += acc * uAurora * 0.32 * smoothstep(0.03, 0.25, y);
  }
  float tc = abs(y) > 0.01 ? (uCloudY - ro.y) / y : -1.0;
  if (uClouds > 0.0 && tc > 0.0) {
    float t = tc;
    vec2 p = ro.xz + rd.xz * t + vec2(uTime * 1.6, uTime * 0.4);
    vec2 cell = floor(p / 12.0);
    float d = vnoise(cell * 0.23) * 0.65 + hash12(cell) * 0.35;
    float cov = step(1.0 - uClouds, d);
    // кубические облака: торцы чуть темнее, край к солнцу светлее
    vec2 f = fract(p / 12.0);
    float edge = min(min(f.x, 1.0 - f.x), min(f.y, 1.0 - f.y));
    // снизу (море облаков) — верх облаков освещён солнцем
    vec3 cc = uCloudCol * (0.85 + 0.15 * step(0.08, edge)) * (y < 0.0 ? 1.15 : 1.0) + uSunCol * pow(max(dot(rd, uSunDir), 0.0), 6.0) * 0.6;
    float fade = exp(-t * 0.0018);
    c = mix(c, cc, cov * 0.88 * fade);
  }
  return c;
}

vec3 fogCol(vec3 rd) {
  return uFogCol + uSunCol * pow(max(dot(rd, uSunDir), 0.0), 10.0) * 0.22;
}
vec3 applyFog(vec3 col, float t, vec3 ro, vec3 rd, vec3 hp) {
  float hf = exp(-max(hp.y - uFogHeight, 0.0) * 0.06);
  float f = 1.0 - exp(-t * uFogDensity * (0.35 + 0.65 * hf));
  return mix(col, fogCol(rd), clamp(f, 0.0, 1.0));
}

float shadowAt(vec3 hp, vec3 n) {
  if (dot(n, uSunDir) <= 0.0) return 0.0;
  Hit s = trace(hp + n * 0.01, uSunDir, uShadowSteps, 1);
  return s.ok ? 0.0 : 1.0;
}

vec3 shade(Hit h, vec3 ro, vec3 rd, bool cheap) {
  vec3 hp = ro + rd * h.t;
  vec2 uv; int face;
  faceUv(hp, h.n, uv, face);
  uvec4 mi = matInfo(h.m);
  int f = int(mi.a);
  if ((f & F_LAVA) != 0) uv = fract(uv + vec2(uTime * 0.015, uTime * 0.01));
  vec4 tx = atlasTexel(h.m, face, uv);
  vec3 alb = pow(tx.rgb, vec3(2.2));
  float lit = (abs(tx.a - 200.0 / 255.0) < 0.01 || (f & F_LAVA) != 0) ? 1.0 : 0.0;
  float g = matGlow(h.m) * lit;
  vec3 hpo = hp + h.n * 0.002;
  float ao = cheap ? 0.85 : blockAo(h.c, h.n, hp);
  float sh = cheap ? max(dot(h.n, uSunDir), 0.0) : shadowAt(hpo, h.n);
  float ndl = max(dot(h.n, uSunDir), 0.0);
  vec3 amb = mix(uAmbDown, uAmbUp, h.n.y * 0.5 + 0.5);
  vec3 light = uSunCol * ndl * sh + amb * ao;
  for (int i = 0; i < 16; i++) {
    if (i >= uLightN) break;
    vec3 d = uLightPos[i].xyz - hpo;
    float d2 = dot(d, d);
    float att = uLightPos[i].w / (1.0 + d2 * 0.6);
    light += uLightCol[i].rgb * att * (0.35 + 0.65 * max(dot(h.n, normalize(d)), 0.0)) * ao;
  }
  // грани разной яркости, как в игре
  float faceK = face == 1 ? 1.0 : face == 2 ? 0.55 : (abs(h.n.x) > 0.5 ? 0.8 : 0.9);
  vec3 col = alb * light * faceK;
  col += alb * g * uGlow * ((f & F_LAVA) != 0 ? 3.2 : 2.6);
  return col;
}

void main() {
  vec2 p = (gl_FragCoord.xy / uRes) * 2.0 - 1.0;
  p.x *= uRes.x / uRes.y;
  vec3 rd = normalize(uCamRot * vec3(p * uFov, 1.0));
  vec3 ro = uCamPos;
  Hit h = trace(ro, rd, uSteps, 0);
  vec3 col;
  float skyMask = 0.0;
  if (!h.ok) {
    col = sky(rd, ro);
    skyMask = pow(max(dot(rd, uSunDir), 0.0), 48.0) * 1.6;
  } else {
    int f = int(matInfo(h.m).a);
    vec3 hp = ro + rd * h.t;
    if ((f & F_WATER) != 0) {
      // вода: рябь, отражение, преломление и поглощение
      vec3 wn = h.n;
      if (h.n.y > 0.5) {
        vec2 q = hp.xz * 0.35;
        float e = 0.08;
        float w0 = fbm(q + uTime * 0.12) + fbm(q * 1.7 - uTime * 0.09) * 0.5;
        float wx = fbm(q + vec2(e, 0) + uTime * 0.12) + fbm((q + vec2(e, 0)) * 1.7 - uTime * 0.09) * 0.5;
        float wz = fbm(q + vec2(0, e) + uTime * 0.12) + fbm((q + vec2(0, e)) * 1.7 - uTime * 0.09) * 0.5;
        wn = normalize(vec3((w0 - wx) * 0.9, 1.0, (w0 - wz) * 0.9));
      }
      float fres = 0.03 + 0.97 * pow(1.0 - max(dot(-rd, wn), 0.0), 5.0);
      vec3 rr = reflect(rd, wn);
      vec3 refl;
      if (uReflect > 0) {
        Hit r = trace(hp + h.n * 0.02, rr, uSteps / 2, 2);
        refl = r.ok ? applyFog(shade(r, hp, rr, true), r.t, hp, rr, hp + rr * r.t) : sky(rr, hp);
      } else refl = sky(rr, hp);
      vec3 under = uWaterCol * 0.25;
      Hit b = trace(hp + rd * 0.02, refract(rd, wn, 0.75), uSteps / 3, 2);
      if (b.ok) {
        vec3 bc = shade(b, hp, rd, true);
        under = mix(uWaterCol * (uAmbUp * 0.6 + uSunCol * 0.15), bc, exp(-b.t * 0.32));
      }
      float sh = shadowAt(hp + vec3(0, 0.05, 0), vec3(0, 1, 0));
      col = mix(under, refl, fres) + uSunCol * pow(max(dot(rr, uSunDir), 0.0), 380.0) * 6.0 * sh;
      col = applyFog(col, h.t, ro, rd, hp);
    } else {
      col = applyFog(shade(h, ro, rd, false), h.t, ro, rd, hp);
    }
  }
  oColor = vec4(col, skyMask);
}`;

/** Яркое → половина разрешения (для свечения). */
export const BRIGHT_FS = /* glsl */ `#version 300 es
precision highp float;
in vec2 vUv;
out vec4 o;
uniform sampler2D uSrc;
uniform vec2 uTexel;
uniform float uThreshold;
void main() {
  vec3 c = vec3(0.0);
  for (int y = -1; y <= 1; y++) for (int x = -1; x <= 1; x++) c += texture(uSrc, vUv + vec2(x, y) * uTexel).rgb;
  c /= 9.0;
  float l = max(max(c.r, c.g), c.b);
  o = vec4(c * max(l - uThreshold, 0.0) / max(l, 1e-4), 1.0);
}`;

export const BLUR_FS = /* glsl */ `#version 300 es
precision highp float;
in vec2 vUv;
out vec4 o;
uniform sampler2D uSrc;
uniform vec2 uDir;
void main() {
  vec3 c = texture(uSrc, vUv).rgb * 0.2270270270;
  c += texture(uSrc, vUv + uDir * 1.3846153846).rgb * 0.3162162162;
  c += texture(uSrc, vUv - uDir * 1.3846153846).rgb * 0.3162162162;
  c += texture(uSrc, vUv + uDir * 3.2307692308).rgb * 0.0702702703;
  c += texture(uSrc, vUv - uDir * 3.2307692308).rgb * 0.0702702703;
  o = vec4(c, 1.0);
}`;

/** Итог: сцена + свечение + лучи от солнца + погода; ACES, цветокор, виньетка, зерно против полос. */
export const FINAL_FS = /* glsl */ `#version 300 es
precision highp float;
in vec2 vUv;
out vec4 o;
uniform sampler2D uScene;
uniform sampler2D uBloom;
uniform vec2 uSunUv;
uniform float uSunVis;
uniform vec3 uSunCol;
uniform float uRays;
uniform float uBloomK;
uniform float uExposure;
uniform vec3 uTint;
uniform float uTime;
uniform vec2 uRes;
uniform int uWeather;
uniform vec3 uWeatherCol;
uniform float uVignette;
uniform float uSat;
uniform float uContrast;
uniform vec3 uShadowTint;

float h12(vec2 p) { vec3 p3 = fract(vec3(p.xyx) * .1031); p3 += dot(p3, p3.yzx + 33.33); return fract((p3.x + p3.y) * p3.z); }

vec3 aces(vec3 x) { return clamp((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), 0.0, 1.0); }

// погода в экранном пространстве: несколько слоёв частиц разной глубины
vec3 weather(vec2 uv, vec3 c) {
  if (uWeather == 0) return c;
  vec2 asp = vec2(uRes.x / uRes.y, 1.0);
  for (int k = 0; k < 3; k++) {
    float z = 1.0 + float(k) * 0.8;
    vec2 q = uv * asp * 18.0 * z;
    vec2 v = uWeather == 1 ? vec2(0.25, -1.0) * 0.9 : uWeather == 2 ? vec2(0.1, 1.0) * 0.6 : uWeather == 3 ? vec2(0.3, 0.2) : vec2(-0.2, -6.0);
    q -= v * uTime * (1.4 / z) * (uWeather == 4 ? 4.0 : 1.0);
    q.x += sin(q.y * 0.7 + uTime * 0.8 + float(k)) * (uWeather == 4 ? 0.0 : 0.35);
    vec2 id = floor(q);
    vec2 f = fract(q) - 0.5;
    float r = h12(id + float(k) * 13.0);
    if (r < (uWeather == 3 ? 0.93 : 0.75)) continue;
    vec2 off = (vec2(h12(id + 3.1), h12(id + 7.7)) - 0.5) * 0.6;
    vec2 d = f - off;
    float s = (uWeather == 4) ? smoothstep(0.03, 0.0, abs(d.x)) * smoothstep(0.35, 0.0, abs(d.y)) : smoothstep(0.08 / z + 0.02, 0.0, length(d));
    float tw = uWeather == 3 ? max(0.0, sin(uTime * 2.0 + r * 60.0)) : 1.0;
    c += uWeatherCol * s * tw * (uWeather == 3 ? 1.6 : uWeather == 4 ? 0.35 : 0.8) / z;
  }
  return c;
}

void main() {
  vec3 c = texture(uScene, vUv).rgb;
  c += texture(uBloom, vUv).rgb * uBloomK;
  if (uRays > 0.0 && uSunVis > 0.0) {
    vec2 d = (uSunUv - vUv) / 40.0;
    vec2 p = vUv;
    float acc = 0.0, w = 1.0;
    float j = h12(gl_FragCoord.xy + uTime);
    p += d * j;
    for (int i = 0; i < 40; i++) {
      acc += texture(uScene, p).a * w;
      w *= 0.965;
      p += d;
    }
    c += uSunCol * acc / 40.0 * uRays * uSunVis;
  }
  c = weather(vUv, c);
  c = aces(c * uExposure);
  c = pow(c, vec3(1.0 / 2.2));
  float lum = dot(c, vec3(0.2126, 0.7152, 0.0722));
  c = mix(vec3(lum), c, uSat);
  c = mix(c, c * c * (3.0 - 2.0 * c), uContrast);
  // холодные тени, тёплые света (цветокор как в кино)
  c = mix(c * uShadowTint, c, smoothstep(0.0, 0.55, lum));
  c *= uTint;
  vec2 v = vUv - 0.5;
  c *= 1.0 - dot(v, v) * uVignette;
  c += (h12(gl_FragCoord.xy + fract(uTime) * 100.0) - 0.5) / 255.0;
  o = vec4(c, 1.0);
}`;
