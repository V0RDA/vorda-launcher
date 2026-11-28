// «Смотреть друга»: откуда берётся картинка у стримера.
// - window: окно игры через getDisplayMedia (WebView2/Chromium). Окно выбирает сам игрок — один раз за игру; это и есть
//   явное согласие. Этап 2 — захват окна в ядре (Windows.Graphics.Capture) без выбора (docs/features/watch.md §9).
// - test: тестовая картинка — для проверки без Minecraft (на ВМ без OpenGL) и для «Проверка: тестовая картинка».
// Скрытие чата делается здесь же, до кодирования: зритель чат не получает вообще.
//
// Важно: во время игры лаунчер свёрнут, страница не рисуется. Поэтому кадры идут через MediaStreamTrackProcessor /
// MediaStreamTrackGenerator и OffscreenCanvas — им отрисовка страницы не нужна. canvas.captureStream в свёрнутом
// окне замирает; он остаётся только запасным путём для движков без этих API.

import { call } from '../bridge';

export type SourceKind = 'window' | 'test';
export interface Source {
  kind: SourceKind;
  stream: MediaStream;
  /** высота кадра источника — от неё считается scaleResolutionDownBy */
  height: number;
  /** источник закончился сам (игрок нажал «Прекратить доступ», окно игры закрылось) */
  onended: (() => void) | null;
  stop(): void;
}

type Ctx2D = CanvasRenderingContext2D | OffscreenCanvasRenderingContext2D;
interface GeneratorTrack extends MediaStreamTrack {
  writable: WritableStream<VideoFrame>;
}
const G = globalThis as unknown as {
  MediaStreamTrackGenerator?: new (init: { kind: 'video' }) => GeneratorTrack;
  MediaStreamTrackProcessor?: new (init: { track: MediaStreamTrack }) => { readable: ReadableStream<VideoFrame> };
};
/** Счётчики кадров для отладки и проверки (видны в __vordaWatchStats в режиме разработки). */
export const frameStats = { drawn: 0, written: 0, skipped: 0, masked: 0, maskErrors: 0 };
if (import.meta.env.DEV && typeof window !== 'undefined') Object.assign(window, { __vordaWatchStats: frameStats });
/** Кадры без отрисовки страницы (Chromium / WebView2 94+). */
export const breakout = typeof G.MediaStreamTrackGenerator === 'function' && typeof G.MediaStreamTrackProcessor === 'function' && typeof OffscreenCanvas === 'function' && typeof VideoFrame === 'function';

/** Тики без троттлинга свёрнутой страницы: таймеры воркера Chromium не душит так, как таймеры страницы. */
function ticker(fps: number, tick: () => void): () => void {
  try {
    const code = `let t=setInterval(()=>postMessage(0),${Math.round(1000 / fps)});onmessage=()=>{clearInterval(t);close()}`;
    const url = URL.createObjectURL(new Blob([code], { type: 'text/javascript' }));
    const w = new Worker(url);
    URL.revokeObjectURL(url);
    w.onmessage = tick;
    return () => w.postMessage(0);
  } catch {
    const t = setInterval(tick, 1000 / fps);
    return () => clearInterval(t);
  }
}

