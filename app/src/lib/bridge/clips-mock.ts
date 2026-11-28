// Мок «Киноленты» для браузера: четыре момента, сборка ролика с прогрессом, ошибки как у ядра.
import type { ClipsApi, ClipsSettings, MomentItem, RenderProgress } from './clips';

const hours = (h: number) => new Date(Date.now() - h * 3_600_000).toISOString();

let items: MomentItem[] = [
  { id: '20261120-184502-boss', type: 'boss', caption: 'Победил Вардена за 1:24', at: hours(1), pack: 'aeronautics', pinned: true, bytes: 14_600_000, seconds: 24.5, hasRaw: true, hasThumb: true, rendered: { at: hours(0.5), bytes: 9_800_000, seconds: 12.8, caption: 'Победил Вардена за 1:24' }, minecraft: '1.21.11' },
  { id: '20261120-171210-find', type: 'find', caption: 'Первые алмазы!', at: hours(2.5), pack: 'aeronautics', pinned: false, bytes: 13_100_000, seconds: 24, hasRaw: true, hasThumb: true, rendered: null, minecraft: '1.21.11' },
  { id: '20261119-220301-death', type: 'death', caption: 'Эпично: упал с 47 блоков', at: hours(22), pack: 'cozy-craft', pinned: false, bytes: 12_400_000, seconds: 23, hasRaw: true, hasThumb: true, rendered: null, minecraft: '1.20.1' },
  { id: '20261117-140000-advancement', type: 'advancement', caption: 'Испытание: «Как мы сюда попали?»', at: hours(74), pack: 'vanilla-plus', pinned: false, bytes: 15_000_000, seconds: 24, hasRaw: true, hasThumb: true, rendered: null, minecraft: '1.21.1' },
];

let settings: ClipsSettings = {
  enabled: true,
  quality: 'auto',
  blurNames: true,
  events: { boss: true, rareKill: true, death: true, find: true, advancement: true, record: true },
  limitMb: 2048,
  style: 'auto',
  length: 15,
  invite: false,
  fullHd: true,
};

const listeners = new Set<(p: RenderProgress) => void>();
const jobs = new Map<string, { canceled: boolean }>();
const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));

const PALETTE: Record<string, [string, string]> = {
  boss: ['#1d2b3a', '#3fb6a8'],
  find: ['#132a3a', '#7fd6ff'],
  death: ['#3a1414', '#ff7a45'],
  advancement: ['#2a1d3a', '#c9a0ff'],
};

/** Превью-заглушка: градиент и «пиксельный» горизонт, как кадр из игры. */
function thumb(item: MomentItem): string {
  const [a, b] = PALETTE[item.type] ?? ['#1b1f27', '#8aa0b8'];
  const blocks = Array.from({ length: 12 }, (_, i) => `<rect x="${i * 30}" y="${130 + ((i * 37) % 23)}" width="30" height="80" fill="${i % 2 ? '#2b3b2b' : '#344a33'}"/>`).join('');
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="360" height="202" viewBox="0 0 360 202"><defs><linearGradient id="g" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="${b}"/><stop offset="1" stop-color="${a}"/></linearGradient></defs><rect width="360" height="202" fill="url(#g)"/>${blocks}<rect x="168" y="96" width="24" height="40" fill="#111" opacity=".7"/></svg>`;
  return URL.createObjectURL(new Blob([svg], { type: 'image/svg+xml' }));
}

export const mockClips: ClipsApi = {
  async status() {
    await wait(120);
    const used = items.reduce((s, i) => s + i.bytes, 0);
    return { ready: true, reason: null, ffmpeg: 'C:\\Program Files\\VORDA\\resources\\ffmpeg\\ffmpeg.exe', ffmpegVersion: 'ffmpeg version n7.1 (мок)', encoder: 'h264_mf', usedBytes: used, limitBytes: settings.limitMb * 1024 * 1024, count: items.length };
  },
  async list() {
    await wait(180);
    return items.map((i) => ({ ...i }));
  },
  async settings(patch) {
    await wait(60);
    if (patch) {
      const { events, ...rest } = patch;
      if (rest.limitMb !== undefined && (rest.limitMb < 512 || rest.limitMb > 20480)) throw new Error('Значение настройки Киноленты вне допустимого.');
      settings = { ...settings, ...rest, events: { ...settings.events, ...(events ?? {}) } };
    }
    return structuredClone(settings);
  },
  async render(id, options) {
    const it = items.find((i) => i.id === id);
    if (!it) throw new Error('Момент не найден — возможно, его удалили.');
    if (jobs.has(id)) throw new Error('Этот ролик уже собирается.');
    const job = { canceled: false };
    jobs.set(id, job);
    try {
      for (let p = 0; p <= 1.0001; p += 0.05) {
        if (job.canceled) throw new Error('Отменено.');
        listeners.forEach((cb) => cb({ id, progress: Math.min(1, p) }));
        await wait(110);
      }
      const caption = options.caption?.trim() || it.caption;
      it.rendered = { at: new Date().toISOString(), bytes: options.fullHd === false ? 5_200_000 : 9_400_000, seconds: options.length ?? settings.length, caption };
      it.caption = caption;
      return { ...it };
    } finally {
      jobs.delete(id);
    }
  },
  async cancel(id) {
    const j = jobs.get(id);
    if (j) j.canceled = true;
    return !!j;
  },
  async onProgress(cb) {
    listeners.add(cb);
    return () => listeners.delete(cb);
  },
  async media(id, kind) {
    const it = items.find((i) => i.id === id);
    if (!it) throw new Error('Момент не найден.');
    if (kind === 'video') throw new Error('В браузере ролик не проигрывается — открой лаунчер.');
    return thumb(it);
  },
  async exportClip(id) {
    await wait(200);
    return `C:\\Users\\Игрок\\Videos\\VORDA\\VORDA-${id}.mp4`;
  },
  async reveal() {
    await wait(50);
  },
  async copy() {
    await wait(80);
  },
  async remove(id) {
    await wait(80);
    items = items.filter((i) => i.id !== id);
  },
  async pin(id, pinned) {
    const it = items.find((i) => i.id === id);
    if (it) it.pinned = pinned;
  },
  async latestInvite() {
    return 'Kx7Pq2mWa9';
  },
};
