// Студия: quests — ресурсы для предпросмотра «Как в игре», только из папки сборки (через studio_quests_icons):
// тема FTB всех слоёв, шрифт Minecraft со всеми ссылками, строки FTB Quests, текстуры (+ .mcmeta) и иконки предметов.
// Ничего не вшито в лаунчер и никуда не уходит. Чего нет — остаётся null, экран рисует это нейтрально.
import { iconOf, wantIcons } from '../api';
import { McFont, type Provider, expandProviders, fontTextures } from './font';
import type { Tex } from './raster';
import { ttfFont } from './ttf';

/** Подождать, пока ядро отдаст пачку id (кэш общий с холстом). */
function fetchIds(slug: string, ids: string[]): Promise<void> {
  return new Promise((done) => {
    const todo = ids.filter((id) => iconOf(id) === undefined);
    if (!todo.length) return done();
    let called = false;
    wantIcons(slug, todo, () => {
      called = true;
      done();
    });
    // всё уже было в кэше (в том числе как «нет»): обратного вызова не будет
    queueMicrotask(() => {
      if (!called && todo.every((id) => iconOf(id) !== undefined)) done();
    });
  });
}

function dataBytes(url: string | null | undefined): Uint8Array<ArrayBuffer> | null {
  if (!url) return null;
  const i = url.indexOf(',');
  if (i < 0) return null;
  try {
    return Uint8Array.from(atob(url.slice(i + 1)), (c) => c.charCodeAt(0));
  } catch {
    return null;
  }
}

function dataText(url: string | null | undefined): string | null {
  const b = dataBytes(url);
  return b ? new TextDecoder().decode(b) : null;
}

async function dataTex(url: string | null | undefined): Promise<Tex | null> {
  if (!url) return null;
  try {
    const blob = await (await fetch(url)).blob();
    const bmp = await createImageBitmap(blob, { premultiplyAlpha: 'none', colorSpaceConversion: 'none' });
    const c = new OffscreenCanvas(bmp.width, bmp.height);
    const g = c.getContext('2d', { willReadFrequently: true })!;
    g.drawImage(bmp, 0, 0);
    const d = g.getImageData(0, 0, bmp.width, bmp.height);
    bmp.close();
    return { w: d.width, h: d.height, px: d.data };
  } catch {
    return null;
  }
}

const FTB_LANG = ['ftbquests', 'ftblibrary'];

export class GameStore {
  /** id текстуры `ns:textures/…png` → картинка (null — нет в сборке) */
  private tex = new Map<string, Tex | null>();
  private items = new Map<string, Tex | null>();
  private loading = new Set<string>();
  /** шрифты по id (`minecraft:alt`, свои); null — нет в сборке или Студия не умеет его нарисовать */
  private fontMap = new Map<string, McFont | null>();
  themeLayers: string[] = [];
  providers: Provider[] = [];
  lang: Record<string, string> = {};
  ready = false;

  constructor(private slug: string) {}

  texOf = (id: string) => this.tex.get(id) ?? null;
  itemOf = (id: string) => this.items.get(id) ?? null;
  /** что ещё в пути (чтобы не называть «нет в сборке» то, что грузится) */
  get busy() {
    return this.loading.size > 0;
  }

  fontOf = (id: string) => this.fontMap.get(id);

  private layers(id: string): string[] {
    try {
      const v = JSON.parse(dataText(iconOf(id)) ?? '[]');
      return Array.isArray(v) ? v.filter((x): x is string => typeof x === 'string') : [];
    } catch {
      return [];
    }
  }

  /** Раскрыть шрифт `ns:имя` всех слоёв с его ссылками (reference) */
  private async providersOf(id: string): Promise<Provider[]> {
    const [ns, name] = id.includes(':') ? id.split(':') : ['minecraft', id];
    const key = `assets:${ns}:font/${name}.json`;
    await fetchIds(this.slug, [key]);
    const layers = this.layers(key);
    const json = (x: string) => dataText(iconOf(`asset:${x}`));
    for (let round = 0; round < 4; round++) {
      const need = new Set<string>();
      expandProviders(layers, (x) => {
        const t = json(x);
        if (t === null && iconOf(`asset:${x}`) === undefined) need.add(`asset:${x}`);
        return t;
      });
      if (!need.size) break;
      await fetchIds(this.slug, [...need]);
    }
    return expandProviders(layers, json);
  }

