// «Размер интерфейса» (28.11): в лаунчере — зум самого webview, как Ctrl+колесо в браузере. Раньше был CSS-zoom на #app:
// у него координаты getBoundingClientRect/clientX уже увеличены, а style.left/top — нет, и всё, что ставится по
// координатам (обучение, выпадающие списки, окно просмотра, персонаж по высоте окна), съезжало в зум раз.
// Зум webview меняет сам «размер окна» для страницы (innerWidth, vh) — раскладка перестраивается честно.
// В браузерном превью (моки, без Tauri) остаётся CSS-zoom.
import { isTauri } from '../bridge';
import { clampUiScale } from '../logic/uiScale';

let queue: Promise<void> = Promise.resolve();

export function applyUiZoom(scale: number | undefined): Promise<void> {
  const z = clampUiScale(scale ?? 100) / 100;
  const root = document.documentElement;
  if (!isTauri) {
    root.style.setProperty('--ui-zoom', String(z));
    return Promise.resolve();
  }
  // по очереди: быстрые Ctrl+«+» не должны применяться вразнобой
  queue = queue.then(async () => {
    try {
      const { getCurrentWebview } = await import('@tauri-apps/api/webview');
      await getCurrentWebview().setZoom(z);
      root.style.setProperty('--ui-zoom', '1');
    } catch {
      // нет права или старое ядро — хотя бы CSS-zoom
      root.style.setProperty('--ui-zoom', String(z));
    }
  });
  return queue;
}
