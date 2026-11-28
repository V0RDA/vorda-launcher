// «Раздел не найден» при создании мода (владелец, 28.11, docs/owner-refs-28-11/genesis-section-not-found.png):
// прод-сайт ещё без Genesis отвечает общим 404 — лаунчер говорит честное «скоро», а свои 404 Genesis не подменяет.
import { describe, expect, it } from 'vitest';
import { genesisTauri, offline } from './genesis';
import { GENESIS_OFFLINE } from '../genesis/types';

const api = (status: number, data: unknown) => (async () => ({ status, data })) as never;
const noInvoke = (async () => undefined) as never;

describe('Genesis: сайт ещё без раздела', () => {
  it('общий 404 сайта и отказ старого ядра → «заработает после обновления сайта»', async () => {
    await expect(genesisTauri(api(404, { error: 'Раздел не найден.' }), noInvoke).genesis_chat({ idea: 'хоррор', answers: [] })).rejects.toThrow(GENESIS_OFFLINE);
    await expect(genesisTauri(api(404, null), noInvoke).genesis_quota()).rejects.toThrow(GENESIS_OFFLINE);
    await expect(genesisTauri(api(403, { error: 'Эта функция недоступна из лаунчера.' }), noInvoke).genesis_catalog({ sort: 'top' })).rejects.toThrow(GENESIS_OFFLINE);
  });
  it('настоящие ответы Genesis остаются как есть', async () => {
    await expect(genesisTauri(api(404, { error: 'Проект не найден.' }), noInvoke).genesis_project({ id: 'x' })).rejects.toThrow('Проект не найден.');
    await expect(genesisTauri(api(404, { error: 'Такого действия в Genesis нет.' }), noInvoke).genesis_quota()).rejects.toThrow('Такого действия в Genesis нет.');
    await expect(genesisTauri(api(429, { error: 'Слишком много запросов к архитектору.' }), noInvoke).genesis_chat({ idea: 'x', answers: [] })).rejects.toThrow('Слишком много');
    expect(offline(500, 'Раздел не найден.')).toBe(false);
  });
  it('ответ сайта с Genesis проходит', async () => {
    const r = await genesisTauri(api(200, { kind: 'refuse', say: 'нет' }), noInvoke).genesis_chat({ idea: 'x', answers: [] });
    expect(r.kind).toBe('refuse');
  });
});
