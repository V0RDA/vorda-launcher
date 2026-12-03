import { describe, expect, it } from 'vitest';
import type { ContentHit, ContentPlan, PlanItem } from '../bridge/content';
import { mockCompat, plain } from '../bridge/content-mock';
import {
  ago, buildAction, cartReplace, replacements, decodeEntities, isRussian, projectRu, ruLine, cartAdd, cartFromHit, cartRemove, cartRemoveSet, cartSignature, cartSummary, compatBadge, formatCount, formatSize,
  planBadge, planFor, plural, unfitKeys, versionRange, type CartItem,
} from './logic';

const hit = (key: string, kind: ContentHit['kind'] = 'mod'): ContentHit => ({
  key, kind, title: key, summary: '', authors: [], icon: null, downloads: 0, updated: null, categories: [], loaders: [], gameVersions: [],
  sources: [], compat: null, clientSide: null, serverSide: null,
});
const item = (key: string, status: PlanItem['status'], install = status !== 'no'): PlanItem => ({
  key, title: key, kind: 'mod', status, reason: '', requiredBy: [], version: null, fileName: null, size: 1024 * 1024, source: 'modrinth', install,
});
const plan = (items: PlanItem[], added: PlanItem[] = []): ContentPlan => ({
  items, added, sizeBytes: [...items, ...added].filter((i) => i.install).reduce((s, i) => s + i.size, 0), ok: !items.some((i) => i.status === 'no'),
  message: '', install: [...added, ...items].filter((i) => i.install).map((i) => ({ key: i.key, kind: i.kind })),
});

describe('корзина', () => {
  it('добавляет без дублей и убирает по ключу и по набору', () => {
    let cart: CartItem[] = [];
    cart = cartAdd(cart, [cartFromHit(hit('mr:a')), cartFromHit(hit('mr:b'))]);
    cart = cartAdd(cart, [cartFromHit(hit('mr:a')), { key: 'mr:c', kind: 'mod', title: 'C', icon: null, from: 'optimization' }]);
    expect(cart.map((c) => c.key)).toEqual(['mr:a', 'mr:b', 'mr:c']);
    expect(cartRemove(cart, ['mr:b']).map((c) => c.key)).toEqual(['mr:a', 'mr:c']);
    expect(cartRemoveSet(cart, 'optimization').map((c) => c.key)).toEqual(['mr:a', 'mr:b']);
    expect(cartSignature(cart)).toBe('mod:mr:a|mod:mr:b|mod:mr:c');
  });

  it('итог считает типы, зависимости и размер с правильными окончаниями', () => {
    const cart: CartItem[] = [
      ...['a', 'b', 'c', 'd', 'e'].map((k) => cartFromHit(hit(`mr:${k}`))),
      cartFromHit(hit('mr:s', 'shader')),
    ];
    expect(cartSummary([], null)).toMatch(/пусто/);
    expect(cartSummary(cart, null)).toBe('5 модов, 1 шейдер');
    const p = plan(cart.map((c) => item(c.key, 'ok')), [item('mr:dep', 'dependency'), item('mr:dep2', 'dependency')]);
    expect(cartSummary(cart, p)).toBe('5 модов, 1 шейдер + 2 нужных мода · ≈ 8,0 МБ');
  });

  it('кнопка «Собрать»: проверка, неподходящие, офлайн', () => {
    const cart = [cartFromHit(hit('mr:a')), cartFromHit(hit('mr:b'))];
    expect(buildAction([], null, false, false).enabled).toBe(false);
    expect(buildAction(cart, null, true, false).label).toMatch(/Проверяем/);
    const bad = plan([item('mr:a', 'ok'), item('mr:b', 'no')]);
    expect(unfitKeys(cart, bad)).toEqual(['mr:b']);
    expect(buildAction(cart, bad, false, false)).toEqual({ label: 'Убрать неподходящие (1)', enabled: true, fix: true });
    const good = plan([item('mr:a', 'ok'), item('mr:b', 'present', false)], [item('mr:dep', 'dependency')]);
    expect(buildAction(cart, good, false, false)).toEqual({ label: 'Собрать · 2 позиции', enabled: true, fix: false });
    expect(buildAction(cart, good, false, true).enabled).toBe(false);
  });

  it('позиция корзины находит свою строку плана даже после смены slug на id', () => {
    const cart = [cartFromHit(hit('mr:sodium'))];
    const p = plan([item('mr:AANobbMI', 'ok')]);
    expect(planFor(cart[0], p, 0)?.key).toBe('mr:AANobbMI');
    expect(planFor(cart[0], null, 0)).toBeNull();
  });
});

