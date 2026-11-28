// Клипы движений Мастерской, у которых нет клипа в public/nexus/moves.json: мод VORDA Nexus выгружает их
// из самой игры (mod/tools/dances/ExportClips.java → mod/docs/workshop-moves.animation.json, Bedrock 1.8.0).
// Здесь — перевод в формат лаунчера (lib/workshop/clip.ts: {len, loop, b: {bone: {r, p}}}) по id витрины.
// Запуск: node tools/workshop-moves.mjs → public/nexus/workshop-moves.json
import fs from 'node:fs';

const root = new URL('../../', import.meta.url);
const anim = JSON.parse(fs.readFileSync(new URL('mod/docs/workshop-moves.animation.json', root), 'utf8')).animations;
const meta = JSON.parse(fs.readFileSync(new URL('mod/docs/workshop-moves.json', root), 'utf8'));
// эталоны на гибком риге (Nexus 1.3), сложенные в 6 частей — ровно то, что видит игрок без гибкой отрисовки; важнее основного файла
const flexAnim = JSON.parse(fs.readFileSync(new URL('mod/docs/flex-folded.animation.json', root), 'utf8')).animations;
const flexMeta = new Map(JSON.parse(fs.readFileSync(new URL('mod/docs/flex-folded.json', root), 'utf8')).map((m) => [m.id, m]));
const catalog = JSON.parse(fs.readFileSync(new URL('../src/lib/workshop/catalog.json', import.meta.url), 'utf8'));
const have = JSON.parse(fs.readFileSync(new URL('../public/nexus/moves.json', import.meta.url), 'utf8'));

const norm = (s) => s.toLowerCase().replace(/[^a-z0-9]/g, '');
const byNorm = new Map(meta.map((m) => [norm(m.id), m]));
const BONES = new Set(['root', 'waist', 'body', 'head', 'rightArm', 'leftArm', 'rightLeg', 'leftLeg']);
const r2 = (n) => Math.round(n * 100) / 100;

/** Канал Bedrock {"t": [x,y,z] | {post:[…], lerp_mode}} → ключи [t, x, y, z, режим] по времени */
function keys(ch) {
  return Object.entries(ch)
    .map(([t, v]) => {
      const val = Array.isArray(v) ? v : (v.post ?? v.pre);
      const mode = !Array.isArray(v) && v.lerp_mode === 'catmullrom' ? 'c' : 'l';
      return [r2(Number(t)), r2(val[0]), r2(val[1]), r2(val[2]), mode];
    })
    .sort((a, b) => a[0] - b[0]);
}

const out = {};
const skipped = [];
for (const row of catalog.rows.filter((r) => r[0] === 'emote')) {
  const id = row[1];
  const fm = flexMeta.get(id);
  if (have[id] && !fm) continue;
  const m = fm ?? byNorm.get(norm(id));
  const a = fm ? flexAnim[`animation.vorda.${id}`] : m && anim[`animation.vorda.${m.id}`];
  if (!a) {
    skipped.push(id);
    continue;
  }
  const b = {};
  for (const [bone, tr] of Object.entries(a.bones ?? {})) {
    if (!BONES.has(bone)) continue;
    b[bone] = {};
    if (tr.rotation) b[bone].r = keys(tr.rotation);
    if (tr.position) b[bone].p = keys(tr.position);
  }
  out[id] = { len: r2(a.animation_length ?? m.durationMs / 1000), loop: !!(a.loop ?? m.loop), ...(m.sections ? { sec: m.sections } : {}), ...(have[id]?.acc ? { acc: have[id].acc } : {}), b };
}
fs.writeFileSync(new URL('../public/nexus/workshop-moves.json', import.meta.url), JSON.stringify(out));
console.log(`клипов: ${Object.keys(out).length}; без клипа в моде: ${skipped.join(', ') || 'нет'}`);
