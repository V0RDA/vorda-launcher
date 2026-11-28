// Включение и выключение модов с проверкой зависимостей и конфликтов (ТЗ §4.3).
import type { ContentItem, ToggleResult } from '../bridge/types';

export function toggleCheck(items: ContentItem[], id: string, on: boolean): ToggleResult {
  const item = items.find((i) => i.id === id);
  if (!item) return { ok: false, reason: 'requires', missing: [id] };
  const byId = new Map(items.map((i) => [i.id, i]));
  if (on) {
    const missing = item.requires.filter((r) => !byId.get(r)?.enabled);
    if (missing.length) return { ok: false, reason: 'requires', missing: missing.map((m) => byId.get(m)?.name ?? m) };
    const clash = items.filter((i) => i.enabled && (item.conflicts.includes(i.id) || i.conflicts.includes(item.id)));
    if (clash.length) return { ok: false, reason: 'conflict', with: clash.map((c) => c.name) };
  } else {
    const dependents = items.filter((i) => i.enabled && i.requires.includes(id));
    if (dependents.length) return { ok: false, reason: 'required_by', dependents: dependents.map((d) => d.name) };
  }
  return { ok: true, changed: [id] };
}

export function toggleMessage(r: ToggleResult): string {
  if (r.ok) return '';
  switch (r.reason) {
    case 'requires':
      return `Сначала включи: ${r.missing.join(', ')}`;
    case 'required_by':
      return `От него зависят: ${r.dependents.join(', ')}. Сначала выключи их.`;
    case 'conflict':
      return `Конфликтует с: ${r.with.join(', ')}. Включить можно что-то одно.`;
  }
}
