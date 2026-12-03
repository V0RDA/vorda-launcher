// Превью «Вот что будет создано»: объекты проекта → карточки (иконка, подпись особенности, полосы рядом с ванилью).
import type { Project, Effect, Tex, GCreature, GNpc, Genre } from './types';

export const EFFECT_RU: Record<string, string> = {
  night_vision: 'Ночное зрение', speed: 'Скорость', regeneration: 'Регенерация', resistance: 'Сопротивление', fire_resistance: 'Огнестойкость',
  invisibility: 'Невидимость', slow_falling: 'Плавное падение', instant_damage: 'Урон', instant_health: 'Исцеление', strength: 'Сила', jump_boost: 'Прыгучесть',
  water_breathing: 'Подводное дыхание', haste: 'Спешка', absorption: 'Поглощение', luck: 'Удача', poison: 'Отравление', weakness: 'Слабость',
  slowness: 'Медлительность', darkness: 'Тьма', blindness: 'Слепота', wither: 'Иссушение', glowing: 'Свечение', levitation: 'Левитация',
  saturation: 'Насыщение', health_boost: 'Прилив здоровья', nausea: 'Тошнота', hunger: 'Голод', mining_fatigue: 'Усталость', conduit_power: 'Сила источника',
};
const num = (v: number) => String(+v.toFixed(1)).replace('.', ',');
const pct = (v?: number) => (v ? Math.round(v * 100) + ' %' : '');

export function effectText(e: Effect): string | null {
  const ch = e.chance ? ' · ' + pct(e.chance) : '', cd = e.cooldownSec ? ` · раз в ${e.cooldownSec} с` : '';
  switch (e.type) {
    case 'lightning': return 'Молния' + ch + cd;
    case 'freeze': return `Заморозка ${e.seconds ?? 2} с` + ch;
    case 'ignite': return `Поджог ${e.seconds ?? 3} с` + ch;
    case 'lifesteal': return `Вампиризм +${e.amount ?? 1}` + ch;
    case 'bonus_damage': return `+${e.amount ?? 2} урона по тварям тьмы`;
    case 'knockback': return 'Отбрасывание';
    case 'launch': return 'Подбрасывает';
    case 'area_damage': return `Удар по площади r${e.radius ?? 2}`;
    case 'explosion': return 'Взрыв без разрушений' + ch;
    case 'heal': return `Лечит ${e.amount ?? 2}`;
    case 'autosmelt': return 'Автоплавка' + ch;
    case 'bonus_drop': return 'Больше добычи' + ch;
    case 'confetti': return 'Конфетти';
    case 'title': return 'Надпись на экране';
    case 'event': return 'Запускает событие';
    case 'screen': return 'Открывает окно';
    case 'stat': return `Показатель ${(e as { amount?: number }).amount && (e as { amount?: number }).amount! > 0 ? '+' : ''}${(e as { amount?: number }).amount ?? 0}`;
    case 'potion': return (EFFECT_RU[e.effect ?? ''] ?? e.effect ?? 'Эффект') + (e.level && e.level > 1 ? ' ' + 'I'.repeat(Math.min(3, e.level)) : '') + (e.seconds ? ` ${e.seconds >= 60 ? Math.round(e.seconds / 60) + ' мин' : e.seconds + ' с'}` : '');
    default: return null;
  }
}

export interface Stat { label: string; value: number; max: number; ref?: number; refLabel?: string; unit?: string }
export interface Obj {
  key: string; group: Group; id: string; name: string; sub: string; tier?: number; rarity?: string;
  tex?: Tex; kind?: string; block?: { kind?: string; color?: string; accent?: string; id?: string };
  stats?: Stat[]; chips?: string[]; creature?: GCreature; npc?: GNpc;
}
export type Group = 'gear' | 'items' | 'blocks' | 'potions' | 'creatures' | 'npcs' | 'play';
export const GROUP_RU: Record<Group, string> = { gear: 'Снаряжение', items: 'Предметы и еда', blocks: 'Блоки и руды', potions: 'Зелья', creatures: 'Существа и боссы', npcs: 'Жители', play: 'Механики' };
const VEHICLE_RU: Record<string, string> = { car: 'Машина', hover: 'Ховерборд', plane: 'Самолёт', rocket: 'Ракета' };
const TRIGGER_RU: Record<string, string> = { random: 'случайно', night: 'ночью', join: 'при входе', use: 'по предмету или кнопке' };
const ACTION_RU: Record<string, string> = { title: 'надпись', sound: 'звук', particles: 'частицы', spawn: 'призыв', item_rain: 'дождь из предметов', potion: 'эффект', launch: 'подбрасывает', scare: 'пугалка', confetti: 'конфетти', shake: 'тряска', stat: 'показатель', cutscene: 'катсцена' };
const refName = (ref: string | undefined) => String(ref ?? '').replace('minecraft:', '').replace(/_/g, ' ');
const MAT_TIER: Record<string, number> = { 'minecraft:wood': 0, 'minecraft:stone': 1, 'minecraft:iron': 2, 'minecraft:gold': 2, 'minecraft:diamond': 3, 'minecraft:netherite': 4 };
const PIECE_RU: Record<string, string> = { helmet: 'Шлем', chestplate: 'Нагрудник', leggings: 'Поножи', boots: 'Ботинки' };
const ROLE_RU: Record<string, string> = { passive: 'Мирное', neutral: 'Нейтральное', hostile: 'Враждебное', boss: 'Босс', companion: 'Компаньон' };

