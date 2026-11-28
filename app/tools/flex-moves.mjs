// Клипы гибкого рига Nexus (1.3+, 15 костей + пальцы) для манекена Мастерской — полные, не сложенные в 6 частей.
// Источник — mod/src/main/resources/assets/vorda_nexus/dances/vorda_flex.animation.json (FlexAuthor), секции
// «вход / цикл / концовка» — mod/docs/flex-folded.json. Ключи плотные (8 на долю): лишние, которые линейная
// интерполяция восстанавливает точнее 0,4°, выкидываются — файл в 4–5 раз меньше, движение то же.
// Запуск: node tools/flex-moves.mjs → public/nexus/flex-moves.json
import fs from 'node:fs';

const root = new URL('../../', import.meta.url);
const anim = JSON.parse(fs.readFileSync(new URL('mod/src/main/resources/assets/vorda_nexus/dances/vorda_flex.animation.json', root), 'utf8')).animations;
const meta = new Map(JSON.parse(fs.readFileSync(new URL('mod/docs/flex-folded.json', root), 'utf8')).map((m) => [m.id, m]));

const BONES = new Set([
  'root', 'body', 'head', 'rightArm', 'leftArm', 'rightLeg', 'leftLeg',
  'belly', 'rightForearm', 'leftForearm', 'rightHand', 'leftHand', 'rightShin', 'leftShin', 'rightFoot', 'leftFoot',
  'rightFingers', 'rightThumb', 'leftFingers', 'leftThumb',
]);
const r2 = (n) => Math.round(n * 100) / 100;

function keys(ch) {
  return Object.entries(ch)
    .map(([t, v]) => {
      const val = Array.isArray(v) ? v : (v.post ?? v.pre);
      return [r2(Number(t)), r2(val[0]), r2(val[1]), r2(val[2]), 'l'];
    })
    .sort((a, b) => a[0] - b[0]);
}

/** Прореживание: ключ лишний, если линейная интерполяция соседей даёт его точнее tol. */
export function thin(ks, tol) {
  if (ks.length <= 2) return ks;
  const out = [ks[0]];
  let a = 0;
  for (let i = 1; i < ks.length - 1; i++) {
    // проверить, что все ключи между a и i+1 восстанавливаются линейно
    const b = i + 1;
    let ok = true;
    for (let j = a + 1; j < b && ok; j++) {
      const u = (ks[j][0] - ks[a][0]) / (ks[b][0] - ks[a][0] || 1);
      for (let k = 1; k <= 3; k++) if (Math.abs(ks[a][k] + (ks[b][k] - ks[a][k]) * u - ks[j][k]) > tol) ok = false;
    }
    if (!ok) {
      out.push(ks[i]);
      a = i;
    }
  }
  out.push(ks[ks.length - 1]);
  // дорожка без движения — один ключ
  if (out.length === 2 && out[0].slice(1, 4).join() === out[1].slice(1, 4).join()) return [out[0]];
  return out;
}

const out = {};
for (const [name, a] of Object.entries(anim)) {
  const id = name.replace(/^animation\.vorda_flex\./, '');
  const m = meta.get(id);
  const b = {};
  for (const [bone, tr] of Object.entries(a.bones ?? {})) {
    if (!BONES.has(bone)) continue;
    const t = {};
    if (tr.rotation) {
      const r = thin(keys(tr.rotation), 0.4);
      if (r.length > 1 || r[0].slice(1, 4).some((v) => v !== 0) || bone.endsWith('Fingers') || bone.endsWith('Thumb')) t.r = r;
    }
    if (tr.position) {
      const p = thin(keys(tr.position), 0.03);
      if (p.length > 1 || p[0].slice(1, 4).some((v) => v !== 0)) t.p = p;
    }
    if (t.r || t.p) b[bone] = t;
  }
  out[id] = { len: r2(a.animation_length ?? (m?.durationMs ?? 0) / 1000), loop: !!(a.loop ?? m?.loop), flex: true, ...(m?.sections ? { sec: m.sections } : {}), b };
}
fs.writeFileSync(new URL('../public/nexus/flex-moves.json', import.meta.url), JSON.stringify(out));
console.log(`гибких клипов: ${Object.keys(out).length} — ${Object.keys(out).join(', ')}`);
