// Память для игры. Числа — как в ядре (app\src-tauri\src\catalog.rs need_mb, game.rs memory_plan,
// system::max_heap), чтобы показанное в интерфейсе совпадало с реальным -Xmx.
// Число памяти в интерфейсе — ТОЛЬКО от ядра (memory_plan / memory_preview, BRIDGE 1.4): heapMb = реальный -Xmx.
// needMb/memPlan ниже — копия правил ядра для браузерного мока и тестов, интерфейс их не показывает.

export const MEM_MIN = 2048;
export const MEM_STEP = 512;

/** Потолок для игры, как у ядра: RAM − 2 ГБ, не меньше 1 ГБ. */
export function maxHeapMb(ramMb: number): number {
  return Math.max(1024, ramMb - 2048);
}

/** Максимум для ползунка: RAM − 2 ГБ (шаг 512), не меньше 2 ГБ и не больше 32 ГБ. */
export function memMax(ramMb: number): number {
  const m = Math.floor(maxHeapMb(ramMb) / MEM_STEP) * MEM_STEP;
  return Math.min(32768, Math.max(MEM_MIN, m));
}

/** С какого значения системе становится тесно (RAM − 3 ГБ). */
export function memRedFrom(ramMb: number): number {
  return Math.max(MEM_MIN, ramMb - 3072);
}

/**
 * Сколько памяти нужно сборке — копия ядра need_mb: по числу модов ≤20 → 3, 21–80 → 4, 81–150 → 6,
 * 151–250 → 8, больше → 10 ГБ; без числа модов — по загрузчику (Forge/NeoForge 1.18+ → 6, старее → 5,
 * Fabric/Quilt → 4, прочее → 3), «быстрые» сборки — не больше 3 ГБ.
 */
export function needMb(modCount: number | null, loader: string | null = null, minecraft: string | null = null, genres: string[] = []): number {
  if (modCount && modCount > 0) return modCount <= 20 ? 3072 : modCount <= 80 ? 4096 : modCount <= 150 ? 6144 : modCount <= 250 ? 8192 : 10240;
  const l = loader?.toLowerCase() ?? '';
  const minor = Number(/^1\.(\d+)/.exec(minecraft ?? '')?.[1] ?? 0);
  const modern = minor >= 18 || /^2\d\./.test(minecraft ?? '');
  const base = l === 'forge' || l === 'neoforge' ? (modern ? 6144 : 5120) : l === 'fabric' || l === 'quilt' ? 4096 : 3072;
  return genres.includes('performance') ? Math.min(base, 4096) - 1024 : base;
}

/** План памяти ядра (BRIDGE memory_plan) */
export interface MemPlan {
  mode: 'auto' | 'manual';
  heapMb: number;
  needMb: number;
  maxHeapMb: number;
  warning: string | null;
  /** Минимум из карточки каталога, если автор его указал */
  minMb: number | null;
  /** Откуда needMb: карточка каталога или число модов */
  source: 'catalog' | 'mods';
}

/** Тот же план, что строит ядро, — для мока и пока ядро не ответило. */
export function memPlan(modCount: number | null, ramMb: number, manualMb: number | null, loader: string | null = null, minecraft: string | null = null, catalog: { needMb: number; minMb: number | null } | null = null): MemPlan {
  const need = catalog?.needMb ?? needMb(modCount, loader, minecraft);
  const max = maxHeapMb(ramMb);
  const heap = Math.max(1024, Math.min(manualMb ?? need, max));
  return {
    mode: manualMb === null ? 'auto' : 'manual',
    heapMb: heap,
    needMb: need,
    maxHeapMb: max,
    warning: need > max ? `На этом ПК мало памяти для сборки: ей нужно около ${Math.round(need / 1024)} ГБ, а игре можно дать ${Math.round(max / 1024)} ГБ. Закрой лишние программы.` : null,
    minMb: catalog?.minMb ?? null,
    source: catalog ? 'catalog' : 'mods',
  };
}

/**
 * Совет по памяти для карточки и проверки перед установкой: рекомендуемая (с запасом) и минимальная
 * (ниже — вылеты при загрузке мира). heavy — ПК не даст игре даже минимум (RAM − 2 ГБ системе).
 */
export function memAdvice(needMb: number, ramMb: number | null, plan: Pick<MemPlan, 'needMb' | 'minMb' | 'maxHeapMb'> | null = null) {
  // План ядра (memory_preview) важнее: его needMb/minMb/maxHeapMb — те же, что пойдут в -Xmx
  const recommended = Math.max(MEM_MIN, plan?.needMb ?? needMb);
  const minimum = plan?.minMb ?? Math.max(MEM_MIN, Math.round((recommended * 0.75) / MEM_STEP) * MEM_STEP);
  const canGive = plan ? plan.maxHeapMb : ramMb ? maxHeapMb(ramMb) : null;
  return { recommended, minimum, canGive, heavy: canGive !== null && canGive < minimum, tight: canGive !== null && canGive < recommended };
}

export type MemZone = 'low' | 'ok' | 'tight';
export function memZone(v: number, ramMb: number, rec: number): MemZone {
  if (v > memRedFrom(ramMb)) return 'tight';
  if (v < rec - 1024) return 'low';
  return 'ok';
}

export function memHint(v: number, ramMb: number, rec: number): string {
  switch (memZone(v, ramMb, rec)) {
    case 'tight':
      return 'Системе останется меньше 3 ГБ — она и браузер начнут тормозить.';
    case 'low':
      return `Для этой сборки лучше от ${Math.round(rec / 1024)} ГБ, иначе возможны вылеты.`;
    default:
      return 'Хороший запас: игре хватит, системе тоже.';
  }
}
