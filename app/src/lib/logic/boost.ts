// FPS-бустер (BRIDGE 1.7, docs/ROADMAP.md §1): тексты состояния, «было / стало», слабый ПК и когда предложить.
// Классы ПК — по правилам packs/pc-classes.json: слабый — встроенная или неизвестная видеокарта, RAM < 8 ГБ
// или меньше 4 потоков процессора.
import type { BoostReport, BoostStatus, Instance, SystemInfo } from '../bridge/types';

/** Встроенная графика (pc-classes.json → detect.gpu.integrated) и то, на чём Sodium не запустится (unsupported) */
const WEAK_GPU = /Intel\(R\) (UHD|HD)|Iris|Intel\(R\) Arc\(TM\) Graphics|AMD Radeon\(TM\) Graphics|Radeon(\(TM\))? Vega|Radeon [67][0-9]0M|Adreno|Mali|Microsoft Basic Render|VirtIO|VMware SVGA|Remote Display Adapter|llvmpipe|GDI Generic/i;
/** Узнаваемые дискретные видеокарты — всё, что не они и не встроенные, считаем «неизвестной» */
const KNOWN_GPU = /\b(GT|GTX|RTX|MX)\s?\d|\bRX\s?\d|Arc A\d|Arc B\d|Quadro|Radeon Pro/i;

export function isWeakPc(sys: SystemInfo | null): boolean {
  if (!sys) return false;
  if (sys.weak) return true; // ядро уже решило по памяти и процессору
  const gpu = sys.gpuName ?? '';
  const weakGpu = !gpu || WEAK_GPU.test(gpu) || !KNOWN_GPU.test(gpu);
  return weakGpu || sys.ramMb < 8 * 1024 || sys.cpuThreads < 4;
}

/** Игра пойдёт на встроенной видеокарте (имя карты) — шейдеры на ней часто роняют игру (Natysik53, 03.12). null —
 *  есть дискретная карта, или видеокарта неизвестна */
export function integratedGpu(sys: SystemInfo | null): string | null {
  if (!sys) return null;
  if (sys.gameGpu) return sys.gameGpu.discrete ? null : WEAK_GPU.test(sys.gameGpu.name) ? sys.gameGpu.name : null;
  if (sys.gpus?.some((g) => g.discrete)) return null;
  const gpu = sys.gpuName ?? '';
  return gpu && WEAK_GPU.test(gpu) ? gpu : null;
}

/** Тяжёлая сборка — много модов (от 120) */
export function isHeavyPack(i: Pick<Instance, 'modCount'>): boolean {
  return (i.modCount ?? 0) >= 120;
}

/** Предложить бустер перед запуском: слабый ПК, тяжёлая сборка, бустер у неё не включён и ещё не спрашивали */
export function shouldOfferBoost(sys: SystemInfo | null, i: Pick<Instance, 'modCount'>, st: Pick<BoostStatus, 'enabled' | 'pack'> | null, asked: boolean): boolean {
  if (asked || !st || st.enabled || st.pack === 'off') return false;
  return isWeakPc(sys) && isHeavyPack(i);
}

/** «Было 58 → стало 96 FPS, +65 %», если есть оба замера. honest — честный замер на одной сцене */
export function boostGain(r: BoostReport | null | undefined): { before: number; after: number; pct: number; low1: [number, number]; honest: boolean; capped: number | null } | null {
  if (!r?.before || !r.after || !r.before.avgFps) return null;
  return { before: r.before.avgFps, after: r.after.avgFps, pct: Math.round(((r.after.avgFps - r.before.avgFps) / r.before.avgFps) * 100), low1: [r.before.low1, r.after.low1], honest: r.kind === 'bench', capped: r.capped ?? null };
}

/** Как понимать «было → стало»: на одной сцене или в обычной игре, упёрлись ли в лимит, сопоставимы ли запуски */
export function measureNote(r: BoostReport | null | undefined): string | null {
  if (!r) return null;
  if (r.capped) return `FPS упирается в лимит ${r.capped} (лимит кадров или VSync) — разницу не видно. Для замера поставь в игре «Без ограничения».`;
  if (r.kind === 'bench') return `Честный замер: одно место в мире «${r.world ?? '…'}», камера делает круг — без бустера и с ним.`;
  if (r.mismatch) return 'Настройки игры менялись после замера «было» — сравнить честно нельзя. Запусти честный замер.';
  if (r.before && r.after) return r.confident ? 'Первые 2 минуты обычной игры, медиана нескольких запусков.' : 'Первые 2 минуты обычной игры — примерно: каждый раз другая сцена. Точнее — честный замер.';
  return null;
}

