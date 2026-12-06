// Мок «Ателье игроков» для превью в браузере: лента из нарисованных кодом работ (как в концепте 04.12), свои работы
// со всеми статусами, покупка с балансом мока, лимиты как на сайте. Без сети.
import { ATELIER_DEFAULTS, type AtelierCommands, type AtelierMine, type AtelierMineWork, type AtelierOwned, type AtelierWork } from './atelier';
import { mockWalletSpend, mockWalletTotal } from './shop-mock';

type Handlers = { [K in keyof AtelierCommands]: (a: AtelierCommands[K][0]) => Promise<AtelierCommands[K][1]> };
const N = (h: string) => parseInt(h.slice(1), 16);
const mix = (a: string, b: string, t: number) => {
  const x = N(a), y = N(b);
  const ch = (s: number) => Math.round(((x >> s) & 255) * (1 - t) + ((y >> s) & 255) * t);
  return (ch(16) << 16) | (ch(8) << 8) | ch(0);
};
const cape = (f: (x: number, y: number) => number) => Array.from({ length: 160 }, (_, i) => f(i % 10, Math.floor(i / 10)));
const ART: Record<string, number[]> = {
  wave: cape((x, y) => (Math.sin(x * 0.9 + y * 0.55) > 0.35 ? N('#5bc6fa') : Math.sin(x * 0.5 - y * 0.8) > 0.6 ? N('#f4efe6') : mix('#1a2a6c', '#3a3f7a', y / 15))),
  sunset: cape((x, y) => (y > 11 ? (Math.abs(x - 4.5) < 2 - (y - 12) * 0.3 ? N('#0b0b0e') : N('#24182c')) : (x - 4.5) ** 2 + (y - 9) ** 2 < 6 ? N('#ffd36b') : mix('#ff6b3d', '#3a3f7a', y / 11))),
  heart: cape((x, y) => {
    const H = ['..........', '.##....##.', '####..####', '##########', '##########', '.########.', '..######..', '...####...', '....##....'];
    const r = H[y - 4];
    return r && r[x] === '#' ? (y < 6 && x % 4 === 1 ? N('#ffb0b0') : N('#d84a4a')) : mix('#24182c', '#3a1d33', y / 15);
  }),
  slime: cape((x, y) => (y > 3 && y < 13 && x > 1 && x < 8 ? ((x === 3 || x === 6) && y === 7 ? N('#0b0b0e') : y === 10 && x > 3 && x < 6 ? N('#2c5a2a') : N('#6be0a0')) : mix('#3f7f3a', '#1f3f1d', y / 15))),
  check: cape((x, y) => ((Math.floor(x / 2) + Math.floor(y / 2)) % 2 ? N('#3f7f3a') : x % 4 === 1 || y % 4 === 1 ? N('#ffd36b') : N('#1f3f1d'))),
  stripes: cape((x) => (x % 3 === 0 ? N('#f4efe6') : N('#f2a36c'))),
  amethyst: cape((x, y) => ((x + y) % 5 === 0 ? N('#f4efe6') : Math.abs(x - 4.5) + Math.abs(y - 7.5) < 4 ? N('#b79cff') : mix('#24182c', '#3a2a6a', y / 15))),
  night: cape((x, y) => ((x * 7 + y * 13) % 17 === 0 ? N('#f4efe6') : (x - 7) ** 2 + (y - 3) ** 2 < 3 ? N('#ffd36b') : mix('#0b0b0e', '#3a3f7a', y / 15))),
  frost: cape((x, y) => ((x === 4 || x === 5 || y === 7 || Math.abs(x - 4.5) === Math.abs(y - 7.5)) && Math.abs(y - 7.5) < 5 ? N('#f4efe6') : mix('#5bc6fa', '#3a3f7a', y / 15))),
};
const tag = Array.from({ length: 256 }, (_, i) => {
  const x = i % 16, y = Math.floor(i / 16);
  const V = ['................', '................', '.##....##.......', '.##....##..####.', '..##..##..##..##', '..##..##..##..##', '...####...##..##', '....##.....####.'];
  const r = V[y - 4];
  return r && r[x] === '#' ? N('#ff6b3d') : y > 12 && y < 14 && x > 1 && x < 14 ? N('#ffd36b') : -1;
});
const smile = Array.from({ length: 256 }, (_, i) => {
  const x = i % 16, y = Math.floor(i / 16), d = (x - 7.5) ** 2 + (y - 7.5) ** 2;
  if (d > 49) return -1;
  if (d > 36) return N('#0b0b0e');
  if ((x === 5 || x === 10) && (y === 5 || y === 6)) return N('#0b0b0e');
  if (y === 10 && x > 4 && x < 11) return N('#0b0b0e');
  if (y === 9 && (x === 4 || x === 11)) return N('#0b0b0e');
  return N('#ffd36b');
});

