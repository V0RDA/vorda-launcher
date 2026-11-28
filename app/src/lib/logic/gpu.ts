// L12 (OWNER 22.11, скрин 20): на какой видеокарте пойдёт Minecraft. Ядро находит дискретную и перед запуском
// просит Windows запускать javaw.exe сборки на ней (HKCU\…\UserGpuPreferences = GpuPreference=2;).
// Здесь — только текст для карточки совместимости по ответу ядра и настройке «Игра на мощной видеокарте».
import type { SystemInfo } from '../bridge/types';

export interface GpuView {
  /** Видеокарта, на которой пойдёт игра */
  name: string;
  /** Пояснение под строкой: одна видеокарта / лаунчер включит мощную / автовыбор выключен */
  hint: string;
  /** Две видеокарты — показывать переключатель */
  hybrid: boolean;
  discrete: boolean;
}

export function gameGpuView(sys: Pick<SystemInfo, 'gpuName' | 'gpus' | 'gameGpu'> | null | undefined, on: boolean): GpuView | null {
  if (!sys) return null;
  const g = sys.gameGpu;
  // Старое ядро: только имя видеокарты
  if (!g || !g.name) return sys.gpuName ? { name: sys.gpuName, hint: '', hybrid: false, discrete: false } : null;
  if (!g.hybrid) return { name: g.name, hint: '', hybrid: false, discrete: g.discrete };
  if (on) return { name: g.name, hint: 'Мощная видеокарта — лаунчер сам включит её для Minecraft', hybrid: true, discrete: true };
  const integrated = (sys.gpus ?? []).find((x) => !x.discrete);
  return { name: integrated?.name ?? g.name, hint: 'Автовыбор мощной видеокарты выключен — Windows возьмёт встроенную', hybrid: true, discrete: false };
}