/** Текстура 1.0 (colors.primary) и 2.0-мока (color) → то, что рисует art.mjs. */
export function texOf(t: Tex | undefined, fallback?: string): Tex {
  return { ...t, shape: t?.shape && t.shape !== 'auto' ? t.shape : undefined, color: t?.color ?? t?.colors?.primary ?? fallback, secondary: t?.secondary ?? t?.colors?.secondary };
}
const BLOCK_PATTERN: Record<string, string> = { simple: 'stone', ore: 'deepslate_ore', storage: 'storage', lamp: 'lamp', pillar: 'pillar' };

export function objects(p: Project): Obj[] {
  const out: Obj[] = [];
  const matTier = (m: string) => p.materials?.find((x) => x.id === m)?.tier ?? MAT_TIER[m] ?? 2;
  const matColor = (m: string) => { const c = p.materials?.find((x) => x.id === m)?.colors as unknown; return Array.isArray(c) ? (c[0] as string) : (c as { primary?: string } | undefined)?.primary; };
  for (const w of p.weapons ?? []) {
    const t = w.tier ?? matTier(w.material), dmg = w.damage ?? [4, 5, 6, 7, 8, 9][t], spd = w.attackSpeed ?? 1.6;
    out.push({ key: 'w:' + w.id, group: 'gear', id: w.id, name: w.name.ru, tier: t, rarity: w.rarity, tex: { ...texOf(w.texture, matColor(w.material)), shape: texOf(w.texture).shape ?? w.class }, kind: w.class,
      sub: (w.onHit ?? []).map(effectText).filter(Boolean).join(' · ') || 'Оружие ближнего боя',
      stats: [
        { label: 'Урон', value: dmg, max: 14, ref: 8, refLabel: 'незерит' },
        { label: 'Скорость', value: spd, max: 4, ref: 1.6, refLabel: 'меч' },
        { label: 'Урон в секунду', value: +(dmg * spd).toFixed(1), max: 24, ref: 12.8, refLabel: 'незерит' },
      ] });
  }
  for (const t of p.tools ?? []) {
    const tier = t.tier ?? matTier(t.material);
    out.push({ key: 't:' + t.id, group: 'gear', id: t.id, name: t.name.ru, tier, tex: { ...texOf(t.texture, matColor(t.material)), shape: texOf(t.texture).shape ?? t.class }, kind: t.class,
      sub: (t.onMine ?? []).map(effectText).filter(Boolean).join(' · ') || 'Копает как ' + ['дерево', 'камень', 'железо', 'алмаз', 'незерит', 'выше незерита'][tier],
      stats: [{ label: 'Скорость копания', value: t.miningSpeed ?? [2, 4, 6, 8, 9, 10][tier], max: 14, ref: 9, refLabel: 'незерит' }] });
  }
  for (const a of p.armor ?? []) {
    const tier = a.tier ?? matTier(a.material), def = a.defense ?? [3, 7, 5, 3];
    a.pieces.forEach((pc, i) => out.push({ key: 'a:' + a.id + pc, group: 'gear', id: a.id + '_' + pc, name: PIECE_RU[pc] + ': ' + a.name.ru.replace(/^Доспех: /, '').toLowerCase(), tier, tex: { ...texOf(a.texture, matColor(a.material)), shape: pc }, kind: pc,
      sub: a.setBonus ? `Комплект ×${a.setBonus.requires}: ` + a.setBonus.effects.map(effectText).filter(Boolean).join(', ') : 'Броня',
      stats: [{ label: 'Защита', value: def[['helmet', 'chestplate', 'leggings', 'boots'].indexOf(pc)] ?? def[i] ?? 3, max: 10, ref: [3, 8, 6, 3][['helmet', 'chestplate', 'leggings', 'boots'].indexOf(pc)], refLabel: 'незерит' }] }));
  }
  for (const it of p.items ?? []) {
    const eff = it.food?.effects ?? it.use?.effects ?? [];
    out.push({ key: 'i:' + it.id, group: 'items', id: it.id, name: it.name.ru, rarity: it.rarity, tex: texOf(it.texture), kind: it.kind === 'material' ? 'ingot' : it.kind === 'food' ? 'food' : it.kind,
      sub: it.food ? `Сытость ${it.food.nutrition}` + (eff.length ? ' · ' + eff.map(effectText).filter(Boolean).join(', ') : '') : it.use ? eff.map(effectText).filter(Boolean).join(', ') + ` · перезарядка ${it.use.cooldownSec} с` : it.lore?.[0] ?? ({ material: 'Материал', trophy: 'Трофей', misc: 'Предмет', consumable: 'Расходник', food: 'Еда' } as Record<string, string>)[it.kind] });
  }
  for (const b of p.blocks ?? []) {
    const g = b.generation;
    out.push({ key: 'b:' + b.id, group: 'blocks', id: b.id, name: b.name.ru, block: { kind: b.texture?.pattern ?? b.texture?.kind ?? BLOCK_PATTERN[b.kind] ?? 'stone', color: b.texture?.colors?.primary ?? b.texture?.color ?? matColor(String((b as { material?: string }).material ?? '')) ?? '#8a8f98', accent: b.texture?.colors?.accent ?? b.texture?.accent, id: b.id },
      sub: g ? `Жилы по ${g.veinSize} · высота ${g.yMin}…${g.yMax}` : b.light ? `Свет ${b.light}` : b.kind === 'storage' ? 'Блок из 9 слитков' : 'Строительный блок' });
  }
  for (const po of p.potions ?? []) {
    out.push({ key: 'p:' + po.id, group: 'potions', id: po.id, name: po.name.ru, tex: { shape: 'potion', color: '#c8d8e8', liquid: po.color, glow: true }, kind: 'potion',
      sub: po.effects.map((e) => effectText({ type: 'potion', ...e })).join(', ') + (po.splash ? ' · взрывное' : ''),
      chips: po.brewing ? ['Варится: ' + po.brewing.ingredient.replace('minecraft:', '').replace(/_/g, ' ')] : [] });
  }
  for (const c of p.creatures ?? []) {
    out.push({ key: 'c:' + c.id, group: 'creatures', id: c.id, name: c.name.ru, creature: c, sub: c.lore ?? ROLE_RU[c.role],
      chips: [ROLE_RU[c.role], `${c.health} ❤`, c.damage ? `${c.damage} урона` : '', c.boss ? `${c.boss.phases.length} фазы` : '', c.behavior?.vanishWhenSeen ? 'исчезает, если смотреть' : '', c.behavior?.avoidsLight ? 'боится света' : ''].filter(Boolean) as string[],
      stats: [{ label: 'Здоровье', value: c.health, max: c.role === 'boss' ? 600 : 100, ref: c.role === 'boss' ? 300 : 20, refLabel: c.role === 'boss' ? 'Иссушитель' : 'зомби' }] });
  }
  // 29.11: механики — автоматы (шансы рулетки), транспорт (3D-модель), показатели HUD, окна, события
  for (const m of p.machines ?? []) {
    const e = m.entries[0], sum = (e?.outcomes ?? []).reduce((a, o) => a + o.weight, 0) || 1;
    const best = [...(e?.outcomes ?? [])].sort((a, b) => b.weight - a.weight)[0];
    out.push({ key: 'm2:' + m.id, group: 'play', id: m.id, name: m.name.ru, kind: 'machine',
      block: { kind: m.texture?.pattern ?? 'storage', color: m.texture?.colors?.primary ?? '#3a3f4b', accent: m.texture?.colors?.accent ?? '#ffcb45', id: m.id },
      sub: (m.kind === 'upgrader' ? 'Апгрейдер с рулеткой' : 'Лутбокс') + (m.cost ? ` · ${m.cost.count} × ${refName(m.cost.item)}` : ''),
      chips: (e?.outcomes ?? []).slice(0, 5).map((o) => `${o.label ?? (o.result ? refName(o.result) : o.lose ? 'Сгорел' : 'Без изменений')} ${Math.round((o.weight / sum) * 100)} %`),
      stats: best ? [{ label: 'Самый частый исход', value: Math.round((best.weight / sum) * 100), max: 100, unit: '%' }] : undefined });
  }
  for (const v of p.vehicles ?? []) {
    out.push({ key: 'v:' + v.id, group: 'play', id: v.id, name: v.name.ru, creature: v as unknown as GCreature, sub: v.lore?.[0] ?? VEHICLE_RU[v.kind],
      chips: [VEHICLE_RU[v.kind], v.kind === 'rocket' ? `взлёт на ${v.height ?? 64} бл.` : '', v.fuel ? `топливо: ${v.fuel.count} × ${refName(v.fuel.item)}` : ''].filter(Boolean),
      stats: [{ label: 'Скорость, блоков/с', value: +((v.speed ?? 0.5) * 20).toFixed(1), max: 30, ref: 5.6, refLabel: 'бег' }] });
  }
  for (const st of p.stats ?? []) out.push({ key: 'h:' + st.id, group: 'play', id: st.id, name: st.name.ru, kind: 'stat', tex: { shape: 'orb', color: st.color, glow: true },
    sub: `Полоска в HUD, 0…${st.max}` + (st.regenPerSec ? ` · ${st.regenPerSec > 0 ? '+' : ''}${st.regenPerSec} в секунду` : ''),
    chips: [st.onEmpty?.length ? 'на нуле — последствия' : '', st.onFull?.length ? 'на максимуме — бонус' : ''].filter(Boolean) });
  for (const sc of p.screens ?? []) out.push({ key: 'u:' + sc.id, group: 'play', id: sc.id, name: sc.title, kind: 'screen', tex: { shape: 'scroll', color: sc.color ?? '#ffcb45' },
    sub: sc.text ?? 'Своё окно', chips: (sc.buttons ?? []).map((b) => b.label) });
  for (const ev of p.events ?? []) out.push({ key: 'e:' + ev.id, group: 'play', id: ev.id, name: ev.name.ru, kind: 'event', tex: { shape: 'totem', color: '#ff8fcf', glow: true },
    sub: 'Событие ' + (TRIGGER_RU[ev.trigger.type] ?? '') + (ev.trigger.chancePerMinute ? ` · ${(ev.trigger.chancePerMinute * 100).toFixed(1).replace('.', ',')} % в минуту` : ''),
    chips: ev.actions.map((a) => ACTION_RU[a.type] ?? a.type) });
  for (const n of p.npcs ?? []) out.push({ key: 'n:' + n.id, group: 'npcs', id: n.id, name: n.name.ru, npc: n, sub: n.title ?? 'Житель', chips: [Object.keys(n.dialog.nodes).length + ' реплик', n.trades?.length ? n.trades.length + ' обмена' : ''].filter(Boolean) });
  return out;
}