describe('подписи', () => {
  it('числа, размеры, даты, склонения', () => {
    expect(formatCount(950)).toBe('950');
    expect(formatCount(1234)).toBe('1,2 тыс.');
    expect(formatCount(15_600_000)).toBe('15,6 млн');
    expect(formatCount(412_345_678)).toBe('412 млн');
    expect(formatSize(0)).toBe('—');
    expect(formatSize(86 * 1024 * 1024)).toBe('86 МБ');
    expect(formatSize(3 * 1024 ** 3)).toBe('3,0 ГБ');
    const now = Date.parse('2026-11-20T12:00:00Z');
    expect(ago('2026-11-20T08:00:00Z', now)).toBe('сегодня');
    expect(ago('2026-11-17T12:00:00Z', now)).toBe('3 дня назад');
    expect(ago('2026-05-20T12:00:00Z', now)).toBe('6 месяцев назад');
    expect(ago('2024-01-01T00:00:00Z', now)).toBe('2 года назад');
    expect(ago(null, now)).toBe('');
    expect(plural(21, 'мод', 'мода', 'модов')).toBe('21 мод');
    expect(plural(12, 'мод', 'мода', 'модов')).toBe('12 модов');
    expect(versionRange(['1.20.1', '1.16.5', '1.21.1', '24w10a', '1.9'])).toBe('1.9 – 1.21.1');
    expect(versionRange(['1.20.1'])).toBe('1.20.1');
  });

  it('бейджи совместимости и плана', () => {
    expect(compatBadge(null)).toBeNull();
    expect(compatBadge({ status: 'no', reason: 'x', needs: [] })?.cls).toBe('bad');
    expect(compatBadge({ status: 'needs', reason: 'Нужен Iris — добавим сами', needs: ['iris'] })?.label).toBe('Нужен Iris — добавим сами');
    expect(planBadge('dependency').label).toBe('Нужен для работы — добавим сами');
    expect(planBadge('present').cls).toBe('mute');
  });
});

describe('русская строка вместо текста автора', () => {
  it('своё русское описание оставляем, иностранное — заменяем типом и темами', () => {
    expect(isRussian('Оптимизация рендера для слабых ПК')).toBe(true);
    expect(isRussian('The fastest rendering mod')).toBe(false);
    expect(isRussian('高性能渲染')).toBe(false);
    const base = { kind: 'mod' as const, loaders: ['fabric'], categories: ['optimization', 'utility'] };
    expect(ruLine({ ...base, summary: 'The fastest rendering mod' })).toBe('Мод: оптимизация, удобства');
    expect(ruLine({ ...base, summary: 'Быстрый рендер' })).toBe('Быстрый рендер');
    expect(ruLine({ ...base, summary: 'x', summaryRu: 'Ускоряет игру' })).toBe('Ускоряет игру');
    expect(ruLine({ kind: 'datapack', summary: '新的生物群系', loaders: [], categories: [] })).toBe('Дополнение к миру');
  });
});

