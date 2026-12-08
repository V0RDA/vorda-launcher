import { describe, expect, it } from 'vitest';
import { makeBuilder, qualityText, limitsText, plusHint, reasonText, resetText, sceneFile, sha256hex, stageText, type BuilderStatus, type Scene } from './builder';

const status = (over: Partial<BuilderStatus> = {}): BuilderStatus => ({
  enabled: true,
  plus: true,
  allowed: true,
  reason: null,
  limits: { day: { used: 2, limit: 10, resetsAt: '2026-12-07T21:00:00.000Z' }, plusDay: 10 },
  service: { state: 'ok', queue: 0, text: null },
  prompt: { min: 8, max: 400 },
  active: null,
  ...over,
});
const scene = (over: Partial<Scene> = {}): Scene => ({ id: 'a', status: 'running', stage: 'critic', round: 2, rounds: 5, progress: 46, text: '', position: null, prompt: 'мельница', title: null, score: null, createdAt: '', preview: null, file: null, error: null, refunded: false, ...over });

describe('ИИ-строитель: клиент API', () => {
  it('нет сервера или старое ядро — null, нет входа — login', async () => {
    expect(await makeBuilder(async () => { throw new Error('error sending request'); }).status()).toBeNull();
    expect(await makeBuilder(async () => ({ status: 404, data: {} as never })).status()).toBeNull();
    expect(await makeBuilder(async () => ({ status: 401, data: {} as never })).status()).toBe('login');
    expect(await makeBuilder(async () => ({ status: 200, data: { ...status(), enabled: false } as never })).status()).toBeNull();
    expect(await makeBuilder(async () => ({ status: 200, data: status() as never })).status()).toMatchObject({ plus: true });
  });

  it('ошибка — текст сервера, код и сцена из 409', async () => {
    const b = makeBuilder(async () => ({ status: 409, data: { error: 'Одна сцена за раз', code: 'already_running', scene: scene() } as never }));
    await expect(b.start('мельница в тумане', '1.20.1', 'r1')).rejects.toMatchObject({ message: 'Одна сцена за раз', code: 'already_running', status: 409, scene: { id: 'a' } });
    const routes: string[] = [];
    const c = makeBuilder(async (m, r, body) => (routes.push(`${m} ${r} ${JSON.stringify(body ?? null)}`), { status: 200, data: { scene: scene() } as never }));
    await c.start('мельница в тумане', '1.20.1', 'r1');
    await c.cancel('x/y');
    expect(routes).toEqual(['POST builder/scenes {"prompt":"мельница в тумане","mc":"1.20.1","requestId":"r1"}', 'DELETE builder/scenes/x%2Fy {}']);
  });

  it('тексты: лимиты, причины, стадии', () => {
    expect(limitsText(status())).toBe('Осталось сегодня: 8 из 10');
    const free = status({ plus: false, limits: { day: { used: 2, limit: 5, resetsAt: '' }, plusDay: 10 } });
    expect(limitsText(free)).toBe('Осталось сегодня: 3 из 5');
    expect(plusHint(free)).toBe('С VORDA+ — 10 в день');
    expect(plusHint(status())).toBe('');
    expect(reasonText(status({ allowed: false, reason: 'budget_day', service: { state: 'ok', queue: 0, text: 'бюджет' } }))).toBe('Очередь на сегодня заполнена, попробуй завтра — запрос не потрачен.');
    // старый сервер: месячный лимит ещё есть
    expect(limitsText(status({ limits: { day: { used: 1, limit: 3, resetsAt: '' }, month: { used: 4, limit: 20, resetsAt: '' } } }))).toBe('Осталось сегодня: 2 из 3 · в этом месяце 16 из 20');
    const now = new Date(2026, 11, 7, 12, 0);
    expect(resetText(new Date(2026, 11, 8, 0, 0).toISOString(), now)).toBe('завтра в 00:00');
    expect(reasonText(status({ allowed: false, reason: 'limit_day', limits: { ...status().limits, day: { used: 10, limit: 10, resetsAt: new Date(2026, 11, 8, 0, 0).toISOString() } } }), now)).toBe('Сцены на сегодня закончились — следующая завтра в 00:00.');
    expect(reasonText(status({ allowed: false, reason: 'off', service: { state: 'off', queue: 0, text: 'На обслуживании до 22:00.' } }))).toBe('На обслуживании до 22:00.');
    expect(stageText(scene())).toBe('Круг 2 из 5: смотрю на сцену с четырёх сторон');
    expect(stageText(scene({ stage: 'queued', status: 'queued', position: 3 }))).toBe('В очереди: 3-я');
    expect(stageText(scene({ text: 'свой текст' }))).toBe('свой текст');
  });

  it('файл сцены: размер и SHA-256 сверяются', async () => {
    const bytes = new TextEncoder().encode('PK zip');
    const data = btoa(String.fromCharCode(...bytes));
    const sha = await sha256hex(bytes);
    const f = await sceneFile({ name: 'scene:1.zip', bytes: bytes.length, sha256: sha.toUpperCase(), data });
    expect(f.name).toBe('scene1.zip');
    expect(f.size).toBe(bytes.length);
    await expect(sceneFile({ name: 'a.zip', bytes: bytes.length, sha256: '0'.repeat(64), data })).rejects.toThrow(/повреждённым/);
    await expect(sceneFile({ name: 'a.zip', bytes: 99, sha256: sha, data })).rejects.toThrow(/повреждённым/);
  });
});

describe('отчёт о проверке сцены', () => {
  it('коротко, только важное', () => {
    expect(qualityText(null)).toBe('');
    expect(qualityText({ rooms: 5, furnished: 5, unreachable: 0, entrances: 3, floating: 0, holes: 0, dark: 0, chestsBlocked: 0 })).toBe('Проверено: 5 комнат, все обставлены, всё достижимо, 3 входа, без висящих блоков и дыр.');
    expect(qualityText({ rooms: 2, furnished: 1, unreachable: 1, entrances: 1, floating: 2, holes: 1 })).toBe('Проверено: 2 комнаты, обставлено 1, недостижимых мест: 1, 1 вход, замечаний: 3.');
  });
});

describe('статус v2: компьютер и новый аккаунт', () => {
  const st = (over: Partial<BuilderStatus>): BuilderStatus => ({ enabled: true, plus: false, allowed: true, reason: null, limits: { day: { used: 1, limit: 5, resetsAt: '' }, plusDay: 10, month: null }, service: { state: 'ok', queue: 0, text: null }, prompt: { min: 8, max: 600 }, active: null, ...over });
  it('счёт компьютера меньше личного — показываем его', () => {
    expect(limitsText(st({ limits: { day: { used: 1, limit: 5, resetsAt: '' }, device: { used: 4, limit: 5 } } }))).toBe('Осталось сегодня: 1 из 5 — счёт общий на этот компьютер');
    expect(limitsText(st({ limits: { day: { used: 1, limit: 5, resetsAt: '' }, device: null } }))).toBe('Осталось сегодня: 4 из 5');
  });
  it('готовая фраза сервера важнее своей', () => {
    expect(reasonText(st({ allowed: false, reason: 'limit_device', text: 'На этом ПК лимит.' }))).toBe('На этом ПК лимит.');
    const now = new Date(2026, 11, 8, 12, 0);
    expect(reasonText(st({ allowed: false, reason: 'account_new', availableAt: new Date(2026, 11, 9, 9, 30).toISOString() }), now)).toBe('Строитель откроется через сутки после регистрации — завтра в 09:30.');
  });
});

