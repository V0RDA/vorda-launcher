// Волна 3: ошибки показываем только своему запуску.
// Ядро присылает launchId в событиях игры; пока не прислало — сверяем по сборке, которую запускали из этого окна.

/** Свой ли это запуск: есть launchId — только по нему; нет — по slug. */
export function isOwnLaunch(mine: ReadonlySet<string>, slug: string, launchId?: string | null): boolean {
  if (launchId) return mine.has(launchId);
  return mine.has(slug);
}
