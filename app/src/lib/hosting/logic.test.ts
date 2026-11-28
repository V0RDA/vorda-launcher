import { describe, expect, it } from 'vitest';
import { CommandHistory, base64, costOf, hoursText, packSpecOf, planFor, sendWorld, sizeText, statusOf, stepIndex, type UploadApi, type WorldSource } from './logic';

describe('сервер со сборкой из библиотеки', () => {
  const id = (catalogId: string, releaseId: string, loader = 'forge-47.4.10') => ({ catalogId, releaseId, name: 'Пак', minecraft: '1.20.1', loader });
  it('CurseForge, Modrinth и каталог VORDA — в формат сайта', () => {
    expect(packSpecOf(id('cf-12345', 'cf-678'))).toEqual({ pack: { source: 'curseforge', projectId: '12345', fileId: '678', name: 'Пак' }, core: 'forge', minecraft: '1.20.1' });
    expect(packSpecOf(id('mr-aaa', 'mr-v1', 'fabric-0.16.10'))?.pack).toEqual({ source: 'modrinth', projectId: 'aaa', fileId: 'v1', name: 'Пак' });
    expect(packSpecOf(id('immortal', '2.1', 'neoforge-21.1.77'))).toEqual({ pack: { source: 'vorda', catalogId: 'immortal', releaseId: '2.1', name: 'Пак' }, core: 'neoforge', minecraft: '1.20.1' });
  });
  it('своя локальная, ванилла и Quilt на сервер так не ставятся', () => {
    expect(packSpecOf(id('local-moya', 'local'))).toBeNull();
    expect(packSpecOf(id('immortal', '1', 'vanilla'))).toBeNull();
    expect(packSpecOf(id('mr-x', 'mr-1', 'quilt-0.26'))).toBeNull();
    expect(packSpecOf(null)).toBeNull();
  });
  it('тариф по числу модов', () => {
    expect([planFor(12), planFor(120), planFor(260), planFor(null)]).toEqual(['start', 'company', 'big', 'company']);
  });
});
import type { WorldUpload } from '../bridge/hosting';

describe('сервер 24/7: подписи', () => {
  it('часы игры и размеры по-русски', () => {
    expect(hoursText(0)).toBe('0 мин');
    expect(hoursText(45)).toBe('45 мин');
    expect(hoursText(120)).toBe('2 ч');
    expect(hoursText(754)).toBe('12 ч 34 мин');
    expect(sizeText(900)).toBe('900 Б');
    expect(sizeText(1536)).toBe('1,5 КБ');
    expect(sizeText(18_400_000)).toBe('18 МБ');
  });
  it('состояние и шаг стройки', () => {
    expect(statusOf({ state: 'running', stage: 'ready', suspended: false, error: null })).toEqual({ label: 'В сети', tone: 'ok' });
    expect(statusOf({ state: 'sleeping', stage: null, suspended: true, error: null }).label).toMatch(/ворды/);
    expect(statusOf({ state: 'starting', stage: 'problem', suspended: false, error: 'x' }).tone).toBe('bad');
    // 26.11: мир вне машины
    expect(statusOf({ state: 'sleeping', stage: null, suspended: false, error: null, archived: true, world: { savedAt: '2026-11-26T10:00:00Z', size: 1 } }).label).toBe('Спит, мир сохранён');
    expect(statusOf({ state: 'sleeping', stage: null, suspended: false, error: null, world: null, archived: false }).label).toBe('Спит');
    expect(statusOf({ state: 'starting', stage: 'install', suspended: false, error: null, restoring: true }).label).toBe('Восстанавливаем мир');
    expect(stepIndex({ state: 'starting', stage: 'install' })).toBe(2);
    expect(stepIndex({ state: 'running', stage: 'ready' })).toBe(4);
    expect(stepIndex({ state: 'sleeping', stage: null })).toBe(-1);
    expect(costOf({ perHour: 14 }, 10)).toBe(140);
  });
  it('история команд как в терминале', () => {
    const h = new CommandHistory();
    h.push('list');
    h.push('say hi');
    h.push('say hi');
    expect(h.up()).toBe('say hi');
    expect(h.up()).toBe('list');
    expect(h.up()).toBe('list');
    expect(h.down()).toBe('say hi');
    expect(h.down()).toBe('');
  });
  it('base64 как у сайта', () => {
    expect(base64(new TextEncoder().encode('VORDA'))).toBe(btoa('VORDA'));
  });
});

