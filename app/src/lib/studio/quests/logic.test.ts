import { describe, expect, it } from 'vitest';
import { autoLayout, canLink, changeCount, checkBook, cloneQuest, count, itemVerdict, itemsToConfirm, newQuest, questMarks, questName, removeQuest, plain } from './logic';
import { createMock } from './mock';
import type { Book, Chapter, Quest } from './types';

const quest = (id: string, deps: string[] = [], item = 'minecraft:stone', rewards = true): Quest => ({
  id,
  x: 0,
  y: 0,
  size: 1,
  shape: '',
  title: '',
  subtitle: '',
  description: [],
  deps,
  icon: null,
  optional: false,
  hideLines: false,
  tasks: [{ id: `${id}T`, type: 'item', item: { id: item, count: 1 }, count: 1, target: '', title: '' }],
  rewards: rewards ? [{ id: `${id}R`, type: 'xp', item: null, count: 10, command: '', table: '', title: '' }] : [],
});

const book = (quests: Quest[], more: Chapter[] = []): Book => ({
  format: 'snbt',
  readOnly: null,
  version: 13,
  langMode: 'inline',
  lang: 'en_us',
  languages: ['en_us'],
  itemStyle: 'plain',
  title: '',
  defaultShape: 'circle',
  groups: [],
  chapters: [{ id: 'C1', filename: 'a', title: 'A', subtitle: [], group: '', icon: null, order: 0, defaultShape: '', quests }, ...more],
  tables: [],
  revs: {},
  problems: [],
});

describe('проверка книги', () => {
  it('находит цикл и всё, что за ним не открыть', () => {
    const b = book([quest('A', ['C']), quest('B', ['A']), quest('C', ['B']), quest('D', ['C']), quest('E')]);
    const issues = checkBook(b, ['minecraft']);
    const cyc = issues.find((i) => i.kind === 'cycle')!;
    expect(cyc.level).toBe('error');
    expect(cyc.quests.sort()).toEqual(['A', 'B', 'C']);
    expect(cyc.text).toContain('ещё 1 после них');
    expect(issues.some((i) => i.kind === 'missing-dep')).toBe(false);
  });

  it('квест, ждущий сам себя, и связь с удалённым квестом', () => {
    const issues = checkBook(book([quest('A', ['A']), quest('B', ['ZZZ'])]), ['minecraft']);
    expect(issues.find((i) => i.kind === 'cycle')!.text).toContain('ждёт сам себя');
    expect(issues.find((i) => i.kind === 'missing-dep')!.quests).toEqual(['B']);
  });

  it('предметы из модов, которых нет, плохие id, повторы, пустые награды', () => {
    const a = quest('A', [], 'thermal:copper_gear');
    const b = quest('B', [], 'Not An Id');
    const c = quest('C', [], 'minecraft:stone', false);
    const copy = quest('A', [], 'minecraft:stone');
    const issues = checkBook(book([a, b, c], [{ id: 'C2', filename: 'b', title: 'B', subtitle: [], group: '', icon: null, order: 1, defaultShape: '', quests: [copy] }]), ['minecraft', 'create']);
    const mm = issues.find((i) => i.kind === 'missing-mod')!;
    expect(mm.mods).toEqual(['thermal']);
    expect(mm.quests).toEqual(['A']);
    expect(issues.find((i) => i.kind === 'bad-item')!.quests).toEqual(['B']);
    expect(issues.find((i) => i.kind === 'dup-id')!.quests).toContain('A');
    expect(issues.find((i) => i.kind === 'no-rewards')!.quests).toEqual(['C']);
    const marks = questMarks(issues);
    expect(marks.get('A')).toBe('error');
    expect(marks.get('C')).toBe('warn');
  });

  it('без списка модов (ещё грузится) моды не проверяет', () => {
    expect(checkBook(book([quest('A', [], 'thermal:x')]), null).some((i) => i.kind === 'missing-mod')).toBe(false);
  });
});