describe('мок каталога (браузерное превью)', () => {
  it('плагин в сборку — только с версией-модом, моды — не на сервер плагинов', () => {
    const t = { minecraft: '1.21.1', loader: 'fabric' };
    expect(mockCompat('plugin', ['paper'], ['1.21.1'], t)?.status).toBe('no');
    expect(mockCompat('plugin', ['paper', 'fabric'], ['1.21.1'], t)?.status).toBe('ok');
    expect(mockCompat('mod', ['fabric'], ['1.21.1'], { minecraft: '1.21.1', loader: 'paper' })?.status).toBe('no');
    expect(mockCompat('plugin', ['spigot'], ['1.21.1'], { minecraft: '1.21.1', loader: 'paper' })?.status).toBe('ok');
    expect(mockCompat('mod', ['fabric'], ['1.21.1'], { minecraft: '1.21.1', loader: 'quilt' })?.status).toBe('ok');
    expect(mockCompat('shader', ['iris'], [], { minecraft: '1.20.1', loader: 'forge' })?.needs).toEqual(['oculus']);
    // 03.12: нет Iris/Oculus — шейдеры через OptiFine; включён — подходит сразу
    expect(mockCompat('shader', ['iris', 'optifine'], [], { minecraft: '1.12.2', loader: 'forge' })?.needs).toEqual(['optifine']);
    expect(mockCompat('shader', ['optifine'], [], { minecraft: '1.20.1', loader: 'vanilla', optifine: true })?.status).toBe('ok');
    expect(mockCompat('shader', ['iris'], [], { minecraft: '1.12.2', loader: 'forge' })?.status).toBe('no');
    expect(plain('# T\n**b** [link](https://x) ![i](y)')).toBe('T\nb link');
  });
});

describe('страница проекта по-русски (catalog 24.11)', () => {
  it('HTML-сущности текста автора раскодируются, мок не ломает &#183;', () => {
    expect(decodeEntities('a&nbsp;b &#183; c &#xB7; d&mdash;e &chips; &#0;')).toBe('a b · c · d—e &chips; &#0;');
    expect(plain('Kyrinon &#183; niraami')).toBe('Kyrinon · niraami');
  });
  it('русская строка: у проекта → из карточки поиска → русский текст автора → по темам; без тем — нет', () => {
    const p = { kind: 'mod' as const, summary: 'Rotational power', categories: ['technology'], loaders: [], summaryRu: null };
    expect(projectRu({ ...p, summaryRu: 'Своё' }, 'Из поиска')).toBe('Своё');
    expect(projectRu(p, 'Механизмы на вращении')).toBe('Механизмы на вращении');
    expect(projectRu({ ...p, summary: 'Механизмы и поезда' })).toBe('Механизмы и поезда');
    expect(projectRu(p)).toMatch(/^Мод: /);
    expect(projectRu({ ...p, categories: [] })).toBeNull();
  });
});

describe('равноценная замена вместо отказа (владелец 27.11)', () => {
  it('неподходящий мод с аналогом заменяется на том же месте; кнопка говорит «Заменить»', () => {
    const cart = [
      { key: 'mr:jei', kind: 'mod' as const, title: 'JEI', icon: null, from: 'search' },
      { key: 'mr:old', kind: 'mod' as const, title: 'Old', icon: null, from: 'search' },
      { key: 'mr:ok', kind: 'mod' as const, title: 'Ok', icon: null, from: 'set' },
    ];
    const item = (key: string, status: 'ok' | 'no', alternative?: { key: string; title: string; version: string | null }) =>
      ({ key, title: key, kind: 'mod', status, reason: '', requiredBy: [], version: null, fileName: null, size: 0, source: 'modrinth', install: status === 'ok', alternative }) as PlanItem;
    const plan = { items: [item('mr:jei', 'no', { key: 'mr:EMI', title: 'EMI', version: '1.1' }), item('mr:old', 'no'), item('mr:ok', 'ok')], added: [], sizeBytes: 0, ok: false, message: '', install: [] } as ContentPlan;
    const reps = replacements(cart, plan);
    expect(reps).toEqual([{ key: 'mr:jei', alt: { key: 'mr:EMI', title: 'EMI', version: '1.1' } }]);
    expect(cartReplace(cart, reps).map((c) => c.key)).toEqual(['mr:EMI', 'mr:old', 'mr:ok']);
    expect(buildAction(cart, plan, false, false).label).toBe('Заменить 1, убрать 1');
    const onlyAlt = { ...plan, items: [plan.items[0], item('mr:old', 'ok'), plan.items[2]] };
    expect(buildAction(cart, onlyAlt, false, false).label).toBe('Заменить неподходящие (1)');
    // аналог уже в корзине — оригинал просто уходит, дубля нет
    expect(cartReplace([...cart, { key: 'mr:EMI', kind: 'mod', title: 'EMI', icon: null, from: 'search' }], reps).map((c) => c.key)).toEqual(['mr:old', 'mr:ok', 'mr:EMI']);
  });
});
