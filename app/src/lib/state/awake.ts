// «Не засыпать» свёрнутому лаунчеру (src-tauri/src/sleep.rs: asleep → dozing). Нужно тем, кто живёт в WebView во
// время игры: «Смотреть друга» (видео) и голосовой (звук, сигналинг). Флаг в ядре один, поэтому причины
// складываются здесь: голосовой закончился — лаунчер не уснёт, пока идёт показ, и наоборот.
const reasons = new Set<string>();
let sent: boolean | null = null;

export function keepAwake(reason: 'watch' | 'voice', on: boolean): Promise<void> {
  if (on) reasons.add(reason);
  else reasons.delete(reason);
  const want = reasons.size > 0;
  if (want === sent) return Promise.resolve();
  sent = want;
  if (typeof window === 'undefined' || !('__TAURI_INTERNALS__' in window)) return Promise.resolve();
  return import('@tauri-apps/api/core').then(({ invoke }) => invoke('watch_keep_awake', { on: want })).then(
    () => undefined,
    () => undefined,
  );
}

/** Для тестов. */
export const awakeReasons = () => [...reasons];
