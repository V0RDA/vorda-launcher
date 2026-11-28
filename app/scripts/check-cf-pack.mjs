// Проверка сборки CurseForge «соберётся ли полностью» — без скачивания архива и без запуска игры (аудит 26.11).
// Повторяет логику ядра (`install.rs::plan_curseforge`): файл с CurseForge → тот же файл (SHA-1) на Modrinth →
// тот же мод на Modrinth (слаг/название + тот же автор) → «скачать вручную». Затем сверяет обязательные
// зависимости файлов (поле `required` у /api/cf/files) с составом сборки.
//   node app/scripts/check-cf-pack.mjs 490660            (DeceasedCraft)
//   node app/scripts/check-cf-pack.mjs 490660 8448903    (конкретный файл сборки)
import { inflateRawSync } from 'node:zlib';

const SITE = 'https://playvorda.ru/api/';
const MR = 'https://api.modrinth.com/v2/';
const UA = { 'User-Agent': 'vorda-launcher-audit/1.0' };
const [projectId, fileArg] = process.argv.slice(2);
if (!/^\d+$/.test(projectId ?? '')) {
  console.error('Использование: node check-cf-pack.mjs <projectId CurseForge> [fileId]');
  process.exit(2);
}
const json = async (url, init) => {
  const r = await fetch(url, { ...init, headers: { ...UA, ...(init?.headers ?? {}) } });
  if (!r.ok) throw new Error(`${r.status} ${url}`);
  return r.json();
};
// edge.forgecdn.net на запрос с Range отвечает 404 (найдено в этом аудите) — читаем с mediafilez.
const cdn = (u) => u.replace('://edge.forgecdn.net/', '://mediafilez.forgecdn.net/');
const range = async (url, from, to) => {
  const r = await fetch(url, { headers: { ...UA, Range: `bytes=${from}-${to}` } });
  if (r.status !== 206) throw new Error(`Range ${r.status} ${url}`);
  return Buffer.from(await r.arrayBuffer());
};

/** Один файл из zip по сети: хвост (EOCD) → центральный каталог → локальный заголовок → данные. */
async function zipEntry(url, size, wanted) {
  const tail = await range(url, Math.max(0, size - 65_557), size - 1);
  const eocd = tail.lastIndexOf(Buffer.from([0x50, 0x4b, 0x05, 0x06]));
  if (eocd < 0) throw new Error('нет конца zip');
  const cdSize = tail.readUInt32LE(eocd + 12);
  const cdOffset = tail.readUInt32LE(eocd + 16);
  const cd = await range(url, cdOffset, cdOffset + cdSize - 1);
  for (let p = 0; p + 46 <= cd.length && cd.readUInt32LE(p) === 0x02014b50; ) {
    const method = cd.readUInt16LE(p + 10);
    const csize = cd.readUInt32LE(p + 20);
    const nameLen = cd.readUInt16LE(p + 28);
    const extraLen = cd.readUInt16LE(p + 30);
    const commentLen = cd.readUInt16LE(p + 32);
    const local = cd.readUInt32LE(p + 42);
    const name = cd.toString('utf8', p + 46, p + 46 + nameLen);
    if (name === wanted) {
      const head = await range(url, local, local + 29);
      const start = local + 30 + head.readUInt16LE(26) + head.readUInt16LE(28);
      const data = await range(url, start, start + csize - 1);
      return method === 8 ? inflateRawSync(data) : data;
    }
    p += 46 + nameLen + extraLen + commentLen;
  }
  throw new Error(`${wanted} не найден в архиве`);
}

const chunks = (list, n) => Array.from({ length: Math.ceil(list.length / n) }, (_, i) => list.slice(i * n, i * n + n));
const same = (s) => String(s ?? '').toLowerCase().replace(/[^a-z0-9]/g, '');

const { mod, files: packFiles } = await json(`${SITE}cf/mod/${projectId}`);
const packFile = fileArg ? (await json(`${SITE}cf/files?ids=${fileArg}`)).files[0] : packFiles.find((f) => f.id === mod.latest?.[0]?.fileId) ?? packFiles[0];
console.log(`Сборка: ${mod.name} — ${packFile.fileName} (${(packFile.size / 1048576).toFixed(0)} МБ, архив не скачиваем)`);
const manifest = JSON.parse((await zipEntry(cdn(packFile.downloadUrl), packFile.size, 'manifest.json')).toString('utf8').replace(/^﻿/, ''));
const minecraft = manifest.minecraft.version;
const loaderSpec = (manifest.minecraft.modLoaders.find((l) => l.primary) ?? manifest.minecraft.modLoaders[0])?.id ?? '';
const loader = loaderSpec.split('-')[0];
const entries = manifest.files.filter((f) => f.required !== false);
console.log(`Minecraft ${minecraft}, ${loaderSpec}, файлов в манифесте: ${entries.length}`);

