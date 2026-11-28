// «Смотреть друга»: лестница качества и правило «у стримера не больше 3–5 % FPS» (docs/features/watch.md §5).
// Чистая логика без браузера — тесты в quality.test.ts.

export interface Step {
  height: number;
  fps: number;
  /** бит/с */
  bitrate: number;
  label: string;
}

export const LADDER: readonly Step[] = [
  { height: 720, fps: 30, bitrate: 2_500_000, label: '720p · 30' },
  { height: 720, fps: 20, bitrate: 1_800_000, label: '720p · 20' },
  { height: 480, fps: 30, bitrate: 1_200_000, label: '480p · 30' },
  { height: 480, fps: 20, bitrate: 800_000, label: '480p · 20' },
  { height: 360, fps: 15, bitrate: 500_000, label: '360p · 15' },
];
export const LAST = LADDER.length - 1;

/** Стартовая ступень: обычный ПК — 720p30, слабый — 480p20. Программный кодек — на ступень ниже. */
export function startStep(weak: boolean, softwareEncoder = false): number {
  return Math.min(LAST, (weak ? 3 : 0) + (softwareEncoder ? 1 : 0));
}

/** Параметры кодировщика для RTCRtpSender.setParameters под высоту источника. */
export function encodingFor(step: number, sourceHeight: number) {
  const s = LADDER[Math.max(0, Math.min(LAST, step))];
  const scale = sourceHeight > s.height ? sourceHeight / s.height : 1;
  return { maxBitrate: s.bitrate, maxFramerate: s.fps, scaleResolutionDownBy: Math.round(scale * 100) / 100 };
}

export function median(xs: number[]): number | null {
  const v = xs.filter((x) => Number.isFinite(x) && x > 0).sort((a, b) => a - b);
  if (!v.length) return null;
  const m = v.length >> 1;
  return v.length % 2 ? v[m] : (v[m - 1] + v[m]) / 2;
}

/** Срез раз в ~2 с: getStats отправителя + FPS игры, если Nexus его пишет. */
export interface Sample {
  at: number;
  /** FPS игры; null — источника нет (сборка без Nexus) */
  gameFps: number | null;
  /** доля потерянных пакетов по RTCP от зрителя, 0..1 */
  loss: number;
  /** qualityLimitationReason из outbound-rtp */
  limit: 'none' | 'cpu' | 'bandwidth' | 'other';
  /** среднее время кодирования кадра за интервал, мс */
  encodeMs: number | null;
}

export type Verdict = { kind: 'keep' } | { kind: 'down'; why: string } | { kind: 'up' } | { kind: 'pause'; why: string };

/**
 * Решает, что делать с качеством. База FPS — медиана до начала показа.
 * FPS упал > 5 % два среза подряд → ступенью ниже; < 3 % в течение 30 с на ступени ниже стартовой → выше.
 * Без FPS игры — косвенно: limit=cpu или кодирование > 60 % бюджета кадра три среза подряд.
 * Сеть: потери > 5 % три среза подряд → ниже (битрейт внутри ступени подбирает сам WebRTC).
 * На последней ступени и всё ещё плохо — пауза.
 */
export class Governor {
  step: number;
  readonly start: number;
  #baseFps: number | null;
  #recent: Sample[] = [];
  #badCpu = 0;
  #badNet = 0;
  #calmSince: number | null = null;
  #lastChange = -Infinity;

  constructor(start: number, baseFps: number | null) {
    this.start = this.step = start;
    this.#baseFps = baseFps && baseFps > 0 ? baseFps : null;
  }

  get baseFps() {
    return this.#baseFps;
  }

  /** Доля падения FPS относительно базы по медиане последних трёх срезов (~6 с); null — нет данных. */
  drop(): number | null {
    if (!this.#baseFps) return null;
    const now = median(this.#recent.slice(-3).map((s) => s.gameFps ?? NaN));
    return now === null ? null : Math.max(0, (this.#baseFps - now) / this.#baseFps);
  }

  push(s: Sample): Verdict {
    this.#recent = [...this.#recent.slice(-9), s];
    const budget = 1000 / LADDER[this.step].fps;
    const drop = this.drop();
    const cpuBad = drop !== null ? drop > 0.05 : s.limit === 'cpu' || (s.encodeMs !== null && s.encodeMs > budget * 0.6);
    // limit=bandwidth сам по себе — обычная работа GCC (он уже подбирает битрейт, особенно при разгоне), не повод менять ступень
    const netBad = s.loss > 0.05;
    this.#badCpu = cpuBad ? this.#badCpu + 1 : 0;
    this.#badNet = netBad ? this.#badNet + 1 : 0;
    // FPS игры — прямой признак, хватает двух срезов подряд; косвенным и сети — трёх
    const cpuTrip = drop !== null ? this.#badCpu >= 2 : this.#badCpu >= 3;
    // после смены ступени даём 4 с успокоиться
    const settled = s.at - this.#lastChange >= 4000;
    if (settled && (cpuTrip || this.#badNet >= 3)) {
      const why = cpuTrip ? (drop !== null ? `FPS игры упал на ${Math.round(drop * 100)} %` : 'кодированию не хватает процессора') : 'сеть не успевает';
      this.#badCpu = this.#badNet = 0;
      this.#calmSince = null;
      this.#lastChange = s.at;
      // свежие замеры относятся к старой ступени — начинаем копить заново
      this.#recent = [];
      if (this.step >= LAST) return { kind: 'pause', why };
      this.step++;
      return { kind: 'down', why };
    }
    const calm = !cpuBad && !netBad && (drop === null || drop < 0.03);
    if (!calm) this.#calmSince = null;
    else this.#calmSince ??= s.at;
    if (calm && this.step > this.start && this.#calmSince !== null && s.at - this.#calmSince >= 30_000) {
      this.step--;
      this.#calmSince = null;
      this.#lastChange = s.at;
      return { kind: 'up' };
    }
    return { kind: 'keep' };
  }
}

/** Сколько зрителей: слабый ПК — 1, VORDA+ — 5, иначе 3 (сайт проверяет то же самое). */
export function viewerLimit(weak: boolean, plus: boolean) {
  return weak ? 1 : plus ? 5 : 3;
}