describe('правка', () => {
  it('связь, дающая цикл, запрещена', () => {
    const b = book([quest('A'), quest('B', ['A']), quest('C', ['B'])]);
    expect(canLink(b, 'C', 'A')).toBe(false);
    expect(canLink(b, 'A', 'C')).toBe(true);
    expect(canLink(b, 'A', 'A')).toBe(false);
  });

  it('удаление квеста убирает связи на него, копия получает новые id', () => {
    const b = book([quest('A'), quest('B', ['A'])]);
    removeQuest(b, 'A');
    expect(b.chapters[0].quests.map((q) => q.id)).toEqual(['B']);
    expect(b.chapters[0].quests[0].deps).toEqual([]);
    const c = cloneQuest(b.chapters[0].quests[0]);
    expect(c.id.startsWith('new:')).toBe(true);
    expect(c.tasks[0].id).not.toBe('BT');
    const nq = newQuest(1.26, -0.74, { id: 'minecraft:diamond', count: 3 });
    expect([nq.x, nq.y]).toEqual([1.5, -0.5]);
    expect(nq.tasks[0].count).toBe(3);
  });

  it('автораскладка: колонка — глубина, дети рядом с родителями', () => {
    const b = book([quest('A'), quest('B', ['A']), quest('C', ['A']), quest('D', ['B', 'C']), quest('E')]);
    const pos = autoLayout(b.chapters[0]);
    expect(pos.get('A')!.x).toBe(0);
    expect(pos.get('B')!.x).toBe(2);
    expect(pos.get('D')!.x).toBe(4);
    expect(pos.get('E')!.x).toBe(0);
    expect(pos.get('B')!.y).not.toBe(pos.get('C')!.y);
  });

  it('счёт правок и имена', () => {
    const a = book([quest('A'), quest('B')]);
    const b: Book = JSON.parse(JSON.stringify(a));
    b.chapters[0].quests[0].x = 5;
    b.chapters[0].quests.pop();
    expect(changeCount(a, b)).toBe(3);
    expect(questName(quest('A', [], 'minecraft:iron_ingot'), { 'minecraft:iron_ingot': 'Железный слиток' })).toBe('Железный слиток');
    expect(questName({ ...quest('A'), title: '&6Золото' })).toBe('Золото');
    expect(count(1, 'квест', 'квеста', 'квестов')).toBe('1 квест');
    expect(count(12, 'квест', 'квеста', 'квестов')).toBe('12 квестов');
    expect(count(23, 'квест', 'квеста', 'квестов')).toBe('23 квеста');
  });
});

describe('мок', () => {
  it('книга-образец с проблемами, сохранение выдаёт id новым квестам, откат', async () => {
    const m = createMock();
    const r = await m.load('x');
    const issues = checkBook(r.book!, r.namespaces);
    expect(issues.some((i) => i.kind === 'missing-mod')).toBe(true);
    expect(issues.some((i) => i.kind === 'no-rewards')).toBe(true);
    const b = r.book!;
    const nq = newQuest(3, 3);
    nq.deps = [b.chapters[1].quests[0].id];
    b.chapters[1].quests.push(nq);
    const s = await m.save('x', b);
    expect(s.ids[nq.id]).toMatch(/^[0-9A-F]{16}$/);
    expect((await m.load('x')).canUndo).toBe(true);
    await m.undo('x');
    expect((await m.load('x')).book!.chapters[1].quests.length).toBe(14);
    const d = await m.draft('x', { namespace: 'create', title: 'Create', size: 4, rewards: 1, russian: true });
    expect(d.quests.length).toBe(4);
    expect(checkBook({ ...b, chapters: [d] }, r.namespaces).some((i) => i.kind === 'cycle')).toBe(false);
  });
});

describe('достижения', () => {
  it('id из названия и дерево', async () => {
    const { slugId, advTree } = await import('./logic');
    expect(slugId('Глубже некуда!')).toBe('glubzhe_nekuda');
    expect(slugId('Железо', ['zhelezo'])).toBe('zhelezo_2');
    expect(slugId('***')).toBe('adv');
    const t = advTree([
      { id: 'c', parent: 'b' },
      { id: 'a', parent: '' },
      { id: 'b', parent: 'a' },
      { id: 'x', parent: 'minecraft:story/root' },
      { id: 'p', parent: 'q' },
      { id: 'q', parent: 'p' },
    ]);
    expect(t.map((n) => `${n.adv.id}${n.depth}`)).toEqual(['a1', 'b2', 'c3', 'x1', 'p1', 'q1']);
  });
});

