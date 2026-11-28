// «Оптимизировать» (волна 3, BRIDGE 1.5 pack_optimize): что делает каждый уровень — по встроенным рецептам ядра
// (packtools.rs builtin_recipes). Ядро не даёт предпросмотра, поэтому список — честное описание правил,
// а точный результат (что поставлено, что пропущено) показываем из OptimizeReport после применения.
import type { Loader, OptimizeLevel, OptimizeReport } from '../bridge/types';

export interface LevelInfo {
  id: OptimizeLevel;
  title: string;
  short: string;
  /** Что изменится — по пунктам */
  changes: string[];
  /** Можно ли выключить тяжёлые моды (Distant Horizons) */
  heavy: boolean;
}

const fabricish = (l: Loader | string) => l === 'Fabric' || l === 'Quilt';

export function levels(loader: Loader | string): LevelInfo[] {
  const renderer = fabricish(loader) ? 'Sodium' : 'Embeddium';
  const light = ['FerriteCore — сборка ест меньше памяти', 'ModernFix — быстрее запуск и меньше памяти'];
  const balanced = [
    ...light,
    `${renderer} — быстрый рендер (не ставится, если уже есть OptiFine, Sodium или Embeddium)`,
    'Entity Culling — не рисовать то, что скрыто за стенами',
    ...(fabricish(loader) ? ['Lithium — быстрее игровая логика'] : []),
  ];
  return [
    { id: 'light', title: 'Лёгкая', short: 'Только моды-помощники. Картинка и настройки игры не меняются', changes: light, heavy: false },
    {
      id: 'balanced',
      title: 'Сбалансированная',
      short: 'Заметно больше FPS, картинка почти та же',
      changes: [...balanced, 'Дальность прорисовки — не больше 12 чанков, симуляции — 8 (если у тебя меньше — оставим)', 'Мобов и предметы видно чуть ближе (75%)'],
      heavy: false,
    },
    {
      id: 'max',
      title: 'Максимальная',
      short: 'Для слабых ПК: максимум FPS, картинка проще',
      changes: [...balanced, 'Дальность прорисовки — не больше 8 чанков, симуляции — 6', 'Частицы — минимум', 'Мобов и предметы видно чуть ближе (75%)'],
      heavy: true,
    },
  ];
}

/** Короткий итог отчёта ядра для экрана «Готово» */
export function reportLines(r: OptimizeReport): { kind: 'add' | 'off' | 'opt' | 'skip' | 'jvm'; text: string }[] {
  const out: { kind: 'add' | 'off' | 'opt' | 'skip' | 'jvm'; text: string }[] = [];
  for (const a of r.added) out.push({ kind: 'add', text: `Поставлен ${a}` });
  for (const d of r.disabled) out.push({ kind: 'off', text: `Выключен ${d}` });
  const names: Record<string, string> = { renderDistance: 'Дальность прорисовки', simulationDistance: 'Дальность симуляции', particles: 'Частицы', entityDistanceScaling: 'Видно мобов и предметы' };
  for (const [k, v] of Object.entries(r.options)) out.push({ kind: 'opt', text: `${names[k] ?? k}: ${k === 'particles' ? (['все', 'меньше', 'минимум'][Number(v)] ?? v) : k === 'entityDistanceScaling' ? Math.round(Number(v) * 100) + '%' : v}` });
  if (r.configs.length) out.push({ kind: 'opt', text: `Поправлены настройки модов: ${r.configs.length}` });
  if (r.jvm) out.push({ kind: 'jvm', text: 'Java настроена под эту сборку' });
  for (const s of r.skipped) out.push({ kind: 'skip', text: `Пропущено: ${s}` });
  return out;
}
