// @ts-nocheck — тест читает исходники через node:fs; типов node в app нет (svelte-check), vitest их не требует.
// Регрессионные тесты безопасности: каталог Modrinth/CurseForge, рендер чужого текста, CSP, ключ CurseForge, FPS-бустер.
import { describe, expect, it } from 'vitest';
import { existsSync, readFileSync, readdirSync, statSync } from 'node:fs';
import { join, relative } from 'node:path';
import { fileURLToPath } from 'node:url';

const APP = fileURLToPath(new URL('../..', import.meta.url));
const ROOT = join(APP, '..');
const read = (rel: string) => readFileSync(join(ROOT, rel), 'utf8');

function* walk(dir: string, exts: RegExp): Generator<string> {
  if (!existsSync(dir)) return;
  for (const name of readdirSync(dir)) {
    if (name === 'node_modules') continue;
    const p = join(dir, name);
    const s = statSync(p);
    if (s.isDirectory()) yield* walk(p, exts);
    else if (exts.test(name) && s.size < 8 * 1024 * 1024) yield p;
  }
}
const uiFiles = () => [...walk(join(APP, 'src'), /\.(svelte|ts)$/)].filter((f) => !/\.test\.ts$/.test(f));

describe('R2: рендер чужого текста в лаунчере — без HTML', () => {
  it('{@html} только в Icon.svelte (статичный словарь), innerHTML/outerHTML/insertAdjacentHTML/DOMParser нет', () => {
    const html: string[] = [];
    const dom: string[] = [];
    for (const f of uiFiles()) {
      const text = readFileSync(f, 'utf8');
      if (text.includes('{@html')) html.push(relative(APP, f).replace(/\\/g, '/'));
      if (/\.(innerHTML|outerHTML)\s*=|insertAdjacentHTML|new DOMParser|srcdoc=/.test(text)) dom.push(relative(APP, f));
    }
    expect(html).toEqual(['src/lib/icons/Icon.svelte']);
    expect(dom).toEqual([]);
    expect(read('app/src/lib/icons/Icon.svelte')).toMatch(/\{@html ICONS\[name\]\}/);
  }, 30_000); // обход всех исходников и dist — под общей нагрузкой vitest дольше 5 с

  it('описание проекта каталога — простой текст из ядра (plain_text), ссылки — только https', () => {
    const core = read('app/src-tauri/src/content_catalog.rs');
    expect(core).toMatch(/fn plain_text\(/);
    expect(core).toMatch(/fn https\(/);
    const view = read('app/src/lib/content/ProjectView.svelte');
    expect(view).not.toMatch(/href=\{/); // ссылки — кнопки через open_url → open_external (белый список ядра)
  });
});

describe('R2: CSP и окно', () => {
  const conf = JSON.parse(read('app/src-tauri/tauri.conf.json'));
  const csp: string = conf.app.security.csp;
  const dir = (name: string) => (csp.split(';').map((s) => s.trim()).find((s) => s.startsWith(name + ' ')) ?? '').split(/\s+/).slice(1);

  it('script-src только self, без eval/inline; объекты, фреймы, base и формы запрещены; withGlobalTauri выключен', () => {
    expect(dir('script-src')).toEqual(["'self'"]);
    expect(csp).not.toMatch(/unsafe-eval|wasm-unsafe-eval/);
    expect(dir('object-src')).toEqual(["'none'"]);
    expect(dir('frame-src')).toEqual(["'none'"]);
    expect(dir('base-uri')).toEqual(["'none'"]);
    expect(dir('form-action')).toEqual(["'none'"]);
    expect(dir('connect-src')).toEqual(["'self'", 'ipc:', 'http://ipc.localhost']);
    expect(conf.app.withGlobalTauri).toBe(false);
  });

  it('картинки — только с известных хостов (нет https: целиком и *)', () => {
    const img = dir('img-src');
    expect(img).not.toContain('https:');
    expect(img).not.toContain('*');
    expect(img).toEqual([
      "'self'", 'data:', 'blob:', 'https://playvorda.ru', 'https://*.playvorda.ru', 'https://media.forgecdn.net',
      'https://cdn.modrinth.com', 'https://crafatar.com', 'https://mc-heads.net', 'https://textures.minecraft.net',
      'https://ely.by', 'https://*.ely.by',
    ]);
  });
});

describe('R2: ключ CurseForge — только в отладочной сборке', () => {
  it('dev_key() в release возвращает None, ключ читается во время работы (не option_env!/env!)', () => {
    const core = read('app/src-tauri/src/content_catalog.rs');
    const fn = core.slice(core.indexOf('fn dev_key()'), core.indexOf('fn dev_key()') + 600);
    expect(fn).toMatch(/if !cfg!\(debug_assertions\) \{\s*return None;/);
    expect(core).not.toMatch(/(option_env|env)!\(\s*"VORDA_CF_KEY"/);
  });

  it('в интерфейсе, собранном dist и коде ядра нет ключа ($2a$…)', () => {
    const hits: string[] = [];
    for (const dir of ['app/src', 'app/dist', 'app/src-tauri/src']) {
      for (const f of walk(join(ROOT, dir), /\.(svelte|ts|js|mjs|json|html|rs|txt)$/)) {
        if (/\$2a\$\d\d\$[./A-Za-z0-9]{20,}/.test(readFileSync(f, 'latin1'))) hits.push(relative(ROOT, f));
      }
    }
    expect(hits).toEqual([]);
  }, 30_000); // обход всех исходников и dist — под общей нагрузкой vitest дольше 5 с
});

describe('R2: каталог и бустер — найденное', () => {
  // R2-C9: Svelte 5 в release бросает each_key_duplicate; Modrinth часто даёт одинаковые source_url и wiki_url.
  it('R2-C9: страница проекта не падает на повторяющихся ссылках/галерее/зависимостях (ядро убирает повторы или ключ с индексом)', () => {
    const core = read('app/src-tauri/src/content_catalog.rs');
    const view = read('app/src/lib/content/ProjectView.svelte');
    const coreDedupes = /unique_by\(&mut links/.test(core) && /unique_by\(&mut gallery/.test(core) && /unique_by\(&mut dependencies/.test(core);
    const uiSafe = !/\{#each p\.links as l \(l\.url\)\}/.test(view) && !/as g, i \(g\.url\)\}/.test(view) && !/as d \(d\.key\)\}/.test(view);
    expect(coreDedupes || uiSafe).toBe(true);
  });

  // R2-C10: рецепты бустера (sha512 модов) в release не попадают — бустер пуст; копировать файлом рядом с exe нельзя
  // (папка C:\VORDA доступна на запись всем пользователям, R2-C13) — только include_str! в бинарник.
  it('R2-C10: список модов бустера встроен в бинарник (include_str!), а не читается из resources рядом с exe', () => {
    const tools = read('app/src-tauri/src/packtools.rs');
    expect(tools).toMatch(/include_str!\("[./]*packs\/optimization-recipes\.json"\)/);
  });

  // R2-C11: загрузка модов бустера без Expect: непроверенный файл переименовывается в слой до сверки sha512, размер до 4 ГиБ.
  it('R2-C11: бустер качает с Expect (size/sha1) во временную папку и переносит в слой только после sha512', () => {
    const boost = read('app/src-tauri/src/boost.rs');
    expect(boost).not.toMatch(/crate::net::download\(&pin\.url, &path, &crate::net::Expect::default\(\)/);
  });
});
