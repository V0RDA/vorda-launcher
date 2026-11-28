// Мок музея для браузера (npm run dev без Tauri): демо-снимки «из игры», лента друзей, лайки, жалобы.
import { DEMO, colorLook, encodeVmus, toBase64 } from './demo';
import { decodeVmus, fromBase64, type Build } from './vmus';
import type { Card, LocalBuild, Look, Visibility } from './api';

const wait = (ms = 160) => new Promise((r) => setTimeout(r, ms));
const builds: Build[] = DEMO.map((f) => f());
const files = new Map<string, string>();
const local: LocalBuild[] = builds.slice(0, 2).map((b, i) => ({
  id: `demo-pack/2026112${i}-1405${i}0`,
  pack: 'demo-pack',
  title: b.title,
  size: [b.sx, b.sy, b.sz],
  blocks: b.blocks,
  palette: b.palette.length,
  mc: b.mc,
  bytes: 0,
  savedAt: Date.now() - (i + 1) * 3_600_000,
  error: null,
}));
local.push({ id: 'demo-pack/20261118-120000', pack: 'demo-pack', title: '20261118-120000', size: [0, 0, 0], blocks: 0, palette: 0, mc: '', bytes: 71, savedAt: Date.now() - 2 * 864e5, error: 'Файл постройки повреждён.' });

const author = (id: string, nickname: string) => ({ id, nickname, avatar: 'traveler', avatarUrl: null });
const site: (Card & { data: string })[] = [];
// Один раз на сессию: параллельные запросы ждут тот же засев (иначе ленты задвоятся).
let seeded: Promise<void> | null = null;
const seed = () => (seeded ??= fill());
async function fill() {
  const people = [author('u-alex', 'AlexStone'), author('u-mira', 'Mira_Craft'), author('u-kot', 'KotikPro')];
  for (const [i, b] of builds.entries()) {
    site.push({
      id: 'demo' + 'x'.repeat(17) + i,
      title: b.title,
      visibility: i === 1 ? 'all' : 'friends',
      mc: b.mc,
      size: [b.sx, b.sy, b.sz],
      blocks: b.blocks,
      likes: [12, 48, 7][i],
      views: [40, 210, 19][i],
      liked: i === 1,
      hosting: i === 0,
      mine: false,
      createdAt: new Date(Date.now() - (i + 1) * 5 * 3_600_000).toISOString(),
      author: people[i],
      data: toBase64(await encodeVmus(b)),
    });
  }
}
async function fileOf(id: string): Promise<string> {
  const hit = files.get(id);
  if (hit) return hit;
  const i = local.findIndex((l) => l.id === id);
  if (i < 0 || local[i].error) throw new Error(local[i]?.error ?? 'Снимок не найден.');
  const data = toBase64(await encodeVmus({ ...builds[i], title: local[i].title }));
  files.set(id, data);
  return data;
}
const strip = ({ data: _d, ...c }: Card & { data: string }) => c;
const viewed = new Set<string>();