const work = (id: string, name: string, nick: string, pixels: number[], price: number, likes: number, sales: number, week: number, kind: 'cape' | 'graffiti' = 'cape'): AtelierWork =>
  ({ id, kind, name, price, pixels, likes, sales, week, author: { nickname: nick }, mine: false, liked: false, owned: false });
const feed: AtelierWork[] = [
  work('a1b2c3d4e5', 'Неоновая волна', 'Kira_mur', ART.wave, 60, 412, 1204, 96),
  work('b2c3d4e5f6', 'Закат над Краем', 'dima_r', ART.sunset, 60, 338, 860, 71),
  work('c3d4e5f6a7', 'Пиксельное сердце', 'lisa.pix', ART.heart, 40, 290, 740, 64),
  work('d4e5f6a7b8', 'Слизень', 'tim4ik', ART.slime, 40, 214, 510, 40),
  work('e5f6a7b8c9', 'Йо', 'Kira_mur', tag, 40, 120, 260, 22, 'graffiti'),
  work('f6a7b8c9d0', 'Лесная клетка', 'max_craft', ART.check, 40, 156, 330, 18),
  work('a7b8c9d0e1', 'Рыжие полосы', 'lisa.pix', ART.stripes, 40, 131, 290, 15),
  work('b8c9d0e1f2', 'Смайл', 'vova_mc', smile, 40, 77, 140, 9, 'graffiti'),
  work('c9d0e1f2a3', 'Аметист', 'vova_mc', ART.amethyst, 90, 98, 170, 8),
  work('d0e1f2a3b4', 'Полярная ночь', 'Kira_mur', ART.night, 60, 87, 150, 6),
];
// купленное переживает перезагрузку превью, как на сайте
const OWNED = 'vorda.mock.atelier.owned';
try {
  const ids: unknown = JSON.parse(localStorage.getItem(OWNED) || '[]');
  if (Array.isArray(ids)) for (const w of feed) w.owned = ids.includes(w.id);
} catch {
  /* нет хранилища (тесты) */
}
const keepOwned = () => {
  try {
    localStorage.setItem(OWNED, JSON.stringify(feed.filter((w) => w.owned).map((w) => w.id)));
  } catch {
    /* нет хранилища */
  }
};
const mine: AtelierMineWork[] = [
  { id: 'aa11bb22cc', kind: 'cape', name: 'Изморозь', price: 60, pixels: ART.frost, status: 'approved', reason: null, sales: 38, likes: 54, earned: 1140, createdAt: '2026-12-01T10:00:00Z' },
  { id: 'bb22cc33dd', kind: 'cape', name: 'Северяне', price: 40, pixels: ART.check.map((p) => p ^ 0x203040), status: 'pending', reason: null, sales: 0, likes: 0, earned: 0, createdAt: '2026-12-05T09:00:00Z' },
  { id: 'cc33dd44ee', kind: 'cape', name: 'Свуш', price: 60, pixels: ART.stripes.map((p) => p ^ 0x102010), status: 'rejected', reason: 'Логотип или знак бренда: знак Nike по центру', sales: 0, likes: 0, earned: 0, createdAt: '2026-12-04T18:00:00Z' },
];
const D = ATELIER_DEFAULTS.limits;
const left = () => ({ pending: Math.max(0, D.pending - mine.filter((w) => w.status === 'pending').length), today: Math.max(0, D.daily - mine.filter((w) => Date.now() - Date.parse(w.createdAt) < 864e5).length) });
const mineOut = (): AtelierMine => ({ items: mine.map((w) => ({ ...w })), earnedWeek: 214, left: left() });
const wait = (ms = 220) => new Promise((r) => setTimeout(r, ms));

