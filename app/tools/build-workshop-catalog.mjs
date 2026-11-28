// Собирает каталог Мастерской для нового лаунчера из каталога старого (только чтение _reference)
// и списка движений мода Nexus (mod/docs/dances.json). Результат — src/lib/workshop/catalog.json.
// Запуск: node tools/build-workshop-catalog.mjs (один раз после правки источников; файл хранится в репозитории).
//
// Формат строки: [slot, id, name, rarity, sub, m, p, extra]
//   extra — необязательный объект: { k: 'dance'|'emote', price, src: 'shop'|'reward', how, streak, soon, duo, aura: {e,s,c,n,ring} }
import { writeFileSync, readFileSync, mkdirSync } from 'node:fs';
import { fileURLToPath, pathToFileURL } from 'node:url';
import path from 'node:path';

const here = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(here, '..', '..');
const ref = path.join(root, '_reference', 'source', 'test', 'vorda-platform', 'public', 'launcher', 'wardrobe-data.mjs');
const { items, streakRewards } = await import(pathToFileURL(ref).href);
// Движения — из каталога мода (там origin, sections, accents, shop); запасной — mod/docs/dances.json
const MOD_CAT = path.join(root, 'mod', 'src', 'main', 'resources', 'assets', 'vorda_nexus', 'dances', 'catalog.json');
let moves;
try {
  moves = JSON.parse(readFileSync(MOD_CAT, 'utf8')).moves;
} catch {
  moves = JSON.parse(readFileSync(path.join(root, 'mod', 'docs', 'dances.json'), 'utf8'));
}

// Сведения о движениях из мода: описание, реквизит, происхождение (real — по чужой хореографии, original — VORDA)
const moveInfo = new Map(moves.map((m) => [m.id, m]));
const moveExtra = (id) => {
  const m = moveInfo.get(id);
  if (!m) return {};
  const o = {};
  if (m.about) o.about = m.about;
  if (m.prop) o.prop = m.prop;
  if (m.origin === 'real' || m.origin === 'original') o.origin = m.origin;
  if (m.shop === false) o.noShop = true;
  // реальный танец без готового клипа (status needs-video) — «Скоро · ждёт ролика», не продаётся, пока не играется в игре
  if (m.status && m.status !== 'ready') o.soon = true;
  if (m.sections?.loop && m.accents?.length) o.pose = Math.min(0.95, m.accents[0] / (m.duration || m.sections.outro?.[1] || m.accents.at(-1) + 1));
  if (m.reference) o.ref = { title: m.reference.title ?? String(m.reference), author: m.reference.author, url: m.reference.url ?? (typeof m.reference === 'string' ? m.reference : undefined), year: m.reference.year };
  if (m.ref && typeof m.ref === 'object') o.ref = { title: m.ref.title, author: m.ref.author, url: m.ref.url, year: m.ref.year };
  if (typeof m.preview === 'number') o.pose = m.preview;
  if (m.duo) o.duo = true;
  return o;
};
const rows = [];
const seen = new Set();
for (const i of items) {
  const key = i.slot + ':' + i.id;
  if (seen.has(key)) continue;
  seen.add(key);
  const extra = {};
  if (i.kind) extra.k = i.kind;
  if (i.premium) extra.src = i.premium;
  if (i.premium === 'shop' && i.price) extra.price = i.price;
  if (i.how) extra.how = i.how;
  if (i.streak) extra.streak = i.streak;
  if (i.slot === 'aura' && i.x) extra.aura = { e: i.x.e, s: i.x.s, c: i.x.c, n: i.x.n, ...(i.x.ring ? { ring: true } : {}) };
  if (i.x?.small) extra.small = true;
  if (i.slot === 'emote') Object.assign(extra, moveExtra(i.id));
  if (Array.isArray(i.conflicts)) extra.conflicts = i.conflicts;
  if (i.family) extra.family = i.family;
  rows.push([i.slot, i.id, i.name, i.rarity, i.sub ?? '', i.m ?? '', i.p ?? '', ...(Object.keys(extra).length ? [extra] : [])]);
}
// Вещи из каталога мода, которых нет в старой Мастерской (партии Nexus 1.2.0+: полярная лестница, новые короны).
// Поля v2 (family, tier, conflicts, preview) — для витрины и правил совместимости.
const modItems = JSON.parse(readFileSync(path.join(root, 'mod', 'src', 'main', 'resources', 'assets', 'vorda_nexus', 'cosmetics', 'catalog.json'), 'utf8')).items;
for (const i of modItems) {
  const key = i.slot + ':' + i.id;
  const v2 = {};
  if (i.family) v2.family = i.family;
  if (i.tier) v2.tier = i.tier;
  if (Array.isArray(i.conflicts)) v2.conflicts = i.conflicts;
  if (i.preview?.yaw != null) v2.yaw = i.preview.yaw;
  if (i.back) v2.back = true;
  // награды и платные вещи, которых нет в старой Мастерской (питомцы Battle Pass «Зима», 27.11)
  if (i.source === 'reward' || i.source === 'shop') v2.src = i.source;
  if (i.how) v2.how = i.how;
  const row = rows.find((r) => r[0] + ':' + r[1] === key);
  if (row) { if (Object.keys(v2).length) row[7] = { ...(row[7] ?? {}), ...v2 }; continue; }
  if (i.slot === 'emote' || i.slot === 'skin' || seen.has(key)) continue;
  seen.add(key);
  rows.push([i.slot, i.id, i.name, i.rarity || 'common', i.sub ?? '', i.m ?? '', i.p ?? (i.slot === 'pet' ? i.id : ''), ...(Object.keys(v2).length ? [v2] : [])]);
}
// Новые движения мода (набор viral): на витрине сайта их ещё нет — платные помечены «Скоро», бесплатные доступны сразу.
for (const m of moves) {
  const key = 'emote:' + m.id;
  // без описательного названия не показываем (рабочие подписи реальных танцев содержат песни и артистов)
  if (seen.has(key) || !m.name) continue;
  seen.add(key);
  const extra = { k: m.kind === 'dance' ? 'dance' : 'emote', set: m.set };
  if (m.price > 0) Object.assign(extra, { src: 'shop', price: m.price, soon: true });
  Object.assign(extra, moveExtra(m.id));
  rows.push(['emote', m.id, m.name, m.rarity || 'common', m.kind === 'dance' ? 'party' : 'gesture', '', '', extra]);
}

