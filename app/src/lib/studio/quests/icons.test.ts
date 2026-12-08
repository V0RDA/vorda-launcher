import { describe, expect, it } from 'vitest';
import { api, iconOf, wantIcons } from './api';
import { fetchIds } from './game/load';

// Жалоба владельца (Ice and Fire): в выборе предмета ~2/3 значков оставались серыми. Каждый ItemIcon подписывается
// один раз, ядро отдаёт по 120 за вызов — подписки второй и третьей пачки снимались уже после первой.
describe('иконки предметов пачками', () => {
  it('300 значков — каждый слышит свою пачку; тег уходит в ядро с решёткой', async () => {
    const asked: string[][] = [];
    api.icons = async (_slug, ids) => {
      asked.push(ids);
      await new Promise((r) => setTimeout(r, 5));
      return Object.fromEntries(ids.map((i) => [i, 'data:' + i]));
    };
    const ids = Array.from({ length: 300 }, (_, i) => `iceandfire:item_${i}`);
    const heard = new Map<string, string | null | undefined>();
    for (const id of ids) {
      const done = () => heard.set(id, iconOf(id));
      wantIcons('p', [id], done);
    }
    const tag = '#c:ingots';
    wantIcons('p', [tag], () => heard.set(tag, iconOf(tag)));
    await new Promise((r) => setTimeout(r, 400));
    expect(asked.map((b) => b.length)).toEqual([120, 120, 61]);
    expect(asked.flat()).toContain('#c:ingots');
    const grey = [...ids, tag].filter((id) => !heard.get(id));
    expect(grey).toEqual([]);
    expect(iconOf(tag)).toBe('data:#c:ingots');
  });

  it('«Как в игре» ждёт все пачки: шрифт мода из 300 файлов не считается «нет в сборке» после первой', async () => {
    api.icons = async (_slug, ids) => {
      await new Promise((r) => setTimeout(r, 5));
      return Object.fromEntries(ids.map((i) => [i, 'data:' + i]));
    };
    const ids = Array.from({ length: 300 }, (_, i) => `tex:vminus:textures/customunicode/i${i}.png`);
    await fetchIds('p2', ids);
    expect(ids.filter((id) => iconOf(id) === undefined)).toEqual([]);
    // неверный id в очередь не встаёт — ожидание не виснет
    await fetchIds('p2', ['не id']);
  });
});