describe('быстрые исправления', () => {
  it('разрыв цикла, удалённые связи, опыт', async () => {
    const { breakCycle, dropMissingDeps, giveXp } = await import('./logic');
    const b = book([quest('A', ['C']), quest('B', ['A']), quest('C', ['B']), quest('D', ['GONE'], 'minecraft:stone', false)]);
    const cyc = checkBook(b, null).find((i) => i.kind === 'cycle')!;
    expect(breakCycle(b, cyc.quests)).not.toBeNull();
    expect(checkBook(b, null).some((i) => i.kind === 'cycle')).toBe(false);
    expect(dropMissingDeps(b)).toBe(1);
    giveXp(b, ['D'], 50);
    expect(b.chapters[0].quests[3].rewards[0].count).toBe(50);
  });
});

describe('plain', () => {
  it('снимает и &-коды, и цвет &#RRGGBB (FTB 1.16+)', () => {
    expect(plain('&#D9F7C41.1: Оз&lер')).toBe('1.1: Озер');
    expect(plain('§6Золото')).toBe('Золото');
  });
});

// Жалоба владельца: книга на 526 квестов, «Предметы не найдены в сборке» на семенах Brewery, Farmer's Respite и печи
// My Nether's Delight, хотя моды стоят. Справочник брал предметы из строк item.* в lang, а у этих их нет.
describe('проверка: предметы, которых нет в справочнике', () => {
  // как в JAR: letsdo-brewery-forge 1.1.9, farmersrespite 1.20.1-2.1.2, MyNethersDelight 1.20.1-1.10.4
  const files: Record<string, { model: boolean; blockstate: boolean; lang: Record<string, string> }> = {
    'brewery:barley_seeds': { model: true, blockstate: false, lang: { 'block.brewery.barley_crop': 'Barley Seeds', 'item.brewery.barley': 'Barley' } },
    'brewery:hops_seeds': { model: true, blockstate: false, lang: { 'block.brewery.hops_crop': 'Hops Seeds' } },
    'farmersrespite:tea_seeds': { model: true, blockstate: false, lang: { 'farmersrespite.advancement.get_tea_seeds': 'Handle With Care' } },
    'mynethersdelight:nether_bricks_stove': { model: true, blockstate: true, lang: { 'block.mynethersdelight.nether_stove': 'Nether Stove' } },
    // навес Another Furniture 3.0.2: модель и строка block.* есть, состояние блока — в blockstates/unused/
    'another_furniture:light_blue_awning': { model: true, blockstate: false, lang: { 'block.another_furniture.light_blue_awning': 'Light Blue Awning' } },
    'brewery:old_thing': { model: false, blockstate: false, lang: {} },
  };
  const ids = Object.keys(files);
  const b = book(ids.map((id, i) => quest(`Q${i}`, [], id)));
  const ns = ['minecraft', 'brewery', 'farmersrespite', 'mynethersdelight', 'another_furniture'];
  // справочник знает моды по другим их предметам
  const known = new Set(['minecraft:stone', 'brewery:barley', 'farmersrespite:green_tea', 'mynethersdelight:hoglin_loin', 'another_furniture:oak_chair']);
  const confirm = (id: string) => itemVerdict(id, files[id]);

  it('четыре id из жалобы — 0 замечаний', () => {
    const four = book(ids.slice(0, 4).map((id, i) => quest(`Q${i}`, [], id)));
    expect(checkBook(four, ns, {}, known, confirm).filter((i) => i.kind.endsWith('item'))).toEqual([]);
  });

  it('незарегистрированный блок — «не найден», без следов — мягкое «не удалось подтвердить» не в счёт', () => {
    expect(itemsToConfirm(b, ns, known)).toEqual([...ids].sort());
    const issues = checkBook(b, ns, {}, known, confirm);
    const lost = issues.find((i) => i.kind === 'missing-item')!;
    expect(lost.items).toEqual(['another_furniture:light_blue_awning']);
    expect(lost.hits).toEqual([{ quest: 'Q4', chapter: 'C1', item: 'another_furniture:light_blue_awning', part: 'task', partId: 'Q4T' }]);
    const soft = issues.find((i) => i.kind === 'unsure-item')!;
    expect(soft.level).toBe('info');
    expect(soft.items).toEqual(['brewery:old_thing']);
    expect(questMarks(issues).has('Q5')).toBe(false);
  });

  it('пока файлы мода не пришли — молчим, без мода — ошибка', () => {
    expect(checkBook(b, ns, {}, known, () => undefined).some((i) => i.kind.endsWith('item'))).toBe(false);
    const mm = checkBook(b, ['minecraft'], {}, known, confirm).find((i) => i.kind === 'missing-mod')!;
    expect(mm.level).toBe('error');
    expect(mm.hits!.length).toBe(ids.length);
  });
});
