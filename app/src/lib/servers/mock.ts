// Мок «Серверов VORDA» для браузерного превью (порт 1420). ?servers=soon — всё «Скоро», ?servers=down — сайт не ответил.
import type { PlayEvent } from './api';
import type { Ping } from './logic';

const params = () => new URLSearchParams(typeof location === 'undefined' ? '' : location.search);
const SOON = (id: string, name: string, genre: string, accent: string) => ({ id, name, mode: 'Модовый', genre, tagline: 'Сборка ECHOFALL. Скоро.', features: [], accent, minecraft: null, state: 'soon', ready: false, locked: true, address: null, online: null, max: null, up: false, shop: false });
let balance = 640;
const grants: Record<string, unknown>[] = [];
const PRODUCTS = [
  { id: 'rank-spark', kind: 'rank', tier: 1, name: 'Искра', price: 9900, days: 30, perks: ['Префикс и цвет ника', '2 точки дома', '/craft — верстак в кармане', '/rtp раз в 10 мин (без ранга — 30)', '8 лотов на аукционе (без ранга — 5)'] },
  { id: 'rank-flame', kind: 'rank', tier: 2, name: 'Пламя', price: 24900, days: 30, perks: ['Всё из «Искры»', '3 точки дома', '/ec — свой эндер-сундук, /hat', 'Вход на заполненный сервер', '12 лотов, /rtp раз в 5 мин'] },
  { id: 'rank-legend', kind: 'rank', tier: 3, name: 'Легенда', price: 49900, days: 30, perks: ['Всё из «Пламени»', '4 точки дома', 'Огненный жирный ник в чате и табе', '16 лотов, /rtp раз в 3 мин'] },
  { id: 'kit-traveler', kind: 'kit', name: 'Набор путника', price: 4900, perks: ['Железные кирка, топор и лопата', '32 стейка, 64 факела', 'Кровать и компас'] },
  { id: 'kit-builder', kind: 'kit', name: 'Набор строителя', price: 7900, perks: ['256 камня, 128 досок, 64 стекла', 'Железная кирка с «Эффективностью II»'] },
  { id: 'case-splint', kind: 'case', name: 'Ключ кейса SPLINT', price: 7900, perks: ['1 открытие у алтаря на спавне', 'Оружие Кузни, Сердце метеорита, свитки рун, облики', 'Легендарное — не позже 40-го открытия'] },
  { id: 'case-splint5', kind: 'case', name: '5 ключей кейса SPLINT', price: 34900, perks: ['5 открытий — дешевле на 12 %', 'Шансы те же, гарантия считается общая'] },
  { id: 'case-look', kind: 'case', name: 'Ключ кейса облика', price: 4900, perks: ['Облик оружия без повторов', 'Только вид: урон и свойства не меняются'] },
  { id: 'core', kind: 'item', name: 'Сердце метеорита', price: 14900, perks: ['«Возвышение» оружия в Кузне: +10 % урона', 'Добывается и в игре: метеорит, аирдроп, кейсы за монеты'] },
  { id: 'runes3', kind: 'item', name: '3 свитка рун', price: 5900, perks: ['3 случайных свитка — руна без осколков', 'Падают и в игре: метеорит, аирдроп, Шахта, награды'] },
];

export async function mockSite(method: string, route: string, body?: object): Promise<{ status: number; data: unknown }> {
  await new Promise((r) => setTimeout(r, 250));
  if (params().get('servers') === 'down') return { status: 503, data: { error: 'Сайт VORDA не ответил.' } };
  if (method === 'GET' && route === 'servers/vorda') {
    const soon = params().get('servers') === 'soon';
    return {
      status: 200,
      data: {
        servers: [
          { id: 'anarchy', name: 'VORDA SPLINT', wipeAt: new Date(Date.now() + 5 * 864e5).toISOString(), mode: 'Анархия', genre: 'Выживание без правил', minecraft: '26.3', state: soon ? 'soon' : 'open', ready: true, locked: soon, address: soon ? null : 'mc.playvorda.ru:25577', online: soon ? null : 37, max: soon ? null : 200, up: !soon, shop: true, accent: '#e0483a', tagline: 'Один мир, никаких приватов. Строй, прячь базу, объединяйся в кланы — или выживай один.', features: ['Новогодний спавн', 'Аукцион и рынок', 'Метеориты, шахты, аирдропы', 'Награды за головы', 'Гаджеты: крюк, дым, паутина', 'Античит Grim'] },
          SOON('deadline', 'Мёртвая ветка', 'Лесной хоррор · железная дорога', '#5f7a52'),
          SOON('leviathan', 'Левиафан', 'Подводное выживание', '#2f7fa8'),
          SOON('last-dawn', 'Последний рассвет', 'Вечная зима · город', '#8fb3c9'),
          SOON('sky-chronicles', 'Небесные хроники', 'Летающие острова · фэнтези', '#c9a24a'),
          SOON('sands', 'Пески забвения', 'Пустыня · археология', '#c7814a'),
        ],
      },
    };
  }
  if (method === 'GET' && route === 'servers/anarchy/shop') return { status: 200, data: { products: PRODUCTS, grants } };
  if (method === 'POST' && route === 'servers/anarchy/shop/buy') {
    const p = PRODUCTS.find((x) => x.id === (body as { product?: string })?.product);
    if (!p) return { status: 404, data: { error: 'Такого товара нет.' } };
    if (balance * 100 < p.price) return { status: 402, data: { error: 'Не хватает вордов. Пополни баланс в лаунчере.' } };
    balance -= p.price / 100;
    const expiresAt = p.kind === 'rank' ? new Date(Date.now() + 30 * 864e5).toISOString() : null;
    grants.unshift({ id: 'sg_' + Date.now(), product: p.id, kind: p.kind, status: 'paid', active: true, expiresAt, claimedAt: null });
    return { status: 200, data: { grantId: 'sg_x', product: p.id, expiresAt } };
  }
  return { status: 404, data: { error: 'Не найдено.' } };
}

const listeners = new Set<(e: PlayEvent) => void>();
export async function mockOnPlay(cb: (e: PlayEvent) => void) {
  listeners.add(cb);
  return () => listeners.delete(cb);
}
export async function mockPlay(id: string) {
  const emit = (e: PlayEvent) => listeners.forEach((l) => l(e));
  emit({ id, phase: 'preparing' });
  setTimeout(() => emit(params().get('play') === 'fail' ? { id, phase: 'failed', error: 'Сайт VORDA не выдал пропуск на сервер (HTTP 503).' } : { id, phase: 'playing' }), 2500);
}
export async function mockPing(_address: string): Promise<Ping> {
  await new Promise((r) => setTimeout(r, 300));
  return { online: 37, max: 200, version: 'Velocity 4.3.1', ms: 46 };
}
