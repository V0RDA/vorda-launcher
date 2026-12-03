// «Что поменялось» после правки проекта Genesis (владелец 29.11: «если человек внёс правку по персонажу, она должна
// сразу отображаться, что в нём поменялось»). Сравнивает две ревизии по разделам и id и пишет человеческие строки:
// «Шептун: здоровье 40 → 60», «+ светящиеся глаза», «цвет глаз #f4f2ee → #ff2a3a», «новая реплика в диалоге».
import type { Project } from './types';

export interface Change {
  /** ключ как у карточки (describe.ts → Obj.key), чтобы подсветить её */
  key: string;
  section: string;
  id: string;
  name: string;
  kind: 'added' | 'removed' | 'changed';
  lines: string[];
}

const SECTIONS: [keyof Project, string, string][] = [
  ['creatures', 'c', 'Существо'], ['npcs', 'n', 'Житель'], ['weapons', 'w', 'Оружие'], ['tools', 't', 'Инструмент'], ['armor', 'a', 'Броня'],
  ['items', 'i', 'Предмет'], ['blocks', 'b', 'Блок'], ['potions', 'p', 'Зелье'], ['materials', 'm', 'Материал'], ['cutscenes', 's', 'Катсцена'], ['sounds', 'z', 'Звук'],
  ['machines', 'm2', 'Автомат'], ['vehicles', 'v', 'Транспорт'], ['stats', 'h', 'Показатель'], ['screens', 'u', 'Окно'], ['events', 'e', 'Событие'],
];

const LABEL: Record<string, string> = {
  health: 'здоровье', damage: 'урон', speed: 'скорость', armor: 'броня', role: 'роль', lore: 'история', title: 'подпись', home: 'дом',
  'model.template': 'тело', 'model.scale': 'размер', 'model.colors.primary': 'основной цвет', 'model.colors.secondary': 'второй цвет',
  'model.colors.accent': 'акцент', 'model.colors.eyes': 'цвет глаз', 'behavior.ai': 'поведение', 'behavior.stalks': 'преследует',
  'behavior.vanishWhenSeen': 'исчезает под взглядом', 'behavior.avoidsLight': 'боится света', 'behavior.flies': 'летает',
  'spawn.weight': 'частота появления', 'spawn.light': 'свет для появления', 'spawn.time': 'время появления', 'boss.bar': 'цвет полосы босса', 'boss.music': 'музыка босса',
  'texture.colors.primary': 'цвет', 'texture.colors.secondary': 'второй цвет', 'texture.colors.accent': 'акцент', 'texture.glow': 'свечение', 'texture.shape': 'форма',
  'texture.pattern': 'узор', rarity: 'редкость', tier: 'тир', class: 'класс', material: 'материал', light: 'свет', hardness: 'прочность', color: 'цвет',
  'sounds.ambient': 'звук рядом', 'sounds.hurt': 'звук боли', 'sounds.death': 'звук смерти', 'sounds.attack': 'звук атаки', 'sounds.spawn': 'звук появления', 'sounds.phase': 'звук смены фазы', 'boss.title': 'фраза при появлении', 'boss.enrage': 'ярость в последней фазе', requiredTier: 'нужная кирка',
};
const FEATURE_RU: Record<string, string> = {
  horns: 'рога', antlers: 'ветвистые рога', crown: 'корона', hood: 'капюшон', mask: 'маска', glow_eyes: 'светящиеся глаза', extra_eyes: 'лишние глаза',
  tail: 'хвост', spikes: 'шипы', wings: 'крылья', long_arms: 'длинные руки', tentacles: 'щупальца', plates: 'пластины', beard: 'борода', cape: 'плащ', staff: 'посох',
};
const ROLE_RU: Record<string, string> = { passive: 'мирное', neutral: 'нейтральное', hostile: 'враждебное', boss: 'босс', companion: 'компаньон' };

const nameOf = (o: Record<string, unknown>) => {
  const n = o?.name as { ru?: string } | string | undefined;
  return (typeof n === 'string' ? n : n?.ru) || String(o?.id ?? '');
};
const show = (v: unknown, key: string): string => {
  if (v === undefined || v === null || v === '') return '—';
  if (typeof v === 'boolean') return v ? 'да' : 'нет';
  if (key === 'role') return ROLE_RU[String(v)] ?? String(v);
  if (typeof v === 'number') return String(Math.round(v * 100) / 100);
  const s = String(v);
  return s.length > 60 ? s.slice(0, 57) + '…' : s;
};
function leaves(o: unknown, prefix = '', out: Map<string, unknown> = new Map()): Map<string, unknown> {
  if (o && typeof o === 'object' && !Array.isArray(o)) {
    for (const [k, v] of Object.entries(o)) {
      if (k === 'geometry' || k === 'animations' || k === 'id') continue;
      leaves(v, prefix ? `${prefix}.${k}` : k, out);
    }
  } else out.set(prefix, o);
  return out;
}

