import { describe, expect, it } from 'vitest';
import { encodingFor, Governor, LADDER, LAST, median, startStep, viewerLimit, type Sample } from './quality';
import { closeText, parseMsg, Throttle } from './proto';

const s = (at: number, p: Partial<Sample> = {}): Sample => ({ at, gameFps: null, loss: 0, limit: 'none', encodeMs: null, ...p });
const SDP = 'v=0\r\no=- 1 2 IN IP4 127.0.0.1\r\ns=-\r\na=fingerprint:sha-256 AA:BB\r\n';

describe('лестница качества', () => {
  it('старт: обычный ПК — 720p30, слабый — 480p20, программный кодек — ступенью ниже', () => {
    expect(LADDER[startStep(false)].label).toBe('720p · 30');
    expect(LADDER[startStep(true)].label).toBe('480p · 20');
    expect(startStep(false, true)).toBe(1);
    expect(startStep(true, true)).toBe(LAST);
  });

  it('кодировщик: битрейт и частота ступени, уменьшение под высоту источника', () => {
    expect(encodingFor(0, 720)).toEqual({ maxBitrate: 2_500_000, maxFramerate: 30, scaleResolutionDownBy: 1 });
    expect(encodingFor(3, 1080)).toEqual({ maxBitrate: 800_000, maxFramerate: 20, scaleResolutionDownBy: 2.25 });
    expect(encodingFor(99, 360).scaleResolutionDownBy).toBe(1);
  });

  it('медиана без мусора', () => {
    expect(median([60, 0, NaN, 58, 62])).toBe(60);
    expect(median([58, 62])).toBe(60);
    expect(median([])).toBeNull();
  });

  it('FPS игры упал больше чем на 5 % — ступенью ниже; держится — пауза на последней ступени', () => {
    const g = new Governor(0, 100);
    expect(g.push(s(0, { gameFps: 94 })).kind).toBe('keep');
    const v = g.push(s(2000, { gameFps: 93 }));
    expect(v).toEqual({ kind: 'down', why: 'FPS игры упал на 7 %' });
    expect(g.step).toBe(1);
    // сразу после смены ступени не дёргаемся
    expect(g.push(s(3000, { gameFps: 90 })).kind).toBe('keep');
    g.step = LAST;
    // FPS всё ещё ниже: на последней ступени — пауза
    expect(g.push(s(8000, { gameFps: 80 })).kind).toBe('pause');
  });

  it('падение FPS в пределах 3–5 % — качество не трогаем', () => {
    const g = new Governor(0, 100);
    for (let t = 0; t < 20; t++) expect(g.push(s(t * 2000, { gameFps: 96 })).kind).toBe('keep');
    expect(g.step).toBe(0);
  });

  it('без FPS игры: три среза подряд «не хватает процессора» — ступенью ниже', () => {
    const g = new Governor(0, null);
    expect(g.push(s(0, { limit: 'cpu' })).kind).toBe('keep');
    expect(g.push(s(2000, { limit: 'cpu' })).kind).toBe('keep');
    expect(g.push(s(4000, { limit: 'cpu' })).kind).toBe('down');
    // кодирование дольше 60 % бюджета кадра — тоже признак
    const h = new Governor(0, null);
    for (const t of [0, 2000]) h.push(s(t, { encodeMs: 25 }));
    expect(h.push(s(4000, { encodeMs: 25 })).kind).toBe('down');
  });

  it('сеть: потери больше 5 % три раза подряд — ниже; 30 с спокойно — обратно вверх, но не выше старта', () => {
    const g = new Governor(1, 100);
    g.push(s(0, { loss: 0.08, gameFps: 100 }));
    g.push(s(2000, { loss: 0.08, gameFps: 100 }));
    expect(g.push(s(4000, { loss: 0.08, gameFps: 100 })).kind).toBe('down');
    expect(g.step).toBe(2);
    let up = false;
    for (let t = 6000; t <= 40000; t += 2000) if (g.push(s(t, { gameFps: 99 })).kind === 'up') up = true;
    expect(up).toBe(true);
    expect(g.step).toBe(1);
    for (let t = 42000; t <= 120000; t += 2000) g.push(s(t, { gameFps: 100 }));
    expect(g.step).toBe(1);
  });

  it('зрителей: слабый ПК — 1, VORDA+ — 5, иначе 3', () => {
    expect([viewerLimit(true, true), viewerLimit(false, true), viewerLimit(false, false)]).toEqual([1, 5, 3]);
  });
});

describe('канал данных', () => {
  it('принимает только свои типы и шесть реакций', () => {
    expect(parseMsg(JSON.stringify({ t: 'reaction', code: 'fire' }))).toEqual({ t: 'reaction', code: 'fire' });
    expect(parseMsg(JSON.stringify({ t: 'reaction', code: 'poop' }))).toBeNull();
    expect(parseMsg(JSON.stringify({ t: 'reaction', code: 'fire', nick: 'Admin' }))).toEqual({ t: 'reaction', code: 'fire' });
    expect(parseMsg(JSON.stringify({ t: 'eval', code: 'alert(1)' }))).toBeNull();
    expect(parseMsg('not json')).toBeNull();
    expect(parseMsg(JSON.stringify([1, 2]))).toBeNull();
    expect(parseMsg(42)).toBeNull();
  });

  it('ограничивает размер: обычные сообщения до 1 КБ, описания соединения до 16 КБ', () => {
    expect(parseMsg(JSON.stringify({ t: 'voice-ask', pad: 'x'.repeat(2000) }))).toBeNull();
    expect(parseMsg(JSON.stringify({ t: 'sdp', d: { type: 'offer', sdp: SDP + 'a=x\r\n'.repeat(500) } }))?.t).toBe('sdp');
    expect(parseMsg(JSON.stringify({ t: 'sdp', d: { type: 'offer', sdp: SDP + 'x'.repeat(17000) } }))).toBeNull();
  });

  it('описание соединения без DTLS-отпечатка не принимается', () => {
    expect(parseMsg(JSON.stringify({ t: 'sdp', d: { type: 'offer', sdp: 'v=0\r\ns=-\r\n' } }))).toBeNull();
    expect(parseMsg(JSON.stringify({ t: 'sdp', d: { type: 'pranswer', sdp: SDP } }))).toBeNull();
  });

  it('состояние показа и ICE — с проверкой полей', () => {
    expect(parseMsg(JSON.stringify({ t: 'state', quality: '720p · 30', paused: false }))).toEqual({ t: 'state', quality: '720p · 30', paused: false, why: undefined });
    expect(parseMsg(JSON.stringify({ t: 'state', quality: 1, paused: false }))).toBeNull();
    expect(parseMsg(JSON.stringify({ t: 'ice', d: { candidate: 'candidate:1 1 udp 1 1.2.3.4 5 typ host', sdpMid: '0' } }))).toEqual({ t: 'ice', d: { candidate: 'candidate:1 1 udp 1 1.2.3.4 5 typ host', sdpMid: '0', sdpMLineIndex: null } });
  });

  it('реакции не чаще раза в 1,5 с', () => {
    const t = new Throttle(1500);
    expect([t.take(0), t.take(1000), t.take(1500), t.take(1600)]).toEqual([true, false, true, false]);
  });

  it('понятные тексты закрытия', () => {
    expect(closeText('declined')).toMatch(/не хочет/);
    expect(closeText('p2p')).toMatch(/напрямую/);
    expect(closeText(undefined)).toBe('Показ закончился.');
  });
});
