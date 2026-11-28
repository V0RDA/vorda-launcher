// Все вещи Мастерской по ключу 'slot:id' — каталог (catalog.json) и граффити (public/graffiti/catalog.json), один раз
// на сеанс. Нужен экранам, которые показывают чужие списки вещей картинками Мастерской: Battle Pass, наборы, подарки.
import { buildGraffiti, buildItems, type CatalogFile, type GraffitiFile, type WItem } from './catalog';

let cache: Promise<Map<string, WItem>> | null = null;

export function itemIndex(): Promise<Map<string, WItem>> {
  cache ??= Promise.all([
    import('./catalog.json').then((m) => m.default as unknown as CatalogFile),
    fetch('/graffiti/catalog.json').then((r) => (r.ok ? (r.json() as Promise<GraffitiFile>) : null)).catch(() => null),
  ]).then(([file, graffiti]) => new Map([...buildItems(file, null, 0), ...(graffiti ? buildGraffiti(graffiti, null) : [])].map((i) => [i.key, i])));
  return cache;
}
