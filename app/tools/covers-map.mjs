// packs/covers.json (сессия «Сборки») → src/lib/logic/cover-overrides.ts: обложки для карточек каталога без картинки.
// reuse-twin — обложка карточки той же сборки; use-official — официальная иконка (CurseForge logo/thumb или Modrinth icon)
// с автором и ссылкой на страницу (показывать только на карточке этой сборки); curseforgeReview — не подставляем
// (возможно, другая сборка того же автора); generate (в т.ч. millidaOwn) — интерфейс рисует обложку сам (GenCover).
// Запуск: node tools/covers-map.mjs
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const here = path.dirname(fileURLToPath(import.meta.url));
const src = path.join(here, '..', '..', 'packs', 'covers.json');
const out = path.join(here, '..', 'src', 'lib', 'logic', 'cover-overrides.ts');
const c = JSON.parse(fs.readFileSync(src, 'utf8'));
const map = {};
let skipped = 0;
for (const i of c.items) {
  if (i.curseforgeReview) {
    skipped++;
    continue;
  }
  if (i.action === 'reuse-twin' && i.twin?.image) map[i.id] = { cover: i.twin.image };
  else if (i.action === 'use-official') {
    const cf = i.curseforge;
    if (cf && (cf.thumb || cf.logo)) map[i.id] = { icon: cf.thumb || cf.logo, page: cf.page, author: (cf.authors ?? [i.author]).filter(Boolean).join(', ') || undefined, source: 'CurseForge' };
    else if (i.official?.icon) map[i.id] = { icon: i.official.icon, page: i.official.page, author: i.official.author ?? i.author ?? undefined, source: 'Modrinth' };
  }
}
fs.writeFileSync(
  out,
  `// Сгенерировано tools/covers-map.mjs из packs/covers.json (${c.updatedAt ?? c.generatedAt}). Не править руками.\n` +
    `export interface CoverOverride {\n  cover?: string;\n  icon?: string;\n  page?: string;\n  author?: string;\n  source?: 'CurseForge' | 'Modrinth';\n}\n` +
    `export const COVER_OVERRIDES: Record<string, CoverOverride> = ${JSON.stringify(map, null, 2)};\n`,
);
console.log('covers:', Object.keys(map).length, 'на проверке (пропущены):', skipped);
