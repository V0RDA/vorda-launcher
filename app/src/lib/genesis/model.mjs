// VORDA Genesis — модели существ из кубов и анимации ключевыми кадрами (docs/genesis/style.md §5). Своё, в духе
// Bedrock/Blockbench: кости с опорной точкой, кубы, повороты в градусах. ИИ выбирает шаблон тела, цвета и особенности,
// а этот модуль разворачивает их в явную геометрию — она и хранится в проекте, её рисуют превью лаунчера и мод
// (mod/genesis: GenesisModel + GenesisAnimator читают ту же геометрию). Пределы: ≤ 64 куба, ≤ 40 костей.
// Копия — app/src/lib/genesis/model.mjs (тест сверяет). Правка — здесь, затем `node app/tools/sync-genesis.mjs`.
//
// Система координат: единица — 1/16 блока, y вверх от земли, лицо смотрит в +z. Поворот кости — вокруг её pivot,
// порядок Z·Y·X (как в Blockbench). Поворот из анимации прибавляется к собственному повороту кости (rot). Анимация: { len (с), loop, bones: { кость: { rot: [[t, x, y, z]…], pos: [[t, x, y, z]…] } } }.

export const MODEL_LIMITS = Object.freeze({ cubes: 64, bones: 40, size: 64, keys: 24, anims: 10, len: 8 });
export const TEMPLATES = Object.freeze(['biped', 'stalker', 'golem', 'humanoid', 'quadruped', 'arachnid', 'flyer', 'wraith', 'slime', 'serpent', 'drake']);
export const FEATURES = Object.freeze(['horns', 'antlers', 'crown', 'hood', 'mask', 'glow_eyes', 'extra_eyes', 'tail', 'spikes', 'wings', 'long_arms', 'tentacles', 'plates', 'beard', 'cape', 'staff']);
export const ANIM_NAMES = Object.freeze(['idle', 'walk', 'attack', 'hurt', 'death', 'spawn', 'roar', 'slam', 'talk', 'cast']);

