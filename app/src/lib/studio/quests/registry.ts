// Студия: quests — справочник сборки по-русски (ядро: studio_quests_registry, кэш на диске сборки).
// Мобы, достижения, биомы, постройки, измерения, статистика и названия предметов ru/en — для показа и поиска.
import { api } from './api';
import { prettyId } from './logic';
import { REWARD_NAMES, TASK_NAMES, type Chapter, type Quest, type RegEntry, type RegKind, type Registry } from './types';

const loaded = new Map<string, Promise<Registry | null>>();

/** Справочник сборки (один раз на сборку за сеанс; null — ядро старое или сборка не читается). */
export function loadRegistry(slug: string): Promise<Registry | null> {
  let p = loaded.get(slug);
  if (!p) {
    p = api.registry(slug).catch(() => null);
    loaded.set(slug, p);
  }
  return p;
}

/** Индекс справочника: id → запись, плюс предметы как записи для поиска. */
export class Reg {
  readonly by: Record<RegKind, Map<string, RegEntry>>;
  readonly items: RegEntry[];
  readonly itemNames = new Map<string, string>();
  constructor(readonly data: Registry) {
    const idx = (l: RegEntry[]) => new Map(l.map((e) => [e.id, e]));
    this.by = {
      entities: idx(data.entities),
      advancements: idx(data.advancements),
      biomes: idx(data.biomes),
      structures: idx(data.structures),
      dimensions: idx(data.dimensions),
      stats: idx(data.stats),
    };
    this.items = data.items.map(([id, ru, en]) => {
      const name = ru || en || prettyId(id);
      this.itemNames.set(id, name);
      return { id, name, en: en || name, mod: id.split(':')[0] };
    });
  }
  list(kind: RegKind): RegEntry[] {
    return this.data[kind];
  }
  get(kind: RegKind, id: string): RegEntry | undefined {
    return this.by[kind].get(id);
  }
  private named: Record<string, string> | null = null;
  /** id → название для всего справочника: предметы, мобы, достижения, биомы… (для названий квестов) */
  names(): Record<string, string> {
    if (!this.named) {
      const o: Record<string, string> = Object.fromEntries(this.itemNames);
      for (const k of Object.keys(this.by) as RegKind[]) for (const e of this.data[k]) o[e.id] ??= e.name;
      this.named = o;
    }
    return this.named;
  }
  modName(ns: string): string {
    return this.data.mods[ns] ?? (ns === 'minecraft' ? 'Minecraft' : prettyId(ns));
  }
}

/** Название записи: из справочника, иначе аккуратное английское из id. */
export function nameIn(reg: Reg | null, kind: RegKind, id: string): string {
  if (!id) return '';
  const e = reg?.get(kind, id);
  if (e) return e.name;
  if (kind === 'dimensions') {
    const n = { 'minecraft:overworld': 'Верхний мир', 'minecraft:the_nether': 'Незер', 'minecraft:the_end': 'Энд' }[id];
    if (n) return n;
  }
  return prettyId(id);
}

/** Русское имя вида задачи, в том числе модового (`create:…` → «Задача мода Create: …»). */
export function taskTypeName(type: string, reg: Reg | null = null): string {
  const short = type.replace(/^ftbquests:/, '');
  if (TASK_NAMES[short]) return TASK_NAMES[short];
  const [ns, path] = short.includes(':') ? short.split(':') : ['', short];
  return ns ? `Задача мода ${reg?.modName(ns) ?? prettyId(ns)}: ${prettyId(path)}` : prettyId(short);
}

export function rewardTypeName(type: string, reg: Reg | null = null): string {
  const short = type.replace(/^ftbquests:/, '');
  if (REWARD_NAMES[short]) return REWARD_NAMES[short];
  const [ns, path] = short.includes(':') ? short.split(':') : ['', short];
  return ns ? `Награда мода ${reg?.modName(ns) ?? prettyId(ns)}: ${prettyId(path)}` : prettyId(short);
}

/** Статистика: значение в понятных единицах — метры вместо сантиметров, минуты вместо тиков. */
export function statUnit(unit: string | undefined): { label: string; factor: number } {
  if (unit === 'cm') return { label: 'м', factor: 100 };
  if (unit === 'ticks') return { label: 'мин', factor: 1200 };
  return { label: 'раз', factor: 1 };
}

/** Что выбирается в задаче этого вида */
export const TARGET_KIND: Record<string, RegKind> = {
  kill: 'entities',
  advancement: 'advancements',
  structure: 'structures',
  biome: 'biomes',
  dimension: 'dimensions',
  location: 'dimensions',
  stat: 'stats',
};

/** Иконка квеста: своя, иначе предмет задачи, блок «построить», яйцо моба или иконка достижения. */
export function questIcon(q: Quest, reg: Reg | null): string | null {
  if (q.icon) return q.icon.texture ?? q.icon.id;
  for (const t of q.tasks) {
    if (t.item) return t.item.id;
    if (t.type === 'observation' && t.target) return t.target;
    const k = TARGET_KIND[t.type];
    const e = k ? reg?.get(k, t.target) : undefined;
    if (e?.icon) return e.icon;
  }
  return null;
}

/** Иконка главы: своя, иначе первого квеста, у которого она есть (не пустая клетка). */
export function chapterIcon(c: Chapter, reg: Reg | null): string | null {
  if (c.icon) return c.icon.texture ?? c.icon.id;
  const qs = [...c.quests].sort((a, b) => (a.deps.length ? 1 : 0) - (b.deps.length ? 1 : 0) || a.x - b.x);
  for (const q of qs) {
    const i = questIcon(q, reg);
    if (i) return i;
  }
  return null;
}