const info = new Map();
for (const part of chunks(entries.map((e) => e.fileID), 200)) for (const f of (await json(`${SITE}cf/files?ids=${part.join(',')}`)).files ?? []) info.set(f.id, f);
const projects = new Map();
for (const part of chunks([...new Set(entries.map((e) => e.projectID))], 200)) for (const m of (await json(`${SITE}cf/mods?ids=${part.join(',')}`)).mods ?? []) projects.set(m.id, m);

// Закрытые файлы — по SHA-1 на Modrinth
const closed = [...info.values()].filter((f) => !f.downloadUrl && /^[0-9a-f]{40}$/i.test(f.sha1 ?? ''));
const twins = closed.length ? await json(`${MR}version_files`, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ hashes: closed.map((f) => f.sha1.toLowerCase()), algorithm: 'sha1' }) }) : {};

/** Тот же мод на Modrinth: слаг или название совпали и автор — среди авторов CurseForge (как `twin_hit` в ядре). */
async function byProject(p) {
  const folder = p.classId === 12 ? 'resourcepack' : p.classId === 6552 ? 'shader' : 'mod';
  const facets = encodeURIComponent(JSON.stringify([[`project_type:${folder}`], [`versions:${minecraft}`], ...(folder === 'mod' ? [[`categories:${loader}`]] : [])]));
  const hits = (await json(`${MR}search?query=${encodeURIComponent(p.slug ?? p.name)}&facets=${facets}&limit=10`)).hits ?? [];
  const authors = new Set((p.authors ?? []).map(same));
  const hit = hits.find((h) => (same(h.slug) === same(p.slug) || same(h.title) === same(p.name)) && authors.has(same(h.author)));
  return hit ? hit.slug : null;
}

let direct = 0, bySha = 0, byName = 0;
const blocked = [];
const present = new Set();
for (const e of entries) {
  const f = info.get(e.fileID);
  const p = projects.get(e.projectID);
  present.add(e.projectID);
  if (f?.downloadUrl) direct++;
  else if (f && twins[f.sha1?.toLowerCase()]) bySha++;
  else if (p && (await byProject(p))) byName++;
  else blocked.push(`${p?.name ?? "файл " + e.fileID} [${p ? ({ 6: "мод", 12: "ресурспак", 6552: "шейдер", 17: "мир" })[p.classId] ?? "класс " + p.classId : "нет описания"}${f ? "" : ", CF не отдал файл"}]`);
}
// Обязательные зависимости файлов, которых нет в манифесте
const missing = new Map();
for (const e of entries) for (const dep of info.get(e.fileID)?.required ?? []) {
  const id = typeof dep === 'object' ? dep.modId ?? dep.projectId : dep;
  if (id && !present.has(Number(id))) missing.set(Number(id), (missing.get(Number(id)) ?? []).concat(projects.get(e.projectID)?.name ?? e.projectID));
}
const missingNames = missing.size ? new Map(((await json(`${SITE}cf/mods?ids=${[...missing.keys()].join(',')}`)).mods ?? []).map((m) => [m.id, m.name])) : new Map();

console.log(`\nС CurseForge напрямую: ${direct}`);
console.log(`Закрыт автором, тот же файл (SHA-1) с Modrinth: ${bySha}`);
console.log(`Закрыт автором, тот же мод того же автора с Modrinth: ${byName}`);
console.log(`Скачать вручную (лаунчер покажет окно): ${blocked.length}${blocked.length ? ' — ' + blocked.join(', ') : ''}`);
console.log(`Обязательных зависимостей вне манифеста: ${missing.size}`);
for (const [id, by] of missing) console.log(`  - ${missingNames.get(id) ?? id} (нужен: ${[...new Set(by)].slice(0, 4).join(', ')})`);
console.log(blocked.length === 0 && missing.size === 0 ? '\nИТОГ: сборка ставится полностью, без ручных шагов.' : '\nИТОГ: есть пропуски — см. выше.');
