// Копирует ассеты VORDA из _reference в app/public и собирает компактный
// каталог для браузерного мока. Запуск: npm run assets
import fs from 'node:fs';
import path from 'node:path';

const root = path.resolve(import.meta.dirname, '..', '..');
const src = path.join(root, '_reference', 'source', 'test', 'vorda-launcher', 'public');
const out = path.join(root, 'app', 'public');
const cp = (from, to) => {
  fs.mkdirSync(path.dirname(to), { recursive: true });
  fs.copyFileSync(from, to);
};

// Шрифты (только woff2)
for (const f of ['onest-variable.woff2', 'unbounded-variable.woff2', 'monocraft.woff2'])
  cp(path.join(src, 'fonts', f), path.join(out, 'fonts', f));
for (const f of ['OFL.txt', 'ONEST-LICENSE.txt', 'UNBOUNDED-LICENSE.txt', 'MONOCRAFT-LICENSE.txt'])
  cp(path.join(src, 'fonts', f), path.join(out, 'fonts', f));

// Аватарки и бренд
for (const f of fs.readdirSync(path.join(src, 'avatars')))
  cp(path.join(src, 'avatars', f), path.join(out, 'avatars', f));
cp(path.join(root, '_reference', 'vorda', 'branding-archive', 'cube-2026-11', 'favicon.svg'), path.join(out, 'favicon.svg'));

// Скины 64×64 и плащи 64×32
for (const f of ['arcanist.png', 'explorer.png', 'sakura.png', 'cape-aurora.png', 'cape-sakura.png'])
  cp(path.join(src, 'launcher', 'wardrobe', 'skins', f), path.join(out, 'skins', f));

// Арт миров VORDA (800 px)
for (const f of ['aot-800.webp', 'epoch-800.webp', 'epoch-night-800.webp', 'naruto-modern-800.webp', 'naruto-world-800.webp', 'castle-background-800.webp', 'create-800.webp'])
  cp(path.join(src, 'assets', f), path.join(out, 'art', f.replace('-800', '')));

// Обложки: полные и превью
const covers = path.join(src, 'library', 'covers');
for (const f of fs.readdirSync(covers).filter((f) => /-[0-9a-f]{12}\.webp$/.test(f))) {
  const id = f.replace(/-[0-9a-f]{12}\.webp$/, '');
  cp(path.join(covers, f), path.join(out, 'covers', id + '.webp'));
  if (fs.existsSync(path.join(covers, 'thumb', f))) cp(path.join(covers, 'thumb', f), path.join(out, 'covers', 'thumb', id + '.webp'));
}

const firstSentence = (d, name) => {
  let t = d.startsWith(name + ':') ? d.slice(name.length + 1).trim() : d.trim();
  const m = t.match(/^.+?[.!?](\s|$)/);
  return (m ? m[0] : t).trim().slice(0, 220);
};

// Компактный каталог для мока (в реальном приложении каталог парсит Rust)
const cat = JSON.parse(fs.readFileSync(path.join(src, 'library', 'catalog.json'), 'utf8'));
const local = new Set(fs.readdirSync(path.join(out, 'covers', 'thumb')).map((f) => f.replace('.webp', '')));
const packs = cat.packs.map((p) => ({
  id: p.id,
  name: p.name,
  description: firstSentence(p.description || '', p.name),
  genres: p.genres || [],
  versions: (p.versions || []).slice(0, 4),
  loaders: p.loaders || [],
  author: p.author || '',
  cover: local.has(p.id) ? `/covers/thumb/${p.id}.webp` : p.imageOriginal || null,
  downloads: p.compat?.downloads ?? null,
  updated: p.compat?.updated ?? null,
  modCount: p.modCount ?? null,
  ru: !!(p.localization || p.translation || p.distribution === 'vorda'),
  installable: !!(p.packUrl || p.downloadUrl),
  featured: !!p.featured,
  order: p.order ?? 9999,
}));
fs.mkdirSync(path.join(out, 'mock'), { recursive: true });
fs.writeFileSync(path.join(out, 'mock', 'catalog.json'), JSON.stringify(packs));
console.log('Готово:', packs.length, 'сборок, локальных обложек', local.size);