describe('перенос мира частями', () => {
  const up = (x: Partial<WorldUpload> = {}): WorldUpload => ({ id: 'u1', name: 'Остров', size: 600_000, chunks: 3, chunk: 262144, received: 0, state: 'open', jobId: null, ...x });
  const src = (): WorldSource & { dropped: boolean } => {
    const s = { name: 'Остров', size: 600_000, sha256: 'a'.repeat(64), chunks: 3, dropped: false, part: async (n: number) => `p${n}`, done: () => void (s.dropped = true) };
    return s;
  };
  it('шлёт все части по порядку, повторяет упавшую, сообщает прогресс', async () => {
    const sent: string[] = [];
    let fails = 1;
    const api: UploadApi = {
      begin: async () => ({ ok: true, value: up() }),
      part: async ({ n, data }) => {
        if (n === 1 && fails-- > 0) return { ok: false, message: 'сеть' };
        sent.push(data);
        return { ok: true, value: up({ received: n + 1 }) };
      },
      finish: async () => ({ ok: true, value: { upload: up({ state: 'ready', received: 3 }) } }),
      cancel: async () => {},
    };
    const progress: number[] = [];
    const s = src();
    const r = await sendWorld(s, api, (a) => progress.push(a));
    expect(r.ok).toBe(true);
    expect(sent).toEqual(['p0', 'p1', 'p2']);
    expect(progress).toEqual([1, 2, 3]);
    expect(s.dropped).toBe(true);
  });
  it('отмена — загрузка на сайте отменяется', async () => {
    const ctl = new AbortController();
    let canceled = false;
    const api: UploadApi = {
      begin: async () => ({ ok: true, value: up() }),
      part: async ({ n }) => {
        if (n === 0) ctl.abort();
        return { ok: true, value: up() };
      },
      finish: async () => ({ ok: false, message: 'не должно' }),
      cancel: async () => void (canceled = true),
    };
    const r = await sendWorld(src(), api, () => {}, ctl.signal);
    expect(r).toMatchObject({ ok: false, canceled: true });
    expect(canceled).toBe(true);
  });
  it('сайт не принял (слишком большой мир) — текст сайта', async () => {
    const api: UploadApi = { begin: async () => ({ ok: false, message: 'Мир больше 300 МБ' }), part: async () => ({ ok: true, value: up() }), finish: async () => ({ ok: true, value: { upload: up() } }), cancel: async () => {} };
    const s = src();
    expect(await sendWorld(s, api, () => {})).toEqual({ ok: false, message: 'Мир больше 300 МБ' });
    expect(s.dropped).toBe(true);
  });
});

describe('L15: игроки, бэкапы, калькулятор', () => {
  it('ответ на list: последний, ники проверяются', async () => {
    const { parseOnline } = await import('./logic');
    expect(parseOnline(['[10:00:00] [Server thread/INFO]: There are 0 of a max of 6 players online: '])).toEqual({ count: 0, max: 6, names: [] });
    expect(parseOnline(['x', '[Server thread/INFO]: There are 2 of a max of 10 players online: Steve, Alex_Fox', 'y'])).toEqual({ count: 2, max: 10, names: ['Steve', 'Alex_Fox'] });
    expect(parseOnline(['There are 1 of a max 6 players online: §cBad name, Ok_1'])?.names).toEqual(['Ok_1']);
    expect(parseOnline(['ничего'])).toBeNull();
  });
  it('ops.json и банлист — только ники, битый файл не ломает экран', async () => {
    const { namesOf, NICK } = await import('./logic');
    expect(namesOf('[{"name":"Steve","level":4},{"name":"x"},{"uuid":"1"}]')).toEqual(['Steve']);
    expect(namesOf('{oops')).toEqual([]);
    expect(namesOf(null)).toEqual([]);
    expect(NICK.test('Steve; op all')).toBe(false);
  });
  it('бэкапы агента читаются по имени папки', async () => {
    const { backupInfo } = await import('./logic');
    const b = backupInfo('2026-11-02_19-40-05-auto');
    expect(b.auto).toBe(true);
    expect(b.at?.getHours()).toBe(19);
    expect(backupInfo('2026-11-02_19-40-05').auto).toBe(false);
    expect(backupInfo('мой бэкап')).toEqual({ at: null, auto: false, label: 'мой бэкап' });
  });
  it('калькулятор: неделя и месяц', async () => {
    const { playCost } = await import('./logic');
    expect(playCost(14, 10)).toEqual({ week: 140, month: 600 });
    expect(playCost(24, 0)).toEqual({ week: 0, month: 0 });
  });
});