/** Кадр тестовой «игры»: небо, земля из блоков, прыгающие кубы, чат, часы и номер кадра — видно и движение, и задержку. */
function drawScene(g: Ctx2D, n: number, fps: number, W: number, H: number, nick: string) {
  const B = 40,
    t = n / fps;
  const sky = g.createLinearGradient(0, 0, 0, H * 0.6);
  sky.addColorStop(0, '#4a7bd1');
  sky.addColorStop(1, '#9cc4f2');
  g.fillStyle = sky;
  g.fillRect(0, 0, W, H);
  g.fillStyle = '#ffe28a';
  g.fillRect(W / 2 + Math.cos(t / 3) * 420 - 30, 160 + Math.sin(t / 3) * 60 - 30, 60, 60);
  const off = (t * 120) % B;
  for (let x = -B; x < W + B; x += B) {
    for (let y = Math.floor((H * 0.62) / B) * B; y < H; y += B) {
      const top = y < H * 0.62 + B;
      g.fillStyle = top ? '#5fa83c' : (((x + y) / B) | 0) % 3 ? '#7a5534' : '#6b4a2d';
      g.fillRect(x - off, y, B - 1, B - 1);
    }
  }
  for (let i = 0; i < 5; i++) {
    const x = ((((i * 260 + t * 80 * (i % 2 ? 1 : -1)) % (W + 120)) + W + 120) % (W + 120)) - 60;
    const y = H * 0.62 - 60 - Math.abs(Math.sin(t * 3 + i)) * 50;
    g.fillStyle = ['#e85d5d', '#58c27d', '#f2a36c', '#8f7cf2', '#e8e8e8'][i];
    g.fillRect(x, y, 60, 60);
    g.fillStyle = '#111';
    g.fillRect(x + 12, y + 18, 10, 10);
    g.fillRect(x + 38, y + 18, 10, 10);
  }
  // «чат» внизу слева — его закрывает «Скрыть чат»
  g.fillStyle = 'rgba(0,0,0,.45)';
  g.fillRect(8, H - 190, 520, 150);
  g.fillStyle = '#fff';
  g.font = '22px monospace';
  ['<Vanya> го в незер', '<' + nick + '> щас, допилю ферму', '<Kot> у кого есть алмазы?'].forEach((s, i) => g.fillText(s, 20, H - 155 + i * 36));
  g.fillStyle = 'rgba(0,0,0,.55)';
  g.fillRect(W - 330, 14, 316, 74);
  g.fillStyle = '#6be0c4';
  g.font = 'bold 26px monospace';
  g.fillText(new Date().toLocaleTimeString('ru-RU', { hour12: false }) + '.' + String(Date.now() % 1000).padStart(3, '0'), W - 316, 46);
  g.fillStyle = '#fff';
  g.font = '20px monospace';
  g.fillText(`ТЕСТ · кадр ${n}`, W - 316, 76);
}

export function testSource(nick = 'VORDA', fps = 30): Source {
  const W = 1280,
    H = 720;
  let n = 0;
  if (breakout) {
    const c = new OffscreenCanvas(W, H);
    const g = c.getContext('2d', { alpha: false })!;
    const track = new G.MediaStreamTrackGenerator!({ kind: 'video' });
    const writer = track.writable.getWriter();
    // время начала незавершённой записи: кодировщик не успевает — пропускаем кадр, а не копим очередь;
    // запись висит дольше секунды — считаем её потерянной, иначе источник замёрз бы навсегда
    let busySince = 0;
    const stopTick = ticker(fps, () => {
      const now = performance.now();
      if (busySince && now - busySince < 1000) return void frameStats.skipped++;
      busySince = now;
      drawScene(g, ++n, fps, W, H, nick);
      frameStats.drawn++;
      const frame = new VideoFrame(c, { timestamp: Math.round(now * 1000) });
      writer.write(frame).then(
        () => {
          busySince = 0;
          frameStats.written++;
        },
        () => {
          busySince = 0;
          frame.close();
        },
      );
    });
    return {
      kind: 'test',
      stream: new MediaStream([track]),
      height: H,
      onended: null,
      stop() {
        stopTick();
        void writer.close().catch(() => undefined);
        track.stop();
      },
    };
  }
  const c = document.createElement('canvas');
  c.width = W;
  c.height = H;
  const g = c.getContext('2d', { alpha: false })!;
  const draw = () => drawScene(g, ++n, fps, W, H, nick);
  draw();
  const stream = c.captureStream(fps);
  const stopTick = ticker(fps, draw);
  return {
    kind: 'test',
    stream,
    height: H,
    onended: null,
    stop() {
      stopTick();
      stream.getTracks().forEach((t) => t.stop());
    },
  };
}

/** Окно игры: Chromium показывает выбор окна. Нужен жест игрока (клик) — вызывать прямо из обработчика клика. */
export async function windowSource(): Promise<Source> {
  if (!navigator.mediaDevices?.getDisplayMedia) throw new Error('Эта версия WebView2 не умеет показывать окна. Обнови Microsoft Edge WebView2.');
  // ядро разрешает один захват в течение 30 с только после явного «Начать показ» (webperm.rs); жест клика держится 5 с
  await call('watch_arm', { kind: 'screen', on: true });
  const stream = await navigator.mediaDevices.getDisplayMedia({
    video: { displaySurface: 'window', frameRate: { ideal: 30, max: 30 }, height: { ideal: 720, max: 1080 } },
    audio: false,
    // не предлагать показать сам лаунчер и не переключать окно на лету
    selfBrowserSurface: 'exclude',
    surfaceSwitching: 'exclude',
    monitorTypeSurfaces: 'exclude',
  } as DisplayMediaStreamOptions);
  const track = stream.getVideoTracks()[0];
  const src: Source = {
    kind: 'window',
    stream,
    height: track.getSettings().height ?? 720,
    onended: null,
    stop: () => stream.getTracks().forEach((t) => t.stop()),
  };
  track.addEventListener('ended', () => src.onended?.());
  return src;
}