/** Что сейчас с честным замером (null — не идёт) */
export function benchLine(st: Pick<BoostStatus, 'bench'>): string | null {
  const b = st.bench;
  if (!b) return null;
  return b.phase === 'before'
    ? `Честный замер: запуск 1 из 2 — без бустера, мир «${b.world}». Около ${b.seconds} с в мире: камера сделает круг, ничего не нажимай — игра закроется сама.`
    : `Честный замер: запуск 2 из 2 — с бустером, тот же мир «${b.world}» и то же место.`;
}

/** Одна строка о том, что сейчас с бустером у сборки */
export function boostLine(st: BoostStatus): string {
  switch (st.state) {
    case 'off':
      return st.pack === 'off' ? 'Выключен для этой сборки — она запускается как у автора.' : 'Выключен. Включи — и сборка запустится с модами оптимизации.';
    case 'ready':
      return 'Включится при запуске. Если в сборке есть VORDA Nexus, сначала замерим FPS без него — потом покажем разницу.';
    case 'measuring':
      return 'Замеряем FPS. Сыграй пару минут в мире — покажем, сколько стало.';
    case 'active':
      return st.report.after ? 'Работает. Сама сборка не меняется: моды бустера лежат отдельно.' : 'Бустер включён. Сама сборка не меняется: моды бустера лежат отдельно.';
    case 'disabled':
      return st.reason === 'crash' ? 'Выключили сами: с бустером игра вылетела. Сборка снова как у автора.' : st.reason === 'stuck' ? 'Выключили сами: с бустером игра зависла на загрузке. Сборка снова как у автора.' : 'Выключили сами: с бустером стало медленнее. Сборка снова как у автора.';
  }
}

/** Что сказать после игры: замер появился или бустер откатился (сравнение до и после запуска) */
export function boostNews(prev: BoostStatus | null, next: BoostStatus): { kind: 'gain' | 'rollback' | 'bench'; title: string; text: string } | null {
  if (next.state === 'disabled' && prev?.state !== 'disabled')
    return { kind: 'rollback', title: 'FPS-бустер выключен', text: next.reason === 'crash' ? 'С ним игра вылетела — вернули сборку как у автора.' : next.reason === 'stuck' ? 'С ним игра зависла на загрузке — вернули сборку как у автора.' : 'С ним стало медленнее — вернули сборку как у автора.' };
  if (next.bench?.phase === 'after' && prev?.bench?.phase !== 'after') return { kind: 'bench', title: 'Честный замер: 1 из 2 готов', text: 'Теперь тот же мир с бустером — запускаем сами.' };
  if (prev?.bench && !next.bench) {
    const g = next.report.kind === 'bench' && next.report.at !== prev.report.at ? boostGain(next.report) : null;
    if (!g) return { kind: 'rollback', title: 'Честный замер прервался', text: 'Игру закрыли раньше времени, или мод VORDA Nexus в этой сборке замер пока не умеет. Лимит кадров вернули.' };
    return { kind: 'gain', title: `Честный замер: было ${g.before} → стало ${g.after} FPS`, text: g.pct > 0 ? `Быстрее на ${g.pct} % на одной и той же сцене. В тяжёлые моменты — ${g.low1[0]} → ${g.low1[1]} FPS.` : 'На этой сцене бустер не ускорил игру.' };
  }
  const g = boostGain(next.report);
  if (g && (next.report.after?.runs ?? 0) > (prev?.report.after?.runs ?? 0)) {
    return { kind: 'gain', title: `FPS-бустер: было ${g.before} → стало ${g.after} FPS`, text: g.pct > 0 ? `Быстрее на ${g.pct} %. В самые тяжёлые моменты — ${g.low1[0]} → ${g.low1[1]} FPS.` : 'Почти без разницы — бустер можно выключить в настройках сборки.' };
  }
  return null;
}
