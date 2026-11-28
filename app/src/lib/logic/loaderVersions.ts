// Список версий загрузчика (BRIDGE loader_version_list): по умолчанию — рекомендуемая,
// метки «рекомендуемая / последняя / бета», бета скрыта за переключателем, поиск по номеру.

export interface LoaderVersion {
  id: string;
  recommended: boolean;
  latest: boolean;
  stable: boolean;
}

export function visibleVersions(list: LoaderVersion[], opts: { beta: boolean; query: string }, keep: string | null = null): LoaderVersion[] {
  const q = opts.query.trim().toLowerCase();
  return list.filter((v) => v.id === keep || ((opts.beta || v.stable) && (!q || v.id.toLowerCase().includes(q))));
}

/** Рекомендуемая; если ядро её не отметило — последняя стабильная; иначе первая в списке. */
export function defaultVersion(list: LoaderVersion[]): string | null {
  return (list.find((v) => v.recommended) ?? list.find((v) => v.stable && v.latest) ?? list.find((v) => v.stable) ?? list[0])?.id ?? null;
}

export function versionTags(v: LoaderVersion): string[] {
  const t: string[] = [];
  if (v.recommended) t.push('рекомендуемая');
  if (v.latest) t.push('последняя');
  if (!v.stable) t.push('бета');
  return t;
}

export function versionLabel(v: LoaderVersion): string {
  const t = versionTags(v);
  return t.length ? `${v.id} — ${t.join(', ')}` : v.id;
}

export const betaCount = (list: LoaderVersion[]) => list.filter((v) => !v.stable).length;