export const mockBackend = {
  async call<R>(cmd: string, args: Record<string, unknown> = {}): Promise<R> {
    await wait();
    const id = String(args.id ?? '');
    switch (cmd) {
      case 'museum_local_list':
        return local.map((l) => ({ ...l })) as R;
      case 'museum_local_read':
        return (await fileOf(id)) as R;
      case 'museum_local_rename': {
        const l = local.find((x) => x.id === id);
        if (!l) throw new Error('Снимок не найден.');
        l.title = String(args.title).trim().slice(0, 48) || l.title;
        files.delete(id);
        return { ...l } as R;
      }
      case 'museum_local_delete': {
        const i = local.findIndex((x) => x.id === id);
        if (i >= 0) local.splice(i, 1);
        return undefined as R;
      }
      case 'museum_textures':
        return colorLook(args.palette as string[]) as Look as R;
      // Зал Музея (hall.ts): скриншотов в браузере нет, схема «кладётся» понарошку.
      case 'shots_list':
        return [{ id: 'demo-pack/2026-11-27_18.45.02.png', pack: 'demo-pack', packName: 'Demo Pack', file: '2026-11-27_18.45.02.png', bytes: 2_400_000, width: 1280, height: 720, takenAt: Date.now() - 3_600_000 }] as R;
      case 'shots_read': {
        // Нарисованный «скриншот»: небо, солнце, холмы — чтобы проверить обрезку без игры.
        const c = document.createElement('canvas');
        c.width = 1280;
        c.height = 720;
        const g = c.getContext('2d')!;
        const sky = g.createLinearGradient(0, 0, 0, 720);
        sky.addColorStop(0, '#2b3a78');
        sky.addColorStop(1, '#f0a35e');
        g.fillStyle = sky;
        g.fillRect(0, 0, 1280, 720);
        g.fillStyle = '#ffd76a';
        g.fillRect(860, 300, 120, 120);
        g.fillStyle = '#3e7d3a';
        for (let x = 0; x < 1280; x += 40) g.fillRect(x, 520 - ((x * 7) % 90), 40, 300);
        const blob = await new Promise<Blob>((r) => c.toBlob((b) => r(b!), 'image/png'));
        return (await blob.arrayBuffer()) as R;
      }
      case 'museum_export_schem':
        return ['C:\VORDA\instances\demo\schematics\vorda_build_demo.schem'] as R;
    }
    throw new Error('unknown command ' + cmd);
  },
  async api<R>(method: string, route: string, body: Record<string, unknown> = {}): Promise<R> {
    await wait();
    await seed();
    const [, a, b] = route.split('/');
    // Зал Музея: лента, неделя с конкурсом, автор — из тех же демо-построек.
    const work = (c: Card & { data: string }, extra: Record<string, unknown> = {}) => ({ ...strip(c), type: 'build', pack: 'Demo Pack', ...extra });
    const contest = {
      id: 'mc_demo', title: 'Зимний замок', theme: 'Замок, засыпанный снегом', about: 'Постройка до 64×64×64. Снег, лёд, гирлянды — всё, что дарит зиму.',
      kinds: 'build', startsAt: new Date(Date.now() - 2 * 864e5).toISOString(), endsAt: new Date(Date.now() + 4 * 864e5 + 5 * 3_600_000).toISOString(),
      voteUntil: new Date(Date.now() + 6 * 864e5).toISOString(), prizes: [{ place: 1, vords: 500, plusDays: 7 }, { place: 2, vords: 300 }, { place: 3, vords: 150 }], phase: 'open', winners: null,
    };
    if (method === 'POST' && route === 'museum/media') {
      const data = String(body.data ?? '');
      // как сайт: только JPEG (FF D8 … FF D9) и постер
      if (!data.startsWith('/9j/') || !String(body.poster ?? '').startsWith('/9j/')) throw new Error('Это не JPEG.');
      return { ok: true, id: 'shot' + Math.random().toString(36).slice(2, 12).padEnd(18, 'z'), review: body.visibility === 'all' ? 'pending' : null } as R;
    }
    if (method === 'GET' && a?.startsWith('feed')) return { items: (route.includes('scope=friends') ? site : site.filter((x) => x.visibility === 'all')).map((c) => work(c)) } as R;
    if (method === 'GET' && route === 'museum/week')
      return { week: '2026-11-30', pickedWeek: '2026-11-30', picks: site.slice(1, 2).map((c) => work(c, { note: 'Лучшие окна сезона' })), top: site.map((c, i) => work(c, { weekLikes: 9 - i })), contest: { ...contest, entries: 3 } } as R;
    if (method === 'GET' && route === 'museum/contests') return { items: [contest] } as R;
    if (method === 'GET' && a === 'contests' && b) return { ...contest, items: site.map((c) => work(c, { votedByMe: false })), votesLeft: 3, myEntry: null } as R;
    if (a === 'contests') return { ok: true, review: 'pending' } as R;
    if (method === 'GET' && a === 'author') {
      const own = site.filter((x) => x.author.id === b);
      return { author: { ...(own[0]?.author ?? author(b, 'Игрок')), since: '2026-09-01T00:00:00Z', works: own.length, likes: own.reduce((n, x) => n + x.likes, 0), wins: b === 'u-mira' ? [{ contest: 'Осенний сад', place: 1, at: '2026-11-01' }] : [], trusted: true }, items: own.map((c) => work(c)) } as R;
    }
    if (method === 'GET' && route === 'museum/mine') {
      const items = site.filter((s) => s.mine).map(strip);
      return { items, limits: { builds: 60, bytes: 6_000_000, used: items.length * 900 } } as R;
    }
    if (method === 'GET' && route === 'museum/friends') return { items: site.filter((s) => !s.mine).map(strip) } as R;
    if (method === 'GET' && route === 'museum/public') return { items: site.filter((s) => s.visibility === 'all').map(strip) } as R;
    if (method === 'GET' && a === 'user') return { items: site.filter((s) => s.author.id === b).map(strip) } as R;
    if (method === 'POST' && route === 'museum') {
      const build = await decodeVmus(fromBase64(String(body.data)));
      const id = 'mine' + Math.random().toString(36).slice(2, 12).padEnd(18, 'z');
      site.unshift({
        id, title: String(body.title || build.title), visibility: body.visibility as Visibility, mc: build.mc, size: [build.sx, build.sy, build.sz], blocks: build.blocks,
        likes: 0, views: 0, liked: false, hosting: false, mine: true, status: 'ok', createdAt: new Date().toISOString(), author: author('me', 'Я'), data: String(body.data),
      });
      return { ok: true, id } as R;
    }
    const card = site.find((s) => s.id === a);
    if (!card) throw new Error('Постройка не найдена.');
    if (method === 'GET' && !b) return { ...card } as R;
    if (b === 'view') {
      if (!card.mine && !viewed.has(card.id)) {
        viewed.add(card.id);
        card.views++;
      }
      return { views: card.views } as R;
    }
    if (b === 'like') {
      const on = method === 'POST';
      if (on !== card.liked) card.likes += on ? 1 : -1;
      card.liked = on;
      return { likes: card.likes, liked: on } as R;
    }
    if (b === 'report') return { ok: true } as R;
    if (method === 'PUT') {
      Object.assign(card, body);
      return { ok: true } as R;
    }
    if (method === 'DELETE') {
      site.splice(site.indexOf(card), 1);
      return { ok: true } as R;
    }
    throw new Error('Раздел не найден.');
  },
};