/** Главный герой превью: босс → существо → NPC → оружие → предмет. */
export function heroOf(p: Project): { creature?: GCreature | GNpc; tex?: Tex; kind?: string; tier?: number } {
  const boss = p.creatures?.find((c) => c.role === 'boss');
  if (boss) return { creature: boss };
  if (p.creatures?.length) return { creature: p.creatures[0] };
  if (p.npcs?.length) return { creature: p.npcs[0] };
  const w = p.weapons?.[0];
  if (w) return { tex: { ...texOf(w.texture), shape: texOf(w.texture).shape ?? w.class }, kind: w.class, tier: w.tier };
  const i = p.items?.[0];
  return { tex: i?.texture ? texOf(i.texture) : { shape: 'orb' }, kind: i?.kind, tier: 2 };
}

export const GENRE_RU: Record<Genre, string> = { adventure: 'Приключение', horror: 'Хоррор', magic: 'Магия', tech: 'Техника', survival: 'Выживание', fantasy: 'Фэнтези' };

export function summary(p: Project): string[] {
  const c = (n: number | undefined, one: string, few: string, many: string) => {
    if (!n) return '';
    const m10 = n % 10, m100 = n % 100;
    return n + ' ' + (m10 === 1 && m100 !== 11 ? one : m10 >= 2 && m10 <= 4 && (m100 < 12 || m100 > 14) ? few : many);
  };
  const bosses = (p.creatures ?? []).filter((x) => x.role === 'boss').length;
  const items = (p.items?.length ?? 0) + (p.weapons?.length ?? 0) + (p.tools?.length ?? 0) + (p.armor ?? []).reduce((n, a) => n + a.pieces.length, 0);
  return [
    c(items, 'предмет', 'предмета', 'предметов'), c(p.blocks?.length, 'блок', 'блока', 'блоков'), c(p.potions?.length, 'зелье', 'зелья', 'зелий'),
    c((p.creatures?.length ?? 0) - bosses, 'существо', 'существа', 'существ'), c(bosses, 'босс', 'босса', 'боссов'), c(p.npcs?.length, 'NPC', 'NPC', 'NPC'),
    c(p.cutscenes?.length, 'катсцена', 'катсцены', 'катсцен'), c(p.sounds?.length, 'звук', 'звука', 'звуков'),
    c(p.machines?.length, 'автомат', 'автомата', 'автоматов'), c(p.vehicles?.length, 'транспорт', 'транспорта', 'транспорта'),
    c(p.stats?.length, 'полоска HUD', 'полоски HUD', 'полосок HUD'), c(p.screens?.length, 'окно', 'окна', 'окон'), c(p.events?.length, 'событие', 'события', 'событий'),
  ].filter(Boolean);
}
export { num, pct };
