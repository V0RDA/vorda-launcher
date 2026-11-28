// @ts-nocheck — тест читает исходники через node:fs; типов node в app нет (svelte-check), vitest их не требует.
// Голосовой: чистая логика (engine.ts), «не засыпать» по причинам (state/awake.ts) и закрытость флагом сборки.
import { describe, expect, it } from 'vitest';
import { existsSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { DEFAULTS, Vad, cleanSettings, clampVolume, levelDb, offerer, overlaySnapshot, peerTitle, pollDelay, transmitting, tuneOpus } from './engine';
import { awakeReasons, keepAwake } from '../state/awake';
import { stripRaddr } from './rtc';

const src = (p: string) => readFileSync(fileURLToPath(new URL(p, import.meta.url)), 'utf8');

describe('голосовой: логика', () => {
  it('offer шлёт меньший id — так же, как проверяет сайт (site/lib/voice.mjs)', () => {
    expect(offerer('b', 'a')).toBe('a');
    expect(offerer('a', 'b')).toBe('a');
    // Сверка с закрытой частью платформы (сайт/мод) — в открытом репозитории её нет, проверка пропускается.
    if (existsSync(new URL('../../../../site/lib/voice.mjs', import.meta.url))) expect(src('../../../../site/lib/voice.mjs')).toMatch(/export const offerer=\(a,b\)=>\(a<b\?a:b\)/);
  });

  it('детектор речи: щелчок не включает, пауза между словами не рвёт фразу', () => {
    const v = new Vad(-50, 350);
    expect(v.push(-30, 0)).toBe(false);
    expect(v.push(-70, 60)).toBe(false);
    expect(v.push(-30, 120)).toBe(false);
    expect(v.push(-30, 180)).toBe(true);
    expect(v.push(-70, 400)).toBe(true);
    expect(v.push(-70, 600)).toBe(false);
  });

  it('уровень: тишина −100 дБ, полная громкость 0 дБ', () => {
    expect(levelDb(new Float32Array(256))).toBe(-100);
    expect(Math.round(levelDb(new Float32Array(256).fill(1)))).toBe(0);
    expect(Math.round(levelDb(new Float32Array(256).fill(0.1)))).toBe(-20);
  });

  it('передаём звук: выключенный микрофон — никогда; PTT — пока держишь; открытый — когда говоришь', () => {
    expect(transmitting({ muted: true, mode: 'open', pttDown: true, speaking: true })).toBe(false);
    expect(transmitting({ muted: false, mode: 'ptt', pttDown: false, speaking: true })).toBe(false);
    expect(transmitting({ muted: false, mode: 'ptt', pttDown: true, speaking: false })).toBe(true);
    expect(transmitting({ muted: false, mode: 'open', pttDown: false, speaking: true })).toBe(true);
  });

  it('настройки из localStorage: мусор отбрасывается, громкость в пределах 0–200 %', () => {
    const s = cleanSettings({ mode: 'evil', gateDb: -999, volumes: { u1: 500, 'bad id': 50, u2: -3 }, inputId: 'x'.repeat(500), pttKey: 'Key<V>' });
    expect(s.mode).toBe('open');
    expect(s.gateDb).toBe(-70);
    expect(s.volumes).toEqual({ u1: 200, u2: 0 });
    expect(s.inputId).toBeNull();
    expect(s.pttKey).toBe(DEFAULTS.pttKey);
    expect(cleanSettings(null)).toEqual(DEFAULTS);
    expect(clampVolume(NaN)).toBe(100);
  });

  it('снимок для мода: старые поля (status/peer/muted/startedAt) + участники без меня и без звонящих', () => {
    const snap = overlaySnapshot({
      phase: 'connected',
      peer: 'Борис',
      muted: true,
      deaf: false,
      ptt: true,
      talking: false,
      startedAt: 5,
      meId: 'me',
      members: [
        { id: 'me', nickname: 'Я', state: 'joined', muted: false, speaking: true },
        { id: 'b', nickname: 'Борис', state: 'joined', muted: false, speaking: true },
        { id: 'c', nickname: 'Аля', state: 'ringing', muted: false, speaking: false },
      ],
    });
    expect(snap).toMatchObject({ status: 'connected', peer: 'Борис', muted: true, startedAt: 5, ptt: true });
    expect((snap as { members: unknown[] }).members).toEqual([{ nick: 'Борис', speaking: true, muted: false }]);
    expect(overlaySnapshot({ phase: 'idle', peer: '', muted: false, deaf: false, ptt: false, talking: false, startedAt: null, meId: null, members: [] })).toEqual({ status: 'idle' });
  });

  it('подписи и темп опроса', () => {
    expect(peerTitle(['Борис'])).toBe('Борис');
    expect(peerTitle(['Борис', 'Аля'])).toBe('Борис и Аля');
    expect(peerTitle(['Борис', 'Аля', 'Кот', 'Пёс'])).toBe('Борис, Аля и ещё 2');
    expect(pollDelay({ inRoom: true, negotiating: true, ringing: false, hidden: false })).toBeLessThan(1000);
    expect(pollDelay({ inRoom: false, negotiating: false, ringing: false, hidden: true })).toBeGreaterThan(pollDelay({ inRoom: false, negotiating: false, ringing: false, hidden: false }));
    // до 90 запросов в минуту на игрока (общий лимит сайта): в разговоре — не больше ~24
    expect(60_000 / pollDelay({ inRoom: true, negotiating: false, ringing: false, hidden: false })).toBeLessThanOrEqual(24);
  });

  it('Opus: FEC и DTX добавляются, свои параметры не дублируются', () => {
    const sdp = 'v=0\r\nm=audio 9 UDP/TLS/RTP/SAVPF 111\r\na=rtpmap:111 opus/48000/2\r\na=fmtp:111 minptime=10;useinbandfec=0\r\n';
    const out = tuneOpus(sdp);
    expect(out).toMatch(/a=fmtp:111 minptime=10;useinbandfec=1;usedtx=1;stereo=0;maxaveragebitrate=40000/);
    expect(out.match(/useinbandfec/g)).toHaveLength(1);
    expect(tuneOpus('v=0\r\na=rtpmap:111 opus/48000/2\r\n')).toMatch(/a=rtpmap:111 opus\/48000\/2\r\na=fmtp:111 useinbandfec=1/);
  });
});

describe('G28-6: незнакомцу — без своего адреса', () => {
  it('raddr relay-кандидата обнуляется', () => {
    expect(stripRaddr('candidate:3 1 udp 41885439 203.0.113.5 3478 typ relay raddr 85.10.20.30 rport 50001 generation 0')).toBe(
      'candidate:3 1 udp 41885439 203.0.113.5 3478 typ relay raddr 0.0.0.0 rport 0 generation 0',
    );
  });
});

describe('«не засыпать»: голосовой и «Смотреть друга» не выключают друг друга', () => {
  it('причины складываются', async () => {
    await keepAwake('watch', true);
    await keepAwake('voice', true);
    await keepAwake('voice', false);
    expect(awakeReasons()).toEqual(['watch']);
    await keepAwake('watch', false);
    expect(awakeReasons()).toEqual([]);
  });
});

describe('голосовой закрыт флагом сборки', () => {
  it('страницы и App не импортируют голосовой статически — только loadVoice*/import type', () => {
    // с 2.0.1 голос в обычной сборке; выключить при сборке — VITE_VORDA_VOICE=0, на проде — VOICE_ENABLED сайта
    expect(src('./flag.ts')).toMatch(/VOICE_ON: boolean = import\.meta\.env\.VITE_VORDA_VOICE !== '0'/);
    for (const page of ['../../pages/Friends.svelte', '../../pages/Settings.svelte', '../../App.svelte', '../components/PartyLobby.svelte']) {
      const text = src(page);
      expect(text, page).not.toMatch(/^\s*import (?!type)[^;]*voice\/(voice\.svelte|VoiceDock|VoiceSettings|rtc|audio|api)/m);
    }
  });
});
