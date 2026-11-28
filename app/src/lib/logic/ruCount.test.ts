// @ts-nocheck — тест проверяет наличие файлов закрытых частей через node:fs; типов node в app нет (svelte-check), vitest их не требует.
// Склонение фразы после числа в названиях заданий (ruCount.ts) и сверка с копией сайта.
import { existsSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
// Сверка с закрытой частью платформы (сайт/мод) — в открытом репозитории её нет, проверка пропускается.
const SITE_RU = new URL('../../../../site/lib/ru-count.mjs', import.meta.url);
import { FORMS, countForm, countTitle } from './ruCount';

describe('число + фраза', () => {
  it('форма по числу: один / несколько / много, 11–14 — много', () => {
    expect([1, 21, 101, 2, 3, 4, 22, 5, 11, 12, 14, 111, 0, 1024].map(countForm)).toEqual([0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 2, 2, 1]);
  });
  it('названия владельца и каталога', () => {
    expect(countTitle('Победи 1 разорителей')).toBe('Победи 1 разорителя');
    expect(countTitle('Сделай 16 фонарей')).toBe('Сделай 16 фонарей');
    expect(countTitle('Сделай 64 фонарей')).toBe('Сделай 64 фонаря');
    expect(countTitle('Сделай 3 маяк')).toBe('Сделай 3 маяка');
    expect(countTitle('Отбей рейд 3 раз')).toBe('Отбей рейд 3 раза');
    expect(countTitle('Сделай 4 кристаллов Края')).toBe('Сделай 4 кристалла Края');
    expect(countTitle('Победи 1 пиглинов-громил')).toBe('Победи 1 пиглина-громилу');
    expect(countTitle('Сделай 32 липких поршней')).toBe('Сделай 32 липких поршня');
    expect(countTitle('Победи 21 мобов')).toBe('Победи 21 моба');
    expect(countTitle('Добудь 1 024 блоков')).toBe('Добудь 1 024 блока');
  });
  it('неизвестное, дробное и без числа — как было', () => {
    expect(countTitle('Добудь 64 угля')).toBe('Добудь 64 угля');
    expect(countTitle('Залезь по лестницам и лозам на 0,2 км')).toBe('Залезь по лестницам и лозам на 0,2 км');
    expect(countTitle('Горячая штучка')).toBe('Горячая штучка');
    expect(countTitle('Победи 3 разорителейщиков')).toBe('Победи 3 разорителейщиков');
  });
  it('повторно не портит: уже верная форма остаётся', () => {
    for (const t of ['Победи 1 разорителя', 'Сделай 3 маяка', 'Победи 3 ведьмы']) expect(countTitle(countTitle(t))).toBe(t);
  });
  it.skipIf(!existsSync(SITE_RU))('словарь совпадает с сайтом (site/lib/ru-count.mjs)', async () => {
    const site = await import(/* @vite-ignore */ SITE_RU.href);
    expect(site.FORMS).toEqual(FORMS);
    expect(site.countTitle('Победи 1 разорителей')).toBe('Победи 1 разорителя');
  });
});