function compare(a: Record<string, unknown>, b: Record<string, unknown>): string[] {
  const lines: string[] = [];
  if (nameOf(a) !== nameOf(b)) lines.push(`имя «${nameOf(a)}» → «${nameOf(b)}»`);
  // особенности модели — словами
  const fa = new Set((a.model as { features?: string[] } | undefined)?.features ?? []);
  const fb = new Set((b.model as { features?: string[] } | undefined)?.features ?? []);
  for (const f of fb) if (!fa.has(f)) lines.push(`+ ${FEATURE_RU[f] ?? f}`);
  for (const f of fa) if (!fb.has(f)) lines.push(`− ${FEATURE_RU[f] ?? f}`);
  // фазы босса, дроп, обмены, диалог — числом и смыслом
  const phases = (o: Record<string, unknown>) => ((o.boss as { phases?: unknown[] } | undefined)?.phases ?? []).length;
  if (phases(a) !== phases(b)) lines.push(`фаз босса ${phases(a)} → ${phases(b)}`);
  const atk = (o: Record<string, unknown>) => new Set(((o.boss as { phases?: { attacks?: string[] }[] } | undefined)?.phases ?? []).flatMap((p) => p.attacks ?? []));
  const aa = atk(a), ab = atk(b);
  const newAtk = [...ab].filter((x) => !aa.has(x)), goneAtk = [...aa].filter((x) => !ab.has(x));
  if (newAtk.length) lines.push(`новые атаки: ${newAtk.join(', ')}`);
  if (goneAtk.length) lines.push(`убраны атаки: ${goneAtk.join(', ')}`);
  const drops = (o: Record<string, unknown>) => ((o.drops as { item?: string }[] | undefined) ?? []).map((d) => d.item).filter(Boolean) as string[];
  const da = new Set(drops(a)), db = drops(b);
  for (const d of db) if (!da.has(d)) lines.push(`+ дроп «${d}»`);
  const nodes = (o: Record<string, unknown>) => Object.keys((o.dialog as { nodes?: Record<string, unknown> } | undefined)?.nodes ?? {}).length;
  if (nodes(a) !== nodes(b)) lines.push(`реплик в диалоге ${nodes(a)} → ${nodes(b)}`);
  else if (JSON.stringify(a.dialog ?? null) !== JSON.stringify(b.dialog ?? null)) lines.push('диалог переписан');
  const trades = (o: Record<string, unknown>) => ((o.trades as unknown[] | undefined) ?? []).length;
  if (trades(a) !== trades(b)) lines.push(`обменов ${trades(a)} → ${trades(b)}`);
  if (JSON.stringify(a.onHit ?? null) !== JSON.stringify(b.onHit ?? null)) lines.push('эффекты удара изменены');
  if (JSON.stringify(a.effects ?? null) !== JSON.stringify(b.effects ?? null)) lines.push('эффекты изменены');
  if (JSON.stringify(a.shots ?? null) !== JSON.stringify(b.shots ?? null)) lines.push('планы катсцены изменены');
  // остальные поля — «было → стало» по словарю подписей
  const la = leaves(a), lb = leaves(b);
  for (const [k, label] of Object.entries(LABEL)) {
    const x = la.get(k), y = lb.get(k);
    if (JSON.stringify(x) !== JSON.stringify(y) && (x !== undefined || y !== undefined)) lines.push(`${label}: ${show(x, k)} → ${show(y, k)}`);
  }
  return lines;
}

/** Изменения от ревизии a к ревизии b (новые сверху: сначала существа и жители — их правят чаще всего). */
export function diffProjects(a: Project | null, b: Project | null): Change[] {
  if (!a || !b) return [];
  const out: Change[] = [];
  for (const [sec, pre, label] of SECTIONS) {
    const A = new Map(((a[sec] as Record<string, unknown>[] | undefined) ?? []).map((o) => [String(o.id), o]));
    const B = new Map(((b[sec] as Record<string, unknown>[] | undefined) ?? []).map((o) => [String(o.id), o]));
    for (const [id, o] of B) {
      const old = A.get(id);
      if (!old) out.push({ key: `${pre}:${id}`, section: label, id, name: nameOf(o), kind: 'added', lines: [`${label.toLowerCase()} добавлен${label === 'Броня' || label === 'Катсцена' ? 'а' : ''}`] });
      else if (JSON.stringify(old) !== JSON.stringify(o)) {
        const lines = compare(old, o);
        out.push({ key: `${pre}:${id}`, section: label, id, name: nameOf(o), kind: 'changed', lines: lines.length ? lines.slice(0, 8) : ['детали уточнены'] });
      }
    }
    for (const [id, o] of A) if (!B.has(id)) out.push({ key: `${pre}:${id}`, section: label, id, name: nameOf(o), kind: 'removed', lines: ['убран из проекта'] });
  }
  if (JSON.stringify(a.atmosphere ?? null) !== JSON.stringify(b.atmosphere ?? null)) out.push({ key: 'atmosphere', section: 'Атмосфера', id: 'atmosphere', name: 'Атмосфера', kind: 'changed', lines: ['туман, звуки и пугалки обновлены'] });
  if (a.name !== b.name) out.unshift({ key: 'project', section: 'Проект', id: b.id, name: b.name, kind: 'changed', lines: [`название «${a.name}» → «${b.name}»`] });
  return out;
}