const clampColor = (c, d) => (/^#[0-9a-f]{6}$/i.test(String(c || '')) ? String(c).toLowerCase() : d);
function shadeHex(hex, k) {
  const n = parseInt(hex.slice(1), 16), f = (v) => Math.max(0, Math.min(255, Math.round(v * k)));
  return '#' + [f((n >> 16) & 255), f((n >> 8) & 255), f(n & 255)].map((v) => v.toString(16).padStart(2, '0')).join('');
}

class Builder {
  constructor(colors) {
    this.bones = [];
    this.c = colors;
  }
  bone(name, parent, pivot) {
    const b = { name, parent, pivot: pivot.map((v) => +v.toFixed(2)), cubes: [] };
    this.bones.push(b);
    return {
      cube: (from, size, color = 'primary', extra = {}) => {
        b.cubes.push({ from: from.map((v) => +v.toFixed(2)), size: size.map((v) => +Math.max(0.5, v).toFixed(2)), color: this.col(color), ...extra });
        return b;
      },
      rot: (r) => { b.rot = r; return b; },
    };
  }
  col(c) {
    if (c.startsWith('#')) return c;
    const [name, k] = c.split(':');
    const base = this.c[name] || this.c.primary;
    return k ? shadeHex(base, Number(k)) : base;
  }
}

// ---------- шаблоны тел ----------
function headFeatures(B, head, hp, f, eyesY, eyeZ, eyeX = 2, eyeSize = 1) {
  const [hx, hy, hz, hw, hh, hd] = hp; // from + size головы
  if (f.has('glow_eyes') || f.has('extra_eyes')) {
    for (const s of [-1, 1]) head.cube([hx + hw / 2 + s * eyeX - (s < 0 ? eyeSize : 0), eyesY, eyeZ], [eyeSize, eyeSize, 0.6], 'eyes', { glow: true });
    if (f.has('extra_eyes')) for (const s of [-1, 1]) head.cube([hx + hw / 2 + s * (eyeX + 1.5) - (s < 0 ? 1 : 0), eyesY + 1.5, eyeZ], [1, 1, 0.6], 'eyes', { glow: true });
  }
  if (f.has('horns')) for (const s of [-1, 1]) {
    const h = B.bone('horn_' + (s < 0 ? 'l' : 'r'), 'head', [hx + hw / 2 + s * (hw / 2 - 1), hy + hh, hz + hd / 2]);
    h.cube([hx + hw / 2 + s * (hw / 2 - 1) - 1, hy + hh, hz + hd / 2 - 1], [2, 3, 2], 'accent');
    h.cube([hx + hw / 2 + s * (hw / 2 + 0.5) - 0.5, hy + hh + 3, hz + hd / 2 - 0.5], [1, 3, 1], 'accent:1.25');
  }
  if (f.has('antlers')) for (const s of [-1, 1]) {
    head.cube([hx + hw / 2 + s * 2 - 0.5, hy + hh, hz + hd / 2], [1, 5, 1], 'accent');
    head.cube([hx + hw / 2 + s * 4 - (s < 0 ? 2 : 0), hy + hh + 3, hz + hd / 2], [2, 1, 1], 'accent');
  }
  if (f.has('crown')) {
    head.cube([hx - 0.5, hy + hh, hz - 0.5], [hw + 1, 1.5, hd + 1], 'accent', { glow: false });
    for (const s of [-1, 0, 1]) head.cube([hx + hw / 2 + s * (hw / 3) - 0.5, hy + hh + 1.5, hz + hd / 2 - 0.5], [1, 2, 1], 'accent:1.3');
  }
  if (f.has('hood')) head.cube([hx - 1, hy - 0.5, hz - 1.5], [hw + 2, hh + 1.5, hd + 1], 'secondary:0.7', { inflate: 0 });
  if (f.has('mask')) head.cube([hx + 1, hy + 1, hz + hd], [hw - 2, hh - 3, 0.6], 'accent:1.1');
  if (f.has('beard')) head.cube([hx + 1.5, hy - 3, hz + hd - 1], [hw - 3, 4, 1.5], 'secondary:1.15');
}

function biped(B, f, o = {}) {
  const legH = o.legH ?? 12, legW = o.legW ?? 4, bodyW = o.bodyW ?? 8, bodyH = o.bodyH ?? 12, bodyD = o.bodyD ?? 4, armW = o.armW ?? 4, armH = o.armH ?? (f.has('long_arms') ? 18 : 12), head = o.head ?? 8;
  const root = B.bone('root', null, [0, 0, 0]);
  void root;
  const body = B.bone('body', 'root', [0, legH, 0]);
  body.cube([-bodyW / 2, legH, -bodyD / 2], [bodyW, bodyH, bodyD], 'primary');
  if (f.has('plates')) body.cube([-bodyW / 2 - 0.5, legH + bodyH - 5, -bodyD / 2 - 0.5], [bodyW + 1, 4, bodyD + 1], 'accent:0.9');
  if (f.has('spikes')) for (let i = 0; i < 3; i++) body.cube([-0.5, legH + 3 + i * 3.5, -bodyD / 2 - 2], [1, 2, 2], 'accent');
  if (f.has('cape')) { const cape = B.bone('cape', 'body', [0, legH + bodyH, -bodyD / 2]); cape.cube([-bodyW / 2, legH + bodyH - (bodyH + legH - 2), -bodyD / 2 - 1], [bodyW, bodyH + legH - 2, 1], 'secondary:0.8'); }
  if (o.robe) body.cube([-bodyW / 2 - 0.5, legH - 8, -bodyD / 2 - 0.5], [bodyW + 1, 9, bodyD + 1], 'secondary');
  const hd = B.bone('head', 'body', [0, legH + bodyH, 0]);
  const hp = [-head / 2, legH + bodyH, -head / 2, head, o.headH ?? head, head];
  hd.cube(hp.slice(0, 3), hp.slice(3), 'secondary:1.05');
  if (o.nose) hd.cube([-1, legH + bodyH + 1, head / 2], [2, 3, 2], 'secondary:0.95');
  headFeatures(B, hd, hp, f, legH + bodyH + (o.headH ?? head) * 0.55, head / 2, 2, 1);
  for (const s of [-1, 1]) {
    const side = s < 0 ? 'l' : 'r';
    const arm = B.bone('arm_' + side, 'body', [s * (bodyW / 2 + armW / 2), legH + bodyH - 2, 0]);
    arm.cube([s * (bodyW / 2 + armW / 2) - armW / 2, legH + bodyH - armH, -armW / 2], [armW, armH, armW], 'primary:0.9');
    if (f.has('long_arms')) arm.cube([s * (bodyW / 2 + armW / 2) - armW / 2 - 0.5, legH + bodyH - armH - 2, -0.5], [1, 2, 1], 'accent');
    if (f.has('staff') && s > 0) arm.cube([s * (bodyW / 2 + armW / 2) - 0.5, legH + bodyH - armH - 6, armW / 2], [1, 22, 1], '#6b4a2e');
    const leg = B.bone('leg_' + side, 'root', [s * (legW / 2), legH, 0]);
    leg.cube([s * (legW / 2) - legW / 2, 0, -legW / 2], [legW, legH, legW], 'secondary:0.85');
  }
  if (f.has('tail')) { const t = B.bone('tail', 'body', [0, legH + 2, -bodyD / 2]); t.cube([-1, legH, -bodyD / 2 - 8], [2, 2, 8], 'primary:0.85'); }
  if (f.has('wings')) wings(B, 'body', [0, legH + bodyH - 2, -bodyD / 2], 14);
  return { height: legH + bodyH + (o.headH ?? head), width: bodyW + armW * 2 };
}

function wings(B, parent, at, span) {
  for (const s of [-1, 1]) {
    const w = B.bone('wing_' + (s < 0 ? 'l' : 'r'), parent, [at[0] + s * 2, at[1], at[2]]);
    w.cube([s < 0 ? at[0] - 2 - span : at[0] + 2, at[1] - 1, at[2] - 6], [span, 1, 8], 'secondary:0.8');
    w.cube([s < 0 ? at[0] - 2 - span : at[0] + 2 + span - 2, at[1], at[2] - 1], [2, 2, 2], 'accent');
  }
}

function quadruped(B, f, o = {}) {
  const legH = o.legH ?? 10, bw = o.bodyW ?? 10, bh = o.bodyH ?? 8, bl = o.bodyL ?? 16, head = o.head ?? 8;
  B.bone('root', null, [0, 0, 0]);
  const body = B.bone('body', 'root', [0, legH + bh / 2, 0]);
  body.cube([-bw / 2, legH, -bl / 2], [bw, bh, bl], 'primary');
  body.cube([-bw / 2 + 1, legH - 0.5, -bl / 2 + 2], [bw - 2, 1, bl - 4], 'secondary');
  if (f.has('spikes') || f.has('plates')) for (let i = 0; i < 4; i++) body.cube([-0.5, legH + bh, -bl / 2 + 2 + i * 3.5], [1, 2 + (i % 2), 2], 'accent');
  const neckZ = bl / 2;
  const hd = B.bone('head', 'body', [0, legH + bh - 1, neckZ]);
  const hp = [-head / 2, legH + bh - 3, neckZ - 1, head, head - 1, head];
  hd.cube(hp.slice(0, 3), hp.slice(3), 'primary:1.05');
  hd.cube([-head / 4 - 0.5, legH + bh - 3, neckZ + head - 1], [head / 2 + 1, 3, 4], 'secondary');
  headFeatures(B, hd, hp, f, legH + bh + 1, neckZ + head - 1, 2.5, 1);
  for (const [n, sx, sz] of [['fl', -1, 1], ['fr', 1, 1], ['bl', -1, -1], ['br', 1, -1]]) {
    const leg = B.bone('leg_' + n, 'body', [sx * (bw / 2 - 2), legH, sz * (bl / 2 - 3)]);
    leg.cube([sx * (bw / 2 - 2) - 2, 0, sz * (bl / 2 - 3) - 2], [4, legH, 4], 'primary:0.85');
  }
  if (f.has('tail') || o.tail !== false) { const t = B.bone('tail', 'body', [0, legH + bh - 1, -bl / 2]); t.cube([-1, legH + bh - 3, -bl / 2 - (o.tailL ?? 8)], [2, 2, o.tailL ?? 8], 'primary:0.9'); }
  if (f.has('wings')) wings(B, 'body', [0, legH + bh, 0], 16);
  return { height: legH + bh + head, width: bw };
}

function arachnid(B, f) {
  B.bone('root', null, [0, 0, 0]);
  const body = B.bone('body', 'root', [0, 7, 0]);
  body.cube([-4, 4, -3], [8, 6, 8], 'primary');
  body.cube([-6, 5, -15], [12, 9, 12], 'primary:0.9');
  if (f.has('spikes')) for (let i = 0; i < 3; i++) body.cube([-0.5 - 3 + i * 3, 14, -10], [1, 2, 1], 'accent');
  const hd = B.bone('head', 'body', [0, 7, 5]);
  const hp = [-3.5, 4.5, 5, 7, 6, 6];
  hd.cube(hp.slice(0, 3), hp.slice(3), 'secondary');
  f.add('glow_eyes');
  headFeatures(B, hd, hp, f, 8, 11, 1.5, 1);
  hd.cube([-2, 3.5, 10], [1, 2, 1], 'accent'); hd.cube([1, 3.5, 10], [1, 2, 1], 'accent');
  for (let i = 0; i < 4; i++) for (const s of [-1, 1]) {
    const z = 3 - i * 2.5;
    const leg = B.bone('leg_' + i + (s < 0 ? 'l' : 'r'), 'body', [s * 4, 8, z]);
    leg.cube([s < 0 ? -4 - 14 : 4, 7.5, z - 1], [14, 1.6, 1.6], 'secondary:0.8');
    leg.rot([0, (i - 1.5) * -14 * s, s * 32]);
  }
  return { height: 14, width: 30 };
}

function flyer(B, f) {
  B.bone('root', null, [0, 0, 0]);
  const body = B.bone('body', 'root', [0, 16, 0]);
  body.cube([-3, 13, -5], [6, 6, 10], 'primary');
  const hd = B.bone('head', 'body', [0, 16, 5]);
  const hp = [-3, 14, 5, 6, 5, 6];
  hd.cube(hp.slice(0, 3), hp.slice(3), 'primary:1.05');
  hd.cube([-1, 14, 11], [2, 2, 2], 'accent');
  f.add('glow_eyes');
  headFeatures(B, hd, hp, f, 16.5, 11, 1.5, 1);
  wings(B, 'body', [0, 18, 0], 16);
  const t = B.bone('tail', 'body', [0, 15, -5]); t.cube([-1, 14, -14], [2, 2, 9], 'primary:0.85'); t.cube([-2, 14, -16], [4, 1, 3], 'accent');
  for (const s of [-1, 1]) { const leg = B.bone('leg_' + (s < 0 ? 'l' : 'r'), 'body', [s * 2, 13, 0]); leg.cube([s * 2 - 0.5, 9, -0.5], [1, 4, 1], 'secondary'); }
  return { height: 20, width: 36, floats: true };
}

function wraith(B, f) {
  B.bone('root', null, [0, 0, 0]);
  const body = B.bone('body', 'root', [0, 14, 0]);
  body.cube([-4, 12, -3], [8, 11, 6], 'primary');
  body.cube([-3, 7, -2.5], [6, 5, 5], 'primary:0.8');
  const rags = B.bone('rags', 'body', [0, 7, 0]);
  rags.cube([-2.5, 2, -2], [5, 5, 4], 'primary:0.6');
  rags.cube([-3.5, 0, -1], [1, 6, 1], 'primary:0.5'); rags.cube([2.5, 1, 0], [1, 5, 1], 'primary:0.5');
  const hd = B.bone('head', 'body', [0, 23, 0]);
  const hp = [-4, 23, -4, 8, 9, 8];
  hd.cube(hp.slice(0, 3), hp.slice(3), 'secondary:0.5');
  hd.cube([-3, 24, 3.5], [6, 6, 0.6], '#050507');
  f.add('glow_eyes');
  headFeatures(B, hd, hp, f, 27, 4.2, 1.5, 1);
  for (const s of [-1, 1]) {
    const arm = B.bone('arm_' + (s < 0 ? 'l' : 'r'), 'body', [s * 5.5, 22, 0]);
    arm.cube([s * 5.5 - 1.5, 8, -1.5], [3, 14, 3], 'primary:0.85');
    arm.cube([s * 5.5 - 1, 5, -0.5], [0.8, 3, 0.8], 'accent'); arm.cube([s * 5.5 + 0.2, 5, -0.5], [0.8, 3, 0.8], 'accent');
  }
  if (f.has('tentacles')) for (let i = 0; i < 3; i++) { const t = B.bone('tent_' + i, 'rags', [-2 + i * 2, 2, 0]); t.cube([-2.5 + i * 2, -6, -0.5], [1, 8, 1], 'secondary'); }
  return { height: 32, width: 14, floats: true };
}

function slime(B, f) {
  B.bone('root', null, [0, 0, 0]);
  const body = B.bone('body', 'root', [0, 0, 0]);
  body.cube([-8, 0, -8], [16, 16, 16], 'primary', { translucent: true });
  body.cube([-4, 3, -4], [8, 8, 8], 'secondary');
  f.add('glow_eyes');
  const hd = B.bone('head', 'body', [0, 8, 0]);
  headFeatures(B, hd, [-8, 0, -8, 16, 16, 16], f, 10, 8.1, 3, 2);
  hd.cube([-2, 5, 8], [4, 1, 0.6], '#140a0a');
  return { height: 16, width: 16 };
}

function serpent(B, f) {
  B.bone('root', null, [0, 0, 0]);
  const hd = B.bone('head', 'root', [0, 4, 10]);
  const hp = [-4, 0, 8, 8, 6, 10];
  hd.cube(hp.slice(0, 3), hp.slice(3), 'primary:1.05');
  hd.cube([-3, -0.5, 17], [6, 2, 1], 'accent');
  f.add('glow_eyes');
  headFeatures(B, hd, hp, f, 4, 18, 2.5, 1);
  let parent = 'head';
  for (let i = 0; i < 6; i++) {
    const z = 8 - i * 6, w = 7 - i * 0.8;
    const seg = B.bone('seg_' + i, parent, [0, 3, z]);
    seg.cube([-w / 2, 0.5 + i * 0.25, z - 6], [w, w * 0.8, 6], i % 2 ? 'primary' : 'secondary');
    if (f.has('spikes')) seg.cube([-0.5, 0.5 + w * 0.8, z - 4], [1, 2, 2], 'accent');
    parent = 'seg_' + i;
  }
  return { height: 8, width: 8 };
}

function drake(B, f) {
  // дракон: мощный корпус, шея вверх-вперёд, голова с пастью и рогами, большие крылья, хвост из трёх сегментов
  B.bone('root', null, [0, 0, 0]);
  const body = B.bone('body', 'root', [0, 20, 0]);
  body.cube([-8, 13, -12], [16, 12, 24], 'primary');
  body.cube([-6, 12, -10], [12, 1, 20], 'secondary');
  for (let i = 0; i < 4; i++) body.cube([-0.5, 25, -9 + i * 6], [1, 3, 3], 'accent');
  const neck = B.bone('neck', 'body', [0, 22, 11]);
  neck.cube([-3.5, 20, 10], [7, 7, 12], 'primary:1.05');
  neck.rot([-32, 0, 0]);
  const hd = B.bone('head', 'neck', [0, 23, 21]);
  const hp = [-5, 21, 20, 10, 8, 10];
  hd.cube(hp.slice(0, 3), hp.slice(3), 'primary:1.1');
  hd.cube([-3.5, 21, 30], [7, 4, 7], 'primary:1.05');
  hd.cube([-3, 18.5, 22], [6, 2.5, 13], 'secondary');
  hd.cube([-2.5, 24.5, 35.5], [1, 1, 1], 'accent'); hd.cube([1.5, 24.5, 35.5], [1, 1, 1], 'accent');
  f.add('glow_eyes');
  headFeatures(B, hd, hp, f, 26, 30.2, 4, 1.2);
  for (const s of [-1, 1]) {
    const w = B.bone('wing_' + (s < 0 ? 'l' : 'r'), 'body', [s * 7, 25, 2]);
    w.cube([s < 0 ? -7 - 26 : 7, 24, 1], [26, 2, 2], 'accent:0.8');
    w.cube([s < 0 ? -7 - 26 : 7, 24.5, -13], [26, 0.8, 14], 'secondary:0.85');
    w.cube([s < 0 ? -7 - 18 : 7 + 16, 24.5, -18], [2, 0.8, 6], 'secondary:0.75');
  }
  for (const [n, sx, sz] of [['fl', -1, 1], ['fr', 1, 1], ['bl', -1, -1], ['br', 1, -1]]) {
    const leg = B.bone('leg_' + n, 'body', [sx * 6, 14, sz * 8]);
    leg.cube([sx * 6 - 2.5, 0, sz * 8 - 2.5], [5, 14, 5], 'primary:0.85');
    leg.cube([sx * 6 - 3, 0, sz * 8 + 1], [6, 2, 3], 'accent');
  }
  let parent = 'body';
  for (let i = 0; i < 3; i++) {
    const z = -12 - i * 10, w = 6 - i * 1.6;
    const seg = B.bone('seg_' + i, parent, [0, 20 - i, z]);
    seg.cube([-w / 2, 18 - i * 1.2, z - 10], [w, w, 10], i === 2 ? 'primary:0.9' : 'primary');
    if (i === 2) seg.cube([-3, 18 - i * 1.2, z - 13], [6, 1, 4], 'accent');
    parent = 'seg_' + i;
  }
  return { height: 40, width: 60 };
}

const BUILD = {
  biped: (B, f) => biped(B, f),
  humanoid: (B, f) => biped(B, f, { robe: true, nose: true, headH: 9 }),
  stalker: (B, f) => { f.add('glow_eyes'); return biped(B, f, { legH: 18, legW: 2.5, bodyW: 6, bodyH: 14, bodyD: 3, armW: 2.5, armH: 22, head: 6, headH: 10 }); },
  golem: (B, f) => biped(B, f, { legH: 11, legW: 6, bodyW: 18, bodyH: 15, bodyD: 10, armW: 6, armH: 24, head: 8 }),
  quadruped: (B, f) => quadruped(B, f),
  arachnid,
  flyer,
  wraith,
  slime,
  serpent,
  drake,
};

/** Разворачивает описание существа в явную геометрию и набор анимаций. */
export function buildCreature(spec = {}) {
  const template = TEMPLATES.includes(spec.template) ? spec.template : 'biped';
  const colors = {
    primary: clampColor(spec.colors?.primary, '#5a6b4a'),
    secondary: clampColor(spec.colors?.secondary, '#3d3a36'),
    accent: clampColor(spec.colors?.accent, '#f2a36c'),
    eyes: clampColor(spec.colors?.eyes, '#ff3b3b'),
  };
  const f = new Set((spec.features || []).filter((x) => FEATURES.includes(x)));
  const B = new Builder(colors);
  const info = BUILD[template](B, f);
  // пределы: лишние кубы и кости отрезаются (сначала — украшения в конце списка)
  let cubes = 0;
  for (const b of B.bones) { b.cubes = b.cubes.filter(() => ++cubes <= MODEL_LIMITS.cubes); }
  const bones = B.bones.slice(0, MODEL_LIMITS.bones);
  const geometry = { template, bones, height: info.height, width: info.width, floats: !!info.floats };
  return { geometry, animations: animate(template, geometry, spec.boss) };
}

// ---------- анимации ----------
const has = (g, n) => g.bones.some((b) => b.name === n);
const steps = (len, n, fn) => Array.from({ length: n + 1 }, (_, i) => { const t = (len * i) / n; return [+t.toFixed(3), ...fn(i / n, t).map((v) => +v.toFixed(2))]; });
const sin = (p, k = 1, ph = 0) => Math.sin((p * k + ph) * Math.PI * 2);

function animate(template, g, boss) {
  const A = {};
  const legs = g.bones.filter((b) => b.name.startsWith('leg_')).map((b) => b.name);
  const arms = g.bones.filter((b) => b.name.startsWith('arm_')).map((b) => b.name);
  const wingsB = g.bones.filter((b) => b.name.startsWith('wing_')).map((b) => b.name);
  const segs = g.bones.filter((b) => b.name.startsWith('seg_')).map((b) => b.name);
  const quad = template === 'quadruped' || template === 'drake';
  const floats = g.floats;

  // idle — дыхание, покачивание головы; летающие — взмахи и парение
  A.idle = { len: 2.4, loop: true, bones: {} };
  if (has(g, 'body')) A.idle.bones.body = { pos: steps(2.4, 8, (p) => [0, (floats ? 1.2 : 0.25) * sin(p), 0]) };
  if (has(g, 'head')) A.idle.bones.head = { rot: steps(2.4, 8, (p) => [2.5 * sin(p, 1, 0.25), 4 * sin(p, 0.5), 0]) };
  arms.forEach((n, i) => (A.idle.bones[n] = { rot: steps(2.4, 8, (p) => [3 * sin(p, 1, 0.1), 0, (i ? 1 : -1) * (3 + 2 * sin(p))]) }));
  wingsB.forEach((n, i) => (A.idle.bones[n] = { rot: steps(2.4, 8, (p) => [0, 0, (i ? -1 : 1) * (10 + 18 * sin(p, 2))]) }));
  if (has(g, 'tail')) A.idle.bones.tail = { rot: steps(2.4, 8, (p) => [-8, 12 * sin(p), 0]) };
  if (has(g, 'rags')) A.idle.bones.rags = { rot: steps(2.4, 8, (p) => [6 * sin(p, 1, 0.3), 0, 5 * sin(p)]) };
  if (has(g, 'cape')) A.idle.bones.cape = { rot: steps(2.4, 8, (p) => [8 + 4 * sin(p), 0, 0]) };
  segs.forEach((n, i) => (A.idle.bones[n] = { rot: steps(2.4, 8, (p) => [0, 8 * sin(p, 1, i * 0.12), 0]) }));
  if (template === 'slime') A.idle.bones.body = { pos: steps(2.4, 8, (p) => [0, Math.max(0, 2 * sin(p, 2)), 0]) };

  // walk — шаг: ноги и руки в противофазе, у четвероногих — диагональные пары, у паука — через одну
  const W = 1.0;
  A.walk = { len: W, loop: true, bones: {} };
  legs.forEach((n, i) => {
    let ph = i % 2 ? 0.5 : 0;
    if (quad) ph = n.endsWith('fl') || n.endsWith('br') ? 0 : 0.5;
    if (template === 'arachnid') {
      ph = (Number(n[4]) + (n.endsWith('l') ? 0 : 1)) % 2 ? 0.5 : 0;
      const s = n.endsWith('l') ? -1 : 1;
      A.walk.bones[n] = { rot: steps(W, 8, (p) => [0, 16 * sin(p, 1, ph), s * 12 * Math.max(0, sin(p, 1, ph + 0.25))]) };
    } else A.walk.bones[n] = { rot: steps(W, 8, (p) => [32 * sin(p, 1, ph), 0, 0]) };
  });
  arms.forEach((n, i) => (A.walk.bones[n] = { rot: steps(W, 8, (p) => [(template === 'stalker' ? -10 : 0) + 26 * sin(p, 1, i ? 0 : 0.5), 0, (i ? 1 : -1) * 4]) }));
  if (has(g, 'body')) A.walk.bones.body = { pos: steps(W, 8, (p) => [0, floats ? 1.2 * sin(p) : 0.6 * Math.abs(sin(p)), 0]), rot: steps(W, 8, (p) => [template === 'stalker' ? 8 : 0, 3 * sin(p), 0]) };
  if (has(g, 'head')) A.walk.bones.head = { rot: steps(W, 8, (p) => [3 * sin(p, 2), -3 * sin(p), 0]) };
  wingsB.forEach((n, i) => (A.walk.bones[n] = { rot: steps(W, 8, (p) => [0, 0, (i ? -1 : 1) * (5 + 38 * sin(p, 2))]) }));
  if (has(g, 'tail')) A.walk.bones.tail = { rot: steps(W, 8, (p) => [-5, 18 * sin(p), 0]) };
  segs.forEach((n, i) => (A.walk.bones[n] = { rot: steps(W, 8, (p) => [0, 22 * sin(p, 1, i * 0.16), 0]) }));
  if (template === 'slime') A.walk.bones.body = { pos: steps(W, 8, (p) => [0, 6 * Math.max(0, sin(p)), 0]) };

  // attack — замах 0,3–0,6 с (style.md)
  const AT = 0.6;
  A.attack = { len: AT, loop: false, bones: {} };
  if (arms.length) arms.forEach((n) => (A.attack.bones[n] = { rot: [[0, 0, 0, 0], [0.25, -120, 0, 0], [0.38, 25, 0, 0], [0.6, 0, 0, 0]] }));
  else if (has(g, 'head')) A.attack.bones.head = { rot: [[0, 0, 0, 0], [0.2, -25, 0, 0], [0.35, 18, 0, 0], [0.6, 0, 0, 0]], pos: [[0, 0, 0, 0], [0.35, 0, 0, 3], [0.6, 0, 0, 0]] };
  if (has(g, 'body')) A.attack.bones.body = { rot: [[0, 0, 0, 0], [0.25, -6, 0, 0], [0.38, 10, 0, 0], [0.6, 0, 0, 0]] };
  if (template === 'arachnid') for (const n of ['leg_0l', 'leg_0r']) { const s = n.endsWith('l') ? -1 : 1; A.attack.bones[n] = { rot: [[0, 0, 0, 0], [0.25, -40, 0, -s * 24], [0.4, 10, 0, 0], [0.6, 0, 0, 0]] }; }

  A.hurt = { len: 0.3, loop: false, bones: { body: { rot: [[0, 0, 0, 0], [0.08, -12, 0, 4], [0.3, 0, 0, 0]] } } };
  A.death = { len: 1.2, loop: false, bones: { root: { rot: [[0, 0, 0, 0], [0.25, 0, 0, 10], [1.0, 0, 0, 90], [1.2, 0, 0, 90]], pos: [[0, 0, 0, 0], [1.2, 0, -2, 0]] } } };
  A.spawn = { len: 2.0, loop: false, bones: { root: { pos: [[0, 0, -Math.min(40, g.height + 4), 0], [1.6, 0, 1, 0], [2.0, 0, 0, 0]] } } };
  if (has(g, 'head')) A.spawn.bones.head = { rot: [[0, 30, 0, 0], [1.4, 25, 0, 0], [1.8, -20, 0, 0], [2.0, 0, 0, 0]] };

  // NPC: разговор и колдовство
  if (template === 'humanoid' || template === 'biped') {
    A.talk = { len: 1.6, loop: true, bones: { head: { rot: steps(1.6, 8, (p) => [4 * sin(p, 2), 6 * sin(p), 0]) } } };
    if (arms[1]) A.talk.bones[arms[1]] = { rot: steps(1.6, 8, (p) => [-35 + 12 * sin(p, 1), 0, 8]) };
  }
  if (arms.length) A.cast = { len: 1.2, loop: false, bones: Object.fromEntries(arms.map((n, i) => [n, { rot: [[0, 0, 0, 0], [0.4, -150, 0, (i ? 1 : -1) * 20], [0.9, -150, 0, (i ? 1 : -1) * 20], [1.2, 0, 0, 0]] }])) };

  // босс: рёв и удар
  if (boss) {
    A.roar = { len: 1.6, loop: false, bones: { body: { rot: [[0, 0, 0, 0], [0.4, -14, 0, 0], [1.3, -14, 0, 0], [1.6, 0, 0, 0]] } } };
    if (has(g, 'head')) A.roar.bones.head = { rot: [[0, 0, 0, 0], [0.4, -38, 0, 0], [0.6, -34, 6, 0], [0.8, -38, -6, 0], [1.0, -34, 6, 0], [1.3, -38, 0, 0], [1.6, 0, 0, 0]] };
    arms.forEach((n, i) => (A.roar.bones[n] = { rot: [[0, 0, 0, 0], [0.4, -30, 0, (i ? 1 : -1) * 70], [1.3, -30, 0, (i ? 1 : -1) * 70], [1.6, 0, 0, 0]] }));
    wingsB.forEach((n, i) => (A.roar.bones[n] = { rot: [[0, 0, 0, 0], [0.4, 0, 0, (i ? -1 : 1) * 60], [1.3, 0, 0, (i ? -1 : 1) * 60], [1.6, 0, 0, 0]] }));
    A.slam = { len: 1.0, loop: false, bones: { body: { rot: [[0, 0, 0, 0], [0.45, -12, 0, 0], [0.6, 22, 0, 0], [1.0, 0, 0, 0]] } } };
    arms.forEach((n) => (A.slam.bones[n] = { rot: [[0, 0, 0, 0], [0.45, -165, 0, 0], [0.6, -10, 0, 0], [1.0, 0, 0, 0]] }));
    if (!arms.length && has(g, 'head')) A.slam.bones.head = { rot: [[0, 0, 0, 0], [0.45, -40, 0, 0], [0.6, 30, 0, 0], [1.0, 0, 0, 0]] };
  }
  return A;
}

// ---------- воспроизведение ----------
const smooth = (t) => t * t * (3 - 2 * t);
function sample(keys, t) {
  if (!keys?.length) return null;
  if (t <= keys[0][0]) return keys[0].slice(1);
  for (let i = 1; i < keys.length; i++) {
    const a = keys[i - 1], b = keys[i];
    if (t <= b[0]) { const k = smooth((t - a[0]) / Math.max(1e-6, b[0] - a[0])); return [a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k, a[3] + (b[3] - a[3]) * k]; }
  }
  return keys[keys.length - 1].slice(1);
}
/** Поза в момент t (с): { кость: { rot: [x,y,z], pos: [x,y,z] } }. Зацикленная анимация берётся по модулю длины. */
export function poseAt(anim, t) {
  const out = {};
  if (!anim) return out;
  const tt = anim.loop ? ((t % anim.len) + anim.len) % anim.len : Math.min(t, anim.len);
  for (const [name, ch] of Object.entries(anim.bones || {})) out[name] = { rot: sample(ch.rot, tt) || [0, 0, 0], pos: sample(ch.pos, tt) || [0, 0, 0] };
  return out;
}
/** Сколько кубов в геометрии (для пределов и превью). */
export const cubeCount = (geometry) => (geometry?.bones || []).reduce((n, b) => n + (b.cubes?.length || 0), 0);
