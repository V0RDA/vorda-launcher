// Студия: quests — ресурсы для предпросмотра «Как в игре», только из папки сборки (через studio_quests_icons):
// тема FTB всех слоёв, шрифт Minecraft со всеми ссылками, строки FTB Quests, текстуры (+ .mcmeta) и иконки предметов.
// Ничего не вшито в лаунчер и никуда не уходит. Чего нет — остаётся null, экран рисует это нейтрально.
import { iconOf, wantIcons } from '../api';
import { type Provider, expandProviders, fontTextures } from './font';
import type { Tex } from './raster';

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

function dataText(url: string | null | undefined): string | null {
  if (!url) return null;
  const i = url.indexOf(',');
  if (i < 0) return null;
  try {
    const bin = atob(url.slice(i + 1));
    const bytes = Uint8Array.from(bin, (c) => c.charCodeAt(0));
    return new TextDecoder().decode(bytes);
  } catch {
    return null;
  }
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