export const atelierMock: Handlers = {
  async atelier_rules() {
    return ATELIER_DEFAULTS;
  },
  async atelier_feed({ sort, kind = '', offset = 0 }) {
    await wait(260);
    const list = feed.filter((w) => !kind || w.kind === kind).slice().sort(sort === 'new' ? (a, b) => (a.id < b.id ? 1 : -1) : (a, b) => b.week - a.week || b.likes - a.likes);
    return { items: list.slice(offset, offset + 24).map((w) => ({ ...w })), next: list.length > offset + 24 ? offset + 24 : null };
  },
  async atelier_mine() {
    await wait();
    return mineOut();
  },
  async atelier_owned() {
    const out: AtelierOwned[] = [
      ...mine.filter((w) => w.status === 'approved').map((w) => ({ id: w.id, item: 'atelier-' + w.id, kind: w.kind, slot: w.kind, name: w.name, pixels: w.pixels, author: { nickname: 'Ты' }, mine: true })),
      ...feed.filter((w) => w.owned).map((w) => ({ id: w.id, item: 'atelier-' + w.id, kind: w.kind, slot: w.kind, name: w.name, pixels: w.pixels, author: w.author, mine: false })),
    ];
    return out;
  },
  async atelier_submit({ kind, name, price, pixels }) {
    await wait(500);
    const l = left();
    if (!l.pending) throw new Error(`На проверке уже ${D.pending} работы — дождись ответа по ним.`);
    if (!l.today) throw new Error(`За сутки — не больше ${D.daily} отправок. Возвращайся завтра.`);
    const { min, max } = ATELIER_DEFAULTS.price;
    if (!Number.isInteger(price) || price < min || price > max) throw new Error(`Цена — целое число вордов от ${min} до ${max}.`);
    if (/nike|найк|adidas|адидас/i.test(name)) throw new Error('Без названий брендов и чужих игр — их рисунки нельзя продавать.');
    const key = pixels.join(',');
    if (feed.some((w) => w.pixels.join(',') === key)) throw new Error('Такая работа уже есть у другого автора — копии не принимаем.');
    mine.unshift({ id: Math.random().toString(16).slice(2, 12).padEnd(10, '0'), kind, name: name.trim(), price, pixels: pixels.slice(), status: 'pending', reason: null, sales: 0, likes: 0, earned: 0, createdAt: new Date().toISOString() });
    return mineOut();
  },
  async atelier_buy({ id, bonus = 0 }) {
    await wait(400);
    const w = feed.find((x) => x.id === id);
    if (!w) return { ok: false, code: 'unknown', message: 'Эта работа больше не продаётся.' };
    if (w.owned) return { ok: true, duplicate: true, balance: mockWalletTotal() };
    const balance = mockWalletSpend(w.price, `Ателье: ${w.name}`, bonus);
    if (balance === null) return { ok: false, code: 'short', message: `Не хватает вордов: нужно ${w.price}, на балансе ${mockWalletTotal()}.` };
    w.owned = true;
    keepOwned();
    w.sales++;
    w.week++;
    return { ok: true, duplicate: false, balance };
  },
  async atelier_like({ id, on }) {
    const w = feed.find((x) => x.id === id);
    if (!w) throw new Error('Работа не найдена.');
    if (w.liked !== on) w.likes += on ? 1 : -1;
    w.liked = on;
    return { liked: on, likes: w.likes };
  },
  async atelier_withdraw({ id }) {
    await wait();
    const w = mine.find((x) => x.id === id);
    if (w?.status === 'pending') { w.status = 'rejected'; w.reason = 'Отозвана автором'; }
    else if (w?.status === 'approved') w.status = 'withdrawn';
    return mineOut();
  },
};
