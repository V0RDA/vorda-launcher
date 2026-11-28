// Перетаскивание файлов из проводника (сверка с 1.x, 29.11).
// В 1.x (Electron) у File было поле path. В Tauri его нет: WebView2 отдаёт только имя, а ядро принимает лишь
// абсолютный путь — поэтому перетаскивание .mrpack/.zip в библиотеку молча не работало. Настоящие пути даёт
// событие окна Tauri (onDragDropEvent); вне Tauri (тестовая версия с заглушкой) — обычный HTML5 drop с именем файла.
import { isTauri } from '../bridge';

export interface FileDropHandlers {
  /** файлы над окном (true) или ушли/брошены (false) */
  hover(on: boolean): void;
  /** брошенные файлы: полные пути в Tauri, имена — в тестовой версии */
  drop(paths: string[]): void;
}

/** Подписка на перетаскивание файлов в окно. Возвращает отписку. */
export function onFileDrop(h: FileDropHandlers): () => void {
  if (isTauri) {
    let stop: (() => void) | null = null;
    let dead = false;
    void import('@tauri-apps/api/webview')
      .then(({ getCurrentWebview }) =>
        getCurrentWebview().onDragDropEvent((e) => {
          const p = e.payload;
          if (p.type === 'enter' || p.type === 'over') h.hover(true);
          else if (p.type === 'leave') h.hover(false);
          else if (p.type === 'drop') {
            h.hover(false);
            if (p.paths.length) h.drop(p.paths);
          }
        }),
      )
      .then((un) => (dead ? un() : (stop = un)))
      .catch(() => {});
    return () => {
      dead = true;
      stop?.();
    };
  }
  const over = (e: DragEvent) => {
    if (!e.dataTransfer?.types.includes('Files')) return;
    e.preventDefault();
    h.hover(true);
  };
  const leave = (e: DragEvent) => {
    if (!e.relatedTarget) h.hover(false);
  };
  const drop = (e: DragEvent) => {
    e.preventDefault();
    h.hover(false);
    const names = Array.from(e.dataTransfer?.files ?? []).map((f) => f.name);
    if (names.length) h.drop(names);
  };
  window.addEventListener('dragover', over);
  window.addEventListener('dragleave', leave);
  window.addEventListener('drop', drop);
  return () => {
    window.removeEventListener('dragover', over);
    window.removeEventListener('dragleave', leave);
    window.removeEventListener('drop', drop);
  };
}

/** Имя файла из пути (Windows и Unix). */
export const baseName = (p: string) => p.split(/[\\/]/).pop() ?? p;