// Фоны VORDA, которых не было в старой Мастерской (НОВЫЕ_ФОНЫ; сцены рисует app/src/lib/backgrounds). Встают сразу за остальными фонами.
const extraScenes = [
  ['scene', 'sunset-sea', 'Закат над морем', 'rare', 'day', 'sunset-sea', ''],
  ['scene', 'neon', 'Неоновый город', 'epic', 'night', 'neon', ''],
];
{
  const lastScene = rows.map((r) => r[0]).lastIndexOf('scene');
  const fresh = extraScenes.filter((r) => !seen.has('scene:' + r[1]));
  rows.splice(lastScene + 1, 0, ...fresh);
}

const out = { version: 1, built: new Date().toISOString().slice(0, 10), streak: streakRewards, rows };
const file = path.join(root, 'app', 'src', 'lib', 'workshop', 'catalog.json');
writeFileSync(file, JSON.stringify(out));
console.log(`catalog.json: ${rows.length} вещей, ${(JSON.stringify(out).length / 1024).toFixed(1)} КБ`);

// ---------- Клипы движений мода (Bedrock-анимации по костям игрока) → public/nexus/moves.json ----------
// Лаунчер проигрывает в превью те же ключи, что и игра: head, body/waist, руки, ноги, root. Грузится лениво.
const NEXUS = path.join(root, 'mod', 'src', 'main', 'resources', 'assets', 'vorda_nexus', 'dances');
const modCat = JSON.parse(readFileSync(path.join(NEXUS, 'catalog.json'), 'utf8'));
const BONES = ['root', 'waist', 'body', 'head', 'rightArm', 'leftArm', 'rightLeg', 'leftLeg'];
const round = (n) => Math.round(n * 100) / 100;
function track(v) {
  if (v == null) return null;
  if (Array.isArray(v) || typeof v === 'number') { const a = Array.isArray(v) ? v : [v, v, v]; return [[0, ...a.map(round), 'l']]; }
  return Object.entries(v)
    .map(([t, k]) => {
      const val = Array.isArray(k) ? k : k.post ?? k.pre ?? [0, 0, 0];
      const mode = Array.isArray(k) ? 'l' : k.easing ? k.easing : k.lerp_mode === 'catmullrom' ? 'c' : 'l';
      return [round(Number(t)), ...(Array.isArray(val) ? val : [val, val, val]).map((x) => round(Number(x) || 0)), mode];
    })
    .sort((a, b) => a[0] - b[0]);
}
const clips = {};
for (const f of modCat.files) {
  const anims = JSON.parse(readFileSync(path.join(NEXUS, f.split('/').pop()), 'utf8')).animations;
  for (const m of modCat.moves) {
    const a = anims[m.animation || `animation.vorda.${m.id}`];
    if (!a || clips[m.id]) continue;
    const b = {};
    for (const bn of BONES) {
      const x = a.bones?.[bn];
      if (!x) continue;
      const r = track(x.rotation), p = track(x.position);
      if (r || p) b[bn] = { ...(r ? { r } : {}), ...(p ? { p } : {}) };
    }
    clips[m.id] = { len: round(a.animation_length ?? m.duration ?? 2), loop: a.loop === true || a.loop === 'loop' || !!m.loop, ...(m.sections ? { sec: m.sections } : {}), ...(m.accents ? { acc: m.accents } : {}), b };
  }
}
const pub = path.join(root, 'app', 'public', 'nexus');
mkdirSync(pub, { recursive: true });
writeFileSync(path.join(pub, 'moves.json'), JSON.stringify(clips));
console.log(`nexus/moves.json: ${Object.keys(clips).length} клипов, ${(JSON.stringify(clips).length / 1024).toFixed(0)} КБ`);

// ---------- Воксельные модели вещей мода → public/nexus/models.json (та же геометрия, что в игре) ----------
const COS = path.join(root, 'mod', 'src', 'main', 'resources', 'assets', 'vorda_nexus', 'cosmetics');
writeFileSync(path.join(pub, 'models.json'), readFileSync(path.join(COS, 'models.json')));
console.log(`nexus/models.json: ${Object.keys(JSON.parse(readFileSync(path.join(COS, 'models.json'), 'utf8'))).length} моделей`);