/** Прямоугольник чата Minecraft (левый нижний угол) в долях кадра: ширина чата по умолчанию 320 из 854 GUI-пикселей. */
export const CHAT_RECT = { x: 0, y: 0.5, w: 0.46, h: 0.5 };

function paintMask(g: Ctx2D, w: number, h: number) {
  const r = { x: CHAT_RECT.x * w, y: CHAT_RECT.y * h, w: CHAT_RECT.w * w, h: CHAT_RECT.h * h };
  g.fillStyle = '#14161c';
  g.fillRect(r.x, r.y, r.w, r.h);
  g.fillStyle = 'rgba(255,255,255,.4)';
  g.font = `${Math.round(h / 28)}px sans-serif`;
  g.fillText('чат скрыт', r.x + 16, r.y + r.h / 2);
}

/**
 * Замазывает чат перед кодированием. Возвращает новый источник; stop() останавливает и исходный.
 * Основной путь — поток кадров (работает в свёрнутом окне), запасной — <video> → canvas → captureStream.
 */
export function maskChat(src: Source, fps = 30): Source {
  const track = src.stream.getVideoTracks()[0];
  if (breakout) {
    const processor = new G.MediaStreamTrackProcessor!({ track });
    const out = new G.MediaStreamTrackGenerator!({ kind: 'video' });
    let c: OffscreenCanvas | null = null;
    let g: OffscreenCanvasRenderingContext2D | null = null;
    const masker = new TransformStream<VideoFrame, VideoFrame>({
      transform(frame, ctl) {
        // ошибка одного кадра не должна рвать весь поток: кадр пропускаем
        try {
          const w = frame.displayWidth,
            h = frame.displayHeight;
          if (!c || c.width !== w || c.height !== h) {
            c = new OffscreenCanvas(w, h);
            g = c.getContext('2d', { alpha: false });
          }
          g!.drawImage(frame, 0, 0, w, h);
          paintMask(g!, w, h);
          ctl.enqueue(new VideoFrame(c, { timestamp: frame.timestamp, duration: frame.duration ?? undefined }));
          frameStats.masked++;
        } catch {
          frameStats.maskErrors++;
        } finally {
          frame.close();
        }
      },
    });
    void processor.readable
      .pipeThrough(masker)
      .pipeTo(out.writable)
      .catch(() => undefined);
    const masked: Source = {
      kind: src.kind,
      stream: new MediaStream([out]),
      height: src.height,
      onended: null,
      stop() {
        out.stop();
        src.stop();
      },
    };
    src.onended = () => masked.onended?.();
    return masked;
  }

  const set = track.getSettings();
  const video = document.createElement('video');
  video.muted = true;
  video.playsInline = true;
  video.srcObject = src.stream;
  void video.play().catch(() => undefined);
  const c = document.createElement('canvas');
  c.width = set.width ?? 1280;
  c.height = set.height ?? 720;
  const g = c.getContext('2d', { alpha: false })!;
  const draw = () => {
    if (video.readyState < 2) return;
    if (video.videoWidth && c.width !== video.videoWidth) {
      c.width = video.videoWidth;
      c.height = video.videoHeight;
    }
    g.drawImage(video, 0, 0, c.width, c.height);
    paintMask(g, c.width, c.height);
  };
  const stopTick = ticker(fps, draw);
  const stream = c.captureStream(fps);
  const masked: Source = {
    kind: src.kind,
    stream,
    height: src.height,
    onended: null,
    stop() {
      stopTick();
      stream.getTracks().forEach((t) => t.stop());
      video.srcObject = null;
      src.stop();
    },
  };
  src.onended = () => masked.onended?.();
  return masked;
}