  /** Догрузить шрифты из текста книги. true — что-то пришло. */
  async fonts(ids: Iterable<string>): Promise<boolean> {
    const todo = [...new Set(ids)].filter((id) => !this.fontMap.has(id) && !this.loading.has('font:' + id));
    if (!todo.length) return false;
    todo.forEach((id) => this.loading.add('font:' + id));
    try {
      for (const id of todo) {
        let font: McFont | null = null;
        try {
          const ps = await this.providersOf(id);
          const ttf = ps.find((p) => p.type === 'ttf' && p.file);
          if (ttf && !ps.some((p) => p.type === 'bitmap')) {
            const [ns, path] = ttf.file!.includes(':') ? ttf.file!.split(':') : ['minecraft', ttf.file!];
            const fid = `asset:${ns}:font/${path}`;
            await fetchIds(this.slug, [fid]);
            const bytes = dataBytes(iconOf(fid));
            font = bytes ? await ttfFont(bytes, ttf) : null;
          } else if (ps.some((p) => p.type === 'bitmap')) {
            await this.need(new Set(fontTextures(ps)), new Set());
            font = new McFont(ps, this.texOf);
          }
        } catch {
          font = null;
        }
        this.fontMap.set(id, font);
      }
    } finally {
      todo.forEach((id) => this.loading.delete('font:' + id));
    }
    return true;
  }

  /** Тема, шрифт, строки. lang — язык игры (ru_ru). */
  async base(lang: string): Promise<void> {
    const langs = [...new Set(['en_us', lang])];
    const ids = ['assets:ftbquests:ftb_quests_theme.txt', 'assets:minecraft:font/default.json', ...FTB_LANG.flatMap((ns) => langs.map((l) => `asset:${ns}:lang/${l}.json`))];
    await fetchIds(this.slug, ids);
    const arr = (id: string): string[] => {
      try {
        const v = JSON.parse(dataText(iconOf(id)) ?? '[]');
        return Array.isArray(v) ? v.filter((x): x is string => typeof x === 'string') : [];
      } catch {
        return [];
      }
    };
    this.themeLayers = arr('assets:ftbquests:ftb_quests_theme.txt');
    const lng: Record<string, string> = {};
    for (const ns of FTB_LANG)
      for (const l of langs) {
        try {
          Object.assign(lng, JSON.parse(dataText(iconOf(`asset:${ns}:lang/${l}.json`)) ?? '{}'));
        } catch {
          /* битый — пропустить */
        }
      }
    this.lang = lng;
    // шрифт: default.json всех слоёв → ссылки (reference) → текстуры
    const fontLayers = arr('assets:minecraft:font/default.json');
    const json = (id: string) => dataText(iconOf(`asset:${id}`));
    for (let round = 0; round < 4; round++) {
      const need = new Set<string>();
      expandProviders(fontLayers, (id) => {
        const t = json(id);
        if (t === null && iconOf(`asset:${id}`) === undefined) need.add(`asset:${id}`);
        return t;
      });
      if (!need.size) break;
      await fetchIds(this.slug, [...need]);
    }
    this.providers = expandProviders(fontLayers, json);
    await this.need(new Set(fontTextures(this.providers)), new Set());
    this.ready = true;
  }

  /** Догрузить текстуры (с .mcmeta: сглаживание, кадр анимации) и иконки предметов. true — что-то пришло. */
  async need(tex: Set<string>, items: Set<string>): Promise<boolean> {
    const t = [...tex].filter((id) => !this.tex.has(id) && !this.loading.has(id));
    const it = [...items].filter((id) => !this.items.has(id) && !this.loading.has('item:' + id));
    if (!t.length && !it.length) return false;
    t.forEach((id) => this.loading.add(id));
    it.forEach((id) => this.loading.add('item:' + id));
    try {
      await fetchIds(this.slug, [...t.flatMap((id) => [`tex:${id}`, `asset:${id}.mcmeta`]), ...it]);
      await Promise.all([
        ...t.map(async (id) => {
          let x = await dataTex(iconOf(`tex:${id}`));
          const meta = dataText(iconOf(`asset:${id}.mcmeta`));
          if (x && meta) {
            try {
              const m = JSON.parse(meta);
              if (m?.texture?.blur) x = { ...x, blur: true };
              // анимация: в GUI виден первый кадр (квадрат по ширине)
              if (m?.animation && x.h > x.w) x = { ...x, h: x.w, px: x.px.subarray(0, x.w * x.w * 4) };
            } catch {
              /* без mcmeta */
            }
          }
          this.tex.set(id, x);
        }),
        ...it.map(async (id) => this.items.set(id, await dataTex(iconOf(id)))),
      ]);
    } finally {
      t.forEach((id) => this.loading.delete(id));
      it.forEach((id) => this.loading.delete('item:' + id));
    }
    return true;
  }
}
