// @ts-nocheck — тест читает исходники через node:fs; типов node в app нет (svelte-check), vitest их не требует.
// Регрессионные тесты безопасности: «секретные» функции (Кинолента, Пульс, Музей, «Смотреть друга») в интерфейсе.
import { afterEach, describe, expect, it, vi } from 'vitest';
import { readFileSync } from 'node:fs';

const calls: { cmd: string; args: unknown }[] = [];
vi.mock('./bridge', () => ({
  call: vi.fn(async (cmd: string, args: unknown) => {
    calls.push({ cmd, args });
    if (cmd === 'watch_poll') return { state: 'ready', signals: [] };
    return undefined;
  }),
}));

const src = (rel: string) => readFileSync(new URL(rel, import.meta.url), 'utf8');
const SDP_AUDIO_OFFER = 'v=0\r\no=- 1 2 IN IP4 127.0.0.1\r\ns=-\r\nt=0 0\r\na=fingerprint:sha-256 AA:BB\r\nm=audio 9 UDP/TLS/RTP/SAVPF 111\r\n';

/** Минимальный RTCPeerConnection: зрителю пришло перезапуск-предложение с аудиодорожкой. */
class FakePC {
  localDescription: { type: string; sdp: string } | null = null;
  remoteDescription: unknown = null;
  signalingState = 'stable';
  connectionState = 'new';
  onicecandidate: unknown = null;
  ontrack: unknown = null;
  onconnectionstatechange: unknown = null;
  dc = { readyState: 'open', onmessage: null as null | ((e: { data: string }) => void), send: vi.fn(), addEventListener() {} };
  audio = { receiver: { track: { kind: 'audio' } }, currentDirection: 'recvonly', direction: 'recvonly', sender: { replaceTrack: vi.fn(async () => {}) } };
  createDataChannel() {
    return this.dc;
  }
  async setRemoteDescription(d: unknown) {
    this.remoteDescription = d;
  }
  async createAnswer() {
    return { type: 'answer', sdp: 'v=0\r\na=fingerprint:sha-256 CC:DD\r\n' };
  }
  async setLocalDescription(d: { type: string; sdp: string }) {
    this.localDescription = d;
  }
  getTransceivers() {
    return [this.audio];
  }
  getSenders() {
    return [];
  }
  close() {}
}

afterEach(() => {
  vi.unstubAllGlobals();
  calls.length = 0;
});

describe('закрытость в публичной сборке (флаги сборки)', () => {
  it('Кинолента и Музей: только флаги сборки и ленивый import() — статических импортов нет', () => {
    expect(src('./clips/flag.ts')).toMatch(/CLIPS_ON: boolean = import\.meta\.env\.VITE_VORDA_CLIPS === '1'/);
    expect(src('./clips/flag.ts')).toMatch(/loadMoments = CLIPS_ON \? \(\) => import\('\.\/Moments\.svelte'\) : null/);
    for (const page of ['../pages/Home.svelte', '../pages/Profile.svelte']) {
      const text = src(page);
      expect(text).not.toMatch(/^\s*import .*\$lib\/museum/m);
      expect(text).toMatch(/import\.meta\.env\.VITE_VORDA_MUSEUM === '1'/);
    }
  });

  // Проверено, в порядке (исправлено параллельной сессией 20.11 ~18:25): окно, настройки и WebRTC — только через loadWatch*.
  it('«Смотреть друга»: страницы не импортируют watch.svelte / WatchSettings статически', () => {
    for (const page of ['../pages/Friends.svelte', '../pages/Settings.svelte']) {
      const text = src(page);
      expect(text, page).not.toMatch(/^\s*import (?!type).*\$lib\/watch\/watch\.svelte/m);
      expect(text, page).not.toMatch(/^\s*import WatchSettings/m);
    }
  });

  it('R2-1: мост «Смотреть друга» (команды watch_*, маршруты watch/*, STUN) не попадает в публичный tauri-*.js и mock-*.js', () => {
    // watchTauri / watchMock подключаются только под флагом сборки (условие на import.meta.env в том же выражении)
    expect(src('./bridge/tauri.ts')).not.toMatch(/^\s*\.\.\.watchTauri\(call, api\),/m);
    expect(src('./bridge/mock.ts')).not.toMatch(/^\s*\.\.\.watchMock,/m);
  });

  it('R2-2: Пульс закрыт флагом сборки, а не только файлом labs.json, который может создать любой игрок', () => {
    const labs = src('./state/labs.svelte.ts');
    expect(labs).toMatch(/import\.meta\.env\.VITE_VORDA_PULSE === '1'/);
    // карточка и вкладка подключаются только под флагом сборки
    expect(src('../App.svelte')).not.toMatch(/\{#if labs\.pulse\}/);
  });
});

describe('«Смотреть друга»: согласие на микрофон и захват', () => {
  it('R2-3: зритель не включает микрофон по перезапуску переговоров, о котором он не просил', async () => {
    const getUserMedia = vi.fn(async () => ({ getAudioTracks: () => [{ kind: 'audio', enabled: true, stop() {} }] }));
    vi.stubGlobal('navigator', { mediaDevices: { getUserMedia } });
    let pc: FakePC | null = null;
    vi.stubGlobal(
      'RTCPeerConnection',
      class extends FakePC {
        constructor() {
          super();
          pc = this;
        }
      },
    );
    const { ViewerPeer } = await import('./watch/rtc');
    const peer = new ViewerPeer('sess-1', 'wt_token', [], { phase() {}, message() {} });
    // стример (изменённый клиент) без «voice-ask» от зрителя присылает предложение с аудио по каналу данных
    pc!.dc.onmessage!({ data: JSON.stringify({ t: 'sdp', d: { type: 'offer', sdp: SDP_AUDIO_OFFER } }) });
    await new Promise((r) => setTimeout(r, 10));
    peer.close(false);
    expect(calls.some((c) => c.cmd === 'watch_arm' && (c.args as { kind?: string }).kind === 'mic'), 'разрешение ядра на микрофон не взводится').toBe(false);
    expect(getUserMedia).not.toHaveBeenCalled();
    expect(pc!.audio.direction).not.toBe('sendrecv');
  });

  // Проверено, в порядке (взвод добавлен в sources.ts 20.11 ~18:05): без него ядро отменяет захват (webperm.rs).
  it('захват окна взводит разрешение ядра (watch_arm screen) до getDisplayMedia — иначе WebView2 его отменяет', async () => {
    const order: string[] = [];
    const track = { getSettings: () => ({ height: 720 }), addEventListener() {}, stop() {} };
    vi.stubGlobal('navigator', {
      mediaDevices: {
        getDisplayMedia: vi.fn(async () => {
          order.push('getDisplayMedia');
          return { getVideoTracks: () => [track], getTracks: () => [track] };
        }),
      },
    });
    const bridge = await import('./bridge');
    (bridge.call as unknown as ReturnType<typeof vi.fn>).mockImplementation(async (cmd: string, args: unknown) => {
      order.push(cmd + ':' + JSON.stringify(args));
    });
    const { windowSource } = await import('./watch/sources');
    await windowSource();
    expect(order[0]).toBe('watch_arm:{"kind":"screen","on":true}');
    expect(order[1]).toBe('getDisplayMedia');
    (bridge.call as unknown as ReturnType<typeof vi.fn>).mockImplementation(async (cmd: string, args: unknown) => {
      calls.push({ cmd, args });
      return cmd === 'watch_poll' ? { state: 'ready', signals: [] } : undefined;
    });
  });
});
