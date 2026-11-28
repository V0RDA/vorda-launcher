// Экран запуска (L13): этапы, общий процент, скорость и «сколько ещё», подсказки по сборке. Чистые функции.
import { plural } from './text';

// Ядро присылает этап (`GameEvent.phase`) и счётчик done/total внутри этапа; байты — если ядро их передаст (bytes/bytesTotal).

export interface LaunchStep {
  id: string;
  label: string;
  phases: string[];
  /** доля этапа в общем проценте */
  weight: number;
}

// Порядок как в ядре (game.rs → runtime::prepare): проверка → Minecraft и Java → загрузчик и библиотеки → ресурсы → моды → запуск.
export const LAUNCH_STEPS: LaunchStep[] = [
  { id: 'check', label: 'Проверка', phases: ['verify', 'account', 'info'], weight: 5 },
  { id: 'game', label: 'Minecraft и Java', phases: ['minecraft', 'java'], weight: 22 },
  { id: 'loader', label: 'Загрузчик', phases: ['loader', 'libraries'], weight: 25 },
  { id: 'assets', label: 'Звуки и текстуры', phases: ['assets'], weight: 28 },
  { id: 'mods', label: 'Моды', phases: ['pack', 'resolve', 'mods', 'overrides', 'tuning'], weight: 14 },
  { id: 'launch', label: 'Запуск', phases: ['launch'], weight: 6 },
];

export function stepIndex(phase: string | undefined): number {
  if (!phase) return 0;
  const i = LAUNCH_STEPS.findIndex((s) => s.phases.includes(phase));
  return i < 0 ? 0 : i;
}

/** Общий прогресс 0–1: пройденные этапы целиком + доля текущего. Пропущенные этапы (уже скачано) засчитываются. */
export function overall(phase: string | undefined, done = 0, total = 0, fallback = 0): number {
  if (!phase) return clamp(fallback);
  const i = stepIndex(phase);
  const all = LAUNCH_STEPS.reduce((a, s) => a + s.weight, 0);
  const before = LAUNCH_STEPS.slice(0, i).reduce((a, s) => a + s.weight, 0);
  const inStep = total > 0 ? clamp(done / total) : phase === 'launch' ? 0.5 : 0;
  return clamp((before + LAUNCH_STEPS[i].weight * inStep) / all);
}

const clamp = (x: number) => (Number.isFinite(x) ? Math.min(1, Math.max(0, x)) : 0);

/** Скорость по последним точкам: значение в секунду за окно до 4 с. Меньше двух точек или стоим — null. */
export function rate(samples: { t: number; v: number }[], windowMs = 4000): number | null {
  if (samples.length < 2) return null;
  const last = samples[samples.length - 1];
  const first = samples.find((s) => last.t - s.t <= windowMs) ?? samples[0];
  const dt = last.t - first.t;
  if (dt < 300) return null;
  const dv = last.v - first.v;
  return dv > 0 ? (dv * 1000) / dt : null;
}

/** «4,2 МБ/с», «850 КБ/с» */
export function speedText(bytesPerSec: number): string {
  if (bytesPerSec >= 1024 * 1024) return `${(bytesPerSec / 1024 / 1024).toLocaleString('ru-RU', { maximumFractionDigits: 1 })} МБ/с`;
  return `${Math.max(1, Math.round(bytesPerSec / 1024))} КБ/с`;
}

/** «≈ 40 с», «≈ 3 мин»; дольше часа или неизвестно — null */
export function etaText(left: number, perSec: number | null): string | null {
  if (!perSec || left <= 0) return null;
  const s = Math.ceil(left / perSec);
  if (s > 3600) return null;
  if (s < 60) return `≈ ${Math.max(5, Math.ceil(s / 5) * 5)} с`;
  return `≈ ${Math.ceil(s / 60)} мин`;
}

/** «1,2 из 3,4 МБ» или «312 из 540 файлов» */
export function countText(done: number, total: number, bytes: boolean): string {
  if (bytes) {
    const mb = (n: number) => (n / 1024 / 1024).toLocaleString('ru-RU', { maximumFractionDigits: n < 10 * 1024 * 1024 ? 1 : 0 });
    return `${mb(done)} из ${mb(total)} МБ`;
  }
  return `${done.toLocaleString('ru-RU')} из ${total.toLocaleString('ru-RU')} ${plural(total, ['файла', 'файлов', 'файлов'])}`;
}


export interface TipPack {
  name: string;
  loader: string;
  version: string;
  modCount: number | null;
  memoryMb: number | null;
  playMinutes: number;
  phrase?: string;
}

/** Подсказки на время загрузки: сначала про эту сборку, потом общие. Коротко, на «ты», без воды. */
export function launchTips(p: TipPack): string[] {
  const t: string[] = [];
  if (p.phrase) t.push(p.phrase.replace(/\.$/, '') + '.');
  if (p.playMinutes === 0) t.push('Первый запуск всегда дольше: дальше файлы берутся с диска.');
  if (p.modCount && p.modCount >= 150) t.push(`В сборке ${p.modCount} ${plural(p.modCount, ['мод', 'мода', 'модов'])} — меню игры может грузиться минуту-две. Это нормально.`);
  else if (p.modCount) t.push(`Модов в сборке: ${p.modCount}. Список и выключатели — во вкладке «Содержимое».`);
  t.push(p.memoryMb ? `Игре выделено ${Math.round(p.memoryMb / 1024)} ГБ. Поменять — в настройках сборки.` : 'Память лаунчер подбирает сам — по числу модов и твоему ПК.');
  t.push('В игре нажми Shift Tab — откроется окно VORDA: друзья и «Открыть мир друзьям».');
  t.push('Лаунчер уснёт, пока ты играешь, и не будет отнимать FPS.');
  if (p.loader !== 'Vanilla') t.push(`${p.loader} ${p.version}: моды под другую версию сюда не встанут — лаунчер проверит это сам.`);
  return t;
}
