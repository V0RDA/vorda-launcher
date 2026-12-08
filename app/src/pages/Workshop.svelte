<script lang="ts">
  import RarityReveal from '../lib/workshop/RarityReveal.svelte';
  import { tier as rarityTier } from '../lib/workshop/rarityFx';
  // Мастерская: слева — сцена с персонажем (вращение, приближение, примерка, превью эмоций и танцев),
  // справа — витрина: разделы старой Мастерской (~890 вещей), фильтры, избранное, образы.
  // Своё надевается сразу и уходит в игру (мод VORDA Nexus); чужое — примерка, видна только тебе.
  // Покупка — за ворды с подтверждением; не хватает — пополнение через страницу оплаты сайта.
  import Icon from '$lib/icons/Icon.svelte';
  // WebGL2-манекен (cosmetics-hd): одна сцена вместо сотен 3D-слоёв; без WebGL2 — неподвижный CSS-манекен
  import GlMannequin from '$lib/workshop/gl/GlMannequin.svelte';
  // мини-образы — общим WebGL2-контекстом в картинки (gl/thumbs.ts), а не по своему манекену на каждый
  import GlThumb from '$lib/workshop/gl/GlThumb.svelte';
  import SkinsTab from '$lib/skins/SkinsTab.svelte';
  import type { SkinPlusView } from '$lib/skins/SkinPlusLayer.svelte';
  import { colorsOf, EMPTY as SP_EMPTY, items as spItemsOf, loadCatalog as loadSkinPlus, toBuy as spToBuy, toWire as spToWire, withPlus, type Catalog as SpCatalog, type Selection as SpSelection } from '$lib/skins/skinplus';
  import ItemCard from '$lib/workshop/ItemCard.svelte';
  import ItemThumb from '$lib/workshop/ItemThumb.svelte';
  import Dialog from '$lib/workshop/Dialog.svelte';
  import WalletSheet from '$lib/workshop/WalletSheet.svelte';
  import WalletModal from '$lib/shell/WalletModal.svelte';
  import VordMark from '$lib/components/VordMark.svelte';
  import { call, type WorkshopShowcase } from '$lib/bridge';
  import { drawnRect, fitStep, PAD } from '$lib/workshop/fit';
  import { withProcWings } from '$lib/workshop/procWings';
  import { dragScroll } from '$lib/workshop/dragScroll';
  import { RARITY, SLOT_NAME, TABS, buildGraffiti, buildItems, plural, stateOf, visible, vords, type CatalogFile, type Filter, type GraffitiFile, type Sort, type TabId, type WItem } from '$lib/workshop/catalog';
  import { LOOK_FROM_GAME } from '$lib/workshop/gameLook';
  import { DEFAULT_LOOK, LOOK_SLOTS, conflictOf, keysOf, migrateAccountSkin, missing, modLook, normalizeLook, onlyOwned, ownedFile, sameLook, wear, type Look } from '$lib/workshop/look';
  import { capeTexture, presetSkin, SCENES } from '$lib/workshop/texture';
  import { SKIN_WIRE_MAX, fitSkin, readSkinFile, skinUrl } from '$lib/workshop/skins';
  import BonusSplit from '$lib/pay/BonusSplit.svelte';
  import { bonusMaxMany, splitPay, spreadBonus } from '$lib/pay/split';
  import { wallet } from '$lib/state/wallet.svelte';
  import { loadClips, type Clip } from '$lib/workshop/clip';
  import { loadModels, type VModel } from '$lib/workshop/vox';
  import { toasts } from '$lib/state/toasts.svelte';
  import { perf } from '$lib/state/perf.svelte';
  import { sfx } from '$lib/sound/audio';
  import { season } from '$lib/state/season.svelte';
  import { WINTER_SUB } from '$lib/workshop/winter';
  // монетизация 27.11: наборы «образ целиком» и подарок другу (docs/handoff/monetization.md)
  import Bundles from '$lib/workshop/Bundles.svelte';
  import { gift } from '$lib/state/gifts.svelte';
  import Atelier from '$lib/atelier/Atelier.svelte';
  import { atelierItems } from '$lib/atelier/render';
  import type { AtelierOwned } from '$lib/bridge';

  /* ---------- Данные ---------- */
  let file = $state<CatalogFile | null>(null);
  let showcase = $state<WorkshopShowcase | null>(null);
  let streakBest = $state(0);
  void import('$lib/workshop/catalog.json').then((m) => (file = m.default as unknown as CatalogFile));
  async function loadShowcase() {
    showcase = await call('cosmetics_showcase').catch(() => null);
  }
  void loadShowcase();
  // Настоящие клипы движений мода — превью танца играет ту же хореографию, что и в игре
  let clips = $state<Record<string, Clip>>({});
  void loadClips().then((c) => (clips = c));
  // Воксельные модели вещей мода — на персонаже и в миниатюрах та же геометрия, что в игре
  let models = $state.raw<Record<string, VModel>>({});
  void loadModels().then((m) => (models = m));
  void wallet.refresh();
  void call('profile_get').then((p) => (streakBest = Math.max(p.streakBest, p.streakDays))).catch(() => undefined);

  // Граффити VORDA Nexus 1.5 (клавиша G): каталог мода, картинки — клетки одного атласа (public/graffiti)
  let graffiti = $state.raw<GraffitiFile | null>(null);
  void fetch('/graffiti/catalog.json').then((r) => (r.ok ? r.json() : null)).then((g) => (graffiti = g as GraffitiFile | null)).catch(() => undefined);

  // «Ателье игроков»: купленные и свои одобренные плащи — обычными вещами (надеть, «Моё», образ, мод)
  let atelierOwned = $state.raw<AtelierOwned[]>([]);
  async function loadAtelier() {
    atelierOwned = await call('atelier_owned').catch(() => atelierOwned);
  }
  void loadAtelier();
  // «Надеть» сразу после покупки: список купленного мог ещё не догрузиться — дождаться и надеть
  async function wearAtelier(id: string) {
    let it = byKey.get('cape:' + id);
    if (!it) {
      await loadAtelier();
      it = items.find((x) => x.key === 'cape:' + id);
    }
    if (!it) return void toasts.error('Не получилось надеть', 'Плащ ещё не пришёл с сайта — открой «Моё» через минуту.');
    atelierCape = null;
    pick(it);
  }
  const items = $derived(file ? [...buildItems(file, showcase, streakBest), ...(graffiti ? buildGraffiti(graffiti, showcase) : []), ...atelierItems(atelierOwned)] : []);
  const byKey = $derived(new Map(items.map((i) => [i.key, i])));
  // крылья без своей модели мода (Радужные, Пустоты) — перекрашенная модель той же формы (workshop/procWings.ts)
  const allModels = $derived(withProcWings(models, items));
  // работа Ателье может прийти позже каталога — не выкидывать её из сохранённого образа (владение проверяет onlyOwned)
  const exists = (k: string) => byKey.has(k) || /^cape:atelier-[0-9a-f]{10}$/.test(k);
  const owns = (k: string) => byKey.get(k)?.owned ?? false;
  const shopOpen = $derived(!!showcase?.shop);

  /* ---------- Образ ---------- */
  const LS = 'vorda.workshop.';
  function read<V>(k: string, d: V): V {
    try {
      const s = localStorage.getItem(LS + k);
      return s ? (JSON.parse(s) as V) : d;
    } catch {
      return d;
    }
  }
  function write(k: string, v: unknown) {
    try {
      localStorage.setItem(LS + k, JSON.stringify(v));
    } catch {
      /* нет хранилища */
    }
  }
  // 29.11 («пропадают скины»): один раз — прежний «explorer» по умолчанию → «Скин аккаунта» (look.ts migrateAccountSkin);
  // ядро делает то же с образом, уже записанным в сборки (wardrobe.rs migrate_account_skin)
  const first = migrateAccountSkin(read('look', DEFAULT_LOOK), read('accountSkin', false));
  if (first.changed) write('look', first.look);
  write('accountSkin', true);
  let saved = $state<Look>(first.look);
  let look = $state<Look>(first.look);
  $effect(() => {
    // после загрузки каталога — отбросить то, чего в нём нет
    if (!file) return;
    const n = normalizeLook($state.snapshot(saved), exists);
    if (n && !sameLook(n, saved)) saved = look = n;
  });
  // 08.12: надето в игре (lib/workshop/gameLook.ts, после выхода из игры) — новое «надето»; начатая примерка остаётся
  $effect(() => {
    const on = (e: Event) => {
      const n = (e as CustomEvent<Look>).detail;
      const trying = !sameLook(look, saved);
      saved = n;
      if (!trying) look = n;
    };
    window.addEventListener(LOOK_FROM_GAME, on);
    return () => window.removeEventListener(LOOK_FROM_GAME, on);
  });
  const lookKeys = $derived(keysOf(look));
  const savedKeys = $derived(keysOf(saved));
  // VORDA Skin+: каталог частей, выбор из образа, что из него ещё не куплено (это примерка — не сохраняется)
  let spCat = $state.raw<SpCatalog | null>(null);
  void loadSkinPlus().then((c) => (spCat = c)).catch(() => undefined);
  const spSel = $derived<SpSelection | null>(look.skinPlus ? ({ ...SP_EMPTY, ...look.skinPlus, acc: (look.skinPlus.acc as string[]) ?? [], colors: (look.skinPlus.colors as SpSelection['colors']) ?? {} } as SpSelection) : null);
  // Купленное: вещи каталога + всё, что сайт отметил купленным (Skin+ в каталог Мастерской не входит)
  // VORDA Skin+ входит в VORDA+: с подпиской все вещи Skin+ свои (withPlus), без неё — только купленные раньше
  const ownedKeys = $derived(withPlus(new Set([...items.filter((i) => i.owned).map((i) => i.key), ...(showcase?.items ?? []).filter((i) => i.owned).map((i) => i.key)]), spCat, wallet.plus));
  const spItems = $derived(spCat ? spItemsOf(spCat) : []);
  const spNeed = $derived(spCat && spSel ? spToBuy(spCat, spSel, ownedKeys).map((k) => spItems.find((i) => i.key === k)).filter((i): i is WItem => !!i) : []);
  const unowned = $derived(file ? [...missing(look, byKey), ...spNeed] : []);
  const changed = $derived(!sameLook(look, saved));

  // Своё надевается и сохраняется само (через 0,7 с), как в старой Мастерской.
  let saveTimer: ReturnType<typeof setTimeout> | null = null;
  $effect(() => {
    if (!file || !changed || unowned.length) return;
    const l = $state.snapshot(look) as Look;
    if (saveTimer) clearTimeout(saveTimer);
    saveTimer = setTimeout(() => void persist(l), 700);
    return () => saveTimer && clearTimeout(saveTimer);
  });

  // Цвет ника VORDA+ — уходит в vorda-owned.json (plus.nick), мод красит ник в игре
  let nickColor = $state<string | null>(null);
  void call('profile_full', {}).then((p) => (nickColor = p.nickColor)).catch(() => undefined);
  let syncing = $state(false);
  async function persist(l: Look, say = false) {
    const prev = saved;
    saved = l;
    write('look', l);
    syncing = true;
    try {
      const skinItem = byKey.get('skin:' + l.skin);
      const generated = skinItem && skinItem.m === 'gen' ? presetSkin(skinItem.p) : null;
      // свой PNG тяжелее пакета мода друзья видели как «explorer» — пережимаем перед записью в игру (29.11)
      const wire = l.skin === 'custom' && l.customSkin && l.customSkin.length > SKIN_WIRE_MAX ? { ...l, customSkin: await fitSkin(l.customSkin) } : l;
      const r = await call('wardrobe_save', { look: modLook(wire, generated), owned: ownedFile(items, { ...(wallet.data?.plus ?? { active: false, endsAt: null }), nick: nickColor }), skinPlus: l.skinPlus ?? null });
      // Вещи витрины — на сайт, чтобы друзья видели их и с другого ПК
      for (const s of [...LOOK_SLOTS, 'emote'] as const) {
        const id = l[s as keyof Look] as string, was = prev[s as keyof Look] as string;
        if (id === was) continue;
        const it = byKey.get(`${s}:${id}`), old = byKey.get(`${s}:${was}`);
        if (it && it.source !== 'free') void call('cosmetics_wear', { slot: s, id }).catch(() => undefined);
        else if (old && old.source !== 'free') void call('cosmetics_wear', { slot: s, id: null }).catch(() => undefined);
      }
      if (say) toasts.ok('Образ сохранён', r.written ? `Уже в игре: ${r.written} ${r.written === 1 ? 'сборка' : 'сборок'} с VORDA Nexus.` : 'Появится в сборках с модом VORDA Nexus при следующем запуске.');
    } catch (e) {
      toasts.error('Образ не записался в игру', String(e instanceof Error ? e.message : e));
    } finally {
      syncing = false;
    }
  }

  /* ---------- Витрина: фильтры ---------- */
  // с баннера «Зимний фестиваль» на главной — сразу зимняя коллекция
  let f = $state<Filter>({ tab: 'shop', sub: season.winter && season.wantWinterShelf ? WINTER_SUB : null, q: '', sort: 'order', only: 'all' });
  season.wantWinterShelf = false;
  let fav = $state(new Set<string>(read<string[]>('fav', [])));
  const tab = $derived(TABS.find((t) => t.id === f.tab)!);
  const list = $derived(visible(items, f, fav, savedKeys));
  // первая порция — 36 карточек (на экране ~12), дальше по 36 при прокрутке: меньше работы при входе во вкладку
  const STEP = 36;
  let shown = $state(STEP);
  $effect(() => {
    void f.tab, f.sub, f.q, f.only, f.sort;
    shown = STEP;
  });
  let more = $state<HTMLElement>();
  $effect(() => {
    // наблюдатель — заново после каждой подгрузки: «Ещё…» остаётся на экране, и без нового observe следующей порции
    // не было (27.11: в «Танцах» и «Голове» терялись все вещи после 120-й)
    void shown;
    if (!more) return;
    const io = new IntersectionObserver((e) => e[0].isIntersecting && (shown += STEP), { rootMargin: '400px' });
    io.observe(more);
    return () => io.disconnect();
  });
  // выбранный раздел всегда виден в ленте вкладок
  let tabsEl = $state<HTMLElement>();
  $effect(() => {
    void f.tab;
    requestAnimationFrame(() => tabsEl?.querySelector('.tab.on')?.scrollIntoView({ inline: 'nearest', block: 'nearest', behavior: 'smooth' }));
  });
  function setTab(id: TabId) {
    f = { ...f, tab: id, sub: null, only: id === 'graffiti' && f.only === 'worn' ? 'all' : f.only };
    sfx('select');
  }
  function toggleFav(i: WItem) {
    const s = new Set(fav);
    if (s.has(i.key)) s.delete(i.key);
    else s.add(i.key);
    fav = s;
    write('fav', [...s].slice(-200));
  }
  // Счётчики вкладок не зависят от поиска, сортировки и раздела — считаются по каталогу один раз, а не на каждый символ
  const tabCounts = $derived(Object.fromEntries(TABS.map((t) => [t.id, t.id === 'looks' ? 0 : visible(items, { tab: t.id, sub: null, q: '', sort: 'order', only: 'all' }, fav, savedKeys).length])));
  const counts = $derived.by((): Record<string, number> => ({ ...tabCounts, looks: outfits.length }));

  /* ---------- Действия с вещью ---------- */
  let selKey = $state<string | null>(null);
  const selected = $derived(selKey ? (byKey.get(selKey) ?? null) : null);
  // Описание вещи — две строки, целиком по «ещё» (владелец 28.11: длинный текст занимал полкарточки).
  let aboutOpen = $state(false);
  $effect(() => {
    void selKey;
    aboutOpen = false;
  });
  // Предпросмотр (бриф §13, §15 второй части): состояние анимации, скорость, пауза, шкала, без эффектов, только вещь, нейтральный фон
  let anim = $state<'idle' | 'walk' | 'move'>('idle');
  const playing = $derived(anim === 'move');
  const spView = $derived<SkinPlusView | null>(spCat && spSel && look.customSkin ? { cat: spCat, sel: spSel, colors: colorsOf(spSel, spCat), tex: look.customSkin, slim: look.model === 'slim', skinTone: spSel.colors.skin ? parseInt(spSel.colors.skin.slice(1), 16) : null, moving: playing, seed: 7 } : null);
  let speed = $state(1);
  let paused = $state(false);
  let scrub = $state<number | null>(null);
  let fxOn = $state(true);
  let onlyItem = $state(false);
  let neutral = $state(false);
  function pick(i: WItem) {
    selKey = i.key;
    sfx('select');
    if (i.slot === 'graffiti') return; // граффити не надевается на персонажа — только выбор (и покупка)
    if (i.slot === 'emote') {
      look = { ...look, emote: i.id };
      anim = 'move';
      paused = false;
      scrub = null;
      return;
    }
    const r = wear(look, i, (k) => byKey.get(k));
    look = r.look;
    if (r.removed.length) toasts.show({ title: `Снято: ${r.removed.map((x) => SLOT_NAME[x.slot].toLowerCase()).join(', ')}`, text: r.removed[0].why, icon: 'info' });
  }
  function takeOff(slot: (typeof LOOK_SLOTS)[number]) {
    look = { ...look, [slot]: 'none' };
    sfx('off');
  }
  function undo() {
    look = saved;
    selKey = null;
    sfx('back');
  }
  function dropTrying() {
    look = onlyOwned(look, owns, saved);
    // некупленные части Skin+ — вернуть скин, который был сохранён
    if (spNeed.length) look = { ...look, skin: saved.skin, customSkin: saved.customSkin, model: saved.model, ...(saved.skinPlus ? { skinPlus: saved.skinPlus } : { skinPlus: undefined }) };
  }
  function surprise() {
    const pickOne = (slot: string) => {
      const pool = items.filter((i) => i.slot === slot && i.owned);
      return pool.length && Math.random() < 0.6 ? pool[Math.floor(Math.random() * pool.length)].id : 'none';
    };
    const l: Look = { ...look };
    for (const s of LOOK_SLOTS) l[s] = pickOne(s);
    if (l.wings !== 'none' && l.cape !== 'none') l[Math.random() < 0.5 ? 'wings' : 'cape'] = 'none';
    const skins = items.filter((i) => i.slot === 'skin' && i.owned);
    l.skin = skins[Math.floor(Math.random() * skins.length)]?.id ?? l.skin;
    look = l;
    sfx('open');
  }

  /* ---------- Свой скин ---------- */
  let skinInput = $state<HTMLInputElement>();
  async function uploadSkin(e: Event) {
    const file = (e.currentTarget as HTMLInputElement).files?.[0];
    (e.currentTarget as HTMLInputElement).value = '';
    if (!file) return;
    const r = await readSkinFile(file);
    if (!r.ok) return toasts.error('Скин не подошёл', r.message);
    look = { ...look, skin: 'custom', customSkin: r.url, model: r.slim ? 'slim' : 'default', skinPlus: undefined };
    toasts.ok('Свой скин на персонаже', r.slim ? 'Узнали узкие руки (как у Alex).' : 'Модель рук — классика.');
  }

  /* ---------- Покупка ---------- */
  let buying = $state<WItem[] | null>(null);
  let busy = $state(false);
  let walletOpen = $state(false);
  let walletTab = $state<'topup' | 'plus' | 'history'>('topup');
  let walletNeed = $state(0);
  const cost = $derived((buying ?? []).reduce((s, i) => s + (i.price ?? 0), 0));
  // Сколько бонусных списать — общий блок окна оплаты (lib/pay, владелец 4.12); null — максимум, как раньше.
  // «Купить всё» покупает по одной: выбранная сумма делится по вещам (spreadBonus), потолок — сумма долей.
  let bonusPick = $state<number | null>(null);
  const split = $derived(splitPay(cost, wallet.data?.paid ?? 0, wallet.data?.bonus ?? 0, bonusPick, wallet.prices.bonusShare, bonusMaxMany((buying ?? []).map((i) => i.price ?? 0), wallet.data?.bonus ?? 0, wallet.prices.bonusShare)));
  const enough = $derived(!!wallet.data && !split.short);
  const lack = $derived(wallet.data ? (split.short ? Math.max(wallet.prices.topupMin, split.short) : 0) : cost);
  function askBuy(list: WItem[]) {
    bonusPick = null;
    buying = list.filter((i) => !i.owned && i.price && !i.soon);
    if (!buying.length) buying = null;
    sfx('open');
  }
  // Пополнение и история — общее окно вордов (как в шапке); VORDA+ — своя панель Мастерской
  let topupOpen = $state<'topup' | 'history' | null>(null);
  function openWallet(t: typeof walletTab, need = 0) {
    walletNeed = need;
    if (t === 'topup' || t === 'history') {
      topupOpen = t;
      return;
    }
    walletTab = t;
    walletOpen = true;
  }
  let celebrate = $state(0);
  // Открытие по редкости (cosmetics-hd): самая редкая из купленных вещей
  let opened = $state<{ tier: number; name: string } | null>(null);
  async function confirmBuy() {
    if (!buying) return;
    busy = true;
    const got: string[] = [];
    let best: { tier: number; name: string } | null = null;
    const parts = spreadBonus(buying.map((i) => i.price ?? 0), split.bonus, wallet.prices.bonusShare);
    for (const [n, i] of buying.entries()) {
      const r = await call('cosmetics_buy', { key: i.key, bonus: parts[n] }).catch((e) => ({ ok: false as const, code: 'error' as const, message: String(e) }));
      if (r.ok) {
        got.push(i.name);
        const t = rarityTier(i.rarity);
        if (!best || t > best.tier) best = { tier: t, name: i.name };
        wallet.setBalance(r.balance);
        continue;
      }
      busy = false;
      if (r.code === 'short') {
        buying = null;
        toasts.error('Не хватает вордов', r.message, { label: 'Пополнить', run: () => openWallet('topup', lack) });
      } else toasts.error('Покупка не прошла', r.message + ' Ворды не списаны.');
      break;
    }
    busy = false;
    await Promise.all([loadShowcase(), wallet.refresh()]);
    if (got.length) {
      buying = null;
      opened = best;
      celebrate++;
      sfx('ready');
      toasts.ok(got.length === 1 ? `«${got[0]}» теперь твоя` : `Куплено вещей: ${got.length}`, 'Уже на персонаже и в игре. Вещь остаётся в аккаунте навсегда.');
    }
  }

  /* ---------- Образы (до 12) ---------- */
  let outfits = $state<{ name: string; look: Look }[]>(read('outfits', []));
  let outfitName = $state('');
  // Сохранённых образов: 4, с VORDA+ — 12 (владелец 27.11). Уже сохранённые не удаляются, когда подписка кончилась —
  // просто новый не добавить, пока образов не меньше лимита (заменить образ с тем же именем можно).
  const outfitLimit = $derived(wallet.plus ? 12 : 4);
  function saveOutfit() {
    const name = outfitName.trim() || `Образ ${outfits.length + 1}`;
    if (outfits.length >= outfitLimit && !outfits.some((o) => o.name === name)) {
      toasts.error('Образов уже ' + outfits.length, wallet.plus ? 'Удали ненужный образ, чтобы сохранить новый.' : 'Без подписки — до 4 образов, с VORDA+ — до 12. Можно удалить ненужный.');
      return;
    }
    outfits = [{ name, look: onlyOwned($state.snapshot(look) as Look, owns, saved) }, ...outfits.filter((o) => o.name !== name)].slice(0, 12);
    write('outfits', outfits);
    outfitName = '';
    toasts.ok('Образ сохранён', name);
  }
  function delOutfit(name: string) {
    outfits = outfits.filter((o) => o.name !== name);
    write('outfits', outfits);
  }

  /* ---------- Сцена ---------- */
  let yaw = $state(-24);
  let zoom = $state(1);
  let dragX: number | null = null;
  // вписывание в сцену (workshop/fit.ts): после смены вещей меряется нарисованное — фигура меньше и ниже, если вылезает
  let fitS = $state(1), fitY = $state(0), stageW = $state(0), stageH = $state(0);
  let figEl = $state<HTMLElement>();
  const px = $derived(Math.max(8, Math.min(15, (window.innerHeight * 0.46) / 32)) * fitS * zoom);
  $effect(() => {
    void worn, cape, spView, stageW, stageH, allChips;
    const el = figEl;
    if (!el || playing || zoom !== 1) return;
    let n = 0, raf = 0;
    const step = () => {
      const st = el.closest('.stage'), mq = el.querySelector('.mq');
      const b = mq && drawnRect(mq);
      if (!st || !b) return;
      // сверху — место под строку плашек и переключатель (её высота меняется, когда плашки раскрыты)
      const bar = st.querySelector('.topbar') as HTMLElement | null;
      const r = fitStep(b, st.getBoundingClientRect(), { scale: fitS, dy: fitY }, { ...PAD, top: Math.max(PAD.top, (bar?.offsetHeight ?? 0) + 24) });
      fitS = r.scale;
      fitY = r.dy;
      if (!r.done && ++n < 6) raf = requestAnimationFrame(() => (raf = requestAnimationFrame(step)));
    };
    raf = requestAnimationFrame(() => (raf = requestAnimationFrame(step)));
    return () => cancelAnimationFrame(raf);
  });
  function down(e: PointerEvent) {
    // Кнопки на сцене (снять вещь ×, панель поворота, ползунок кадра) — не начало вращения: захват указателя сценой
    // уводил их клик на сцену, и «Снять» не срабатывало (22.11, владелец: «не работает удаление примерянной косметики»).
    if ((e.target as Element | null)?.closest?.('button, input, select, a, [role="button"]')) return;
    dragX = e.clientX;
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
  }
  function move(e: PointerEvent) {
    if (dragX === null) return;
    yaw += (e.clientX - dragX) * 0.6;
    dragX = e.clientX;
  }
  function wheel(e: WheelEvent) {
    e.preventDefault();
    zoom = Math.max(0.7, Math.min(1.45, zoom - Math.sign(e.deltaY) * 0.08));
  }
  function key(e: KeyboardEvent) {
    if (e.key === 'ArrowLeft') yaw -= 15;
    else if (e.key === 'ArrowRight') yaw += 15;
    else if (e.key === '+' || e.key === '=') zoom = Math.min(1.45, zoom + 0.1);
    else if (e.key === '-') zoom = Math.max(0.7, zoom - 0.1);
    else return;
    e.preventDefault();
  }
  const skin = $derived(look.skin === 'custom' && look.customSkin ? look.customSkin : (() => { const s = byKey.get('skin:' + look.skin); return s ? skinUrl(s) : '/skins/explorer.png'; })());
  // плашки надетого на сцене: сколько влезает в одну строку рядом с переключателем (1–3), остальное — «+N»
  const CHIPS = $derived(stageW && stageW < 560 ? 1 : stageW && stageW < 760 ? 2 : 3);
  let allChips = $state(false);
  const wornSlots = $derived(LOOK_SLOTS.filter((sl) => look[sl] !== 'none'));
  const capeItem = $derived(look.cape !== 'none' ? byKey.get('cape:' + look.cape) : null);
  // Ателье рисует плащ прямо на манекене (atelierCape) — поверх надетого, пока открыта вкладка
  let atelierCape = $state<string | null>(null);
  const cape = $derived(atelierCape ?? (capeItem ? (capeItem.tex ?? capeTexture(capeItem.m, capeItem.p)) : null));
  const worn = $derived(Object.fromEntries(LOOK_SLOTS.filter((s) => s !== 'cape').map((s) => [s, look[s] !== 'none' ? (byKey.get(`${s}:${look[s]}`) ?? null) : null])));
  const emoteItem = $derived(byKey.get('emote:' + look.emote));
  const scene = $derived(SCENES[byKey.get('scene:' + look.scene)?.m ?? 'studio'] ?? SCENES.studio);
  // С чем выбранная вещь не носится — из надетого сейчас (правила look.ts)
  const selConflicts = $derived(
    selected && selected.slot !== 'emote' && selected.slot !== 'skin' && selected.slot !== 'scene'
      ? [...new Set(LOOK_SLOTS.filter((s) => s !== selected.slot && look[s] !== 'none').map((s) => {
          const o = byKey.get(`${s}:${look[s]}`);
          return o ? conflictOf(selected, o) : null;
        }).filter((x): x is string => !!x))]
      : [],
  );
  const selState = $derived(selected ? stateOf(selected, savedKeys, lookKeys, shopOpen) : null);
</script>

<div class="ws">
  <!-- ===== Сцена ===== -->
  <section class="stage-wrap">
    <div class="stage" bind:clientWidth={stageW} bind:clientHeight={stageH} style:background={neutral ? SCENES.studio : scene} role="slider" tabindex="0" aria-label="Персонаж: тяни мышью или ← → чтобы повернуть, колесо или + − — приблизить" aria-valuenow={Math.round(yaw)} aria-valuemin={-180} aria-valuemax={180} onpointerdown={down} onpointermove={move} onpointerup={() => (dragX = null)} onwheel={wheel} onkeydown={key}>
      <!-- за манекеном — лёгкий CSS-градиент сцены: живой 3D-фон убран вместе с разделом «Фон» (27.11, лагало) -->
      <div class="floor" aria-hidden="true"></div>
      {#key celebrate}{#if celebrate && opened}<RarityReveal tier={opened.tier} name={opened.name} />{:else if celebrate}<div class="confetti" aria-hidden="true">{#each Array(24) as _, k (k)}<i style:--k={k}></i>{/each}</div>{/if}{/key}
      <div class="fig" bind:this={figEl} style:transform={fitY ? `translateY(${fitY}px)` : null}>
        <GlMannequin {skin} slim={look.model === 'slim'} {px} {yaw} items={worn} models={allModels} {cape} capeItem={atelierCape ? null : (capeItem ?? null)} move={anim === 'walk' ? { id: 'walk', sub: '' } : playing && emoteItem ? { id: emoteItem.id, sub: emoteItem.sub } : null} still={!perf.rich} skinplus={spView} clip={playing && emoteItem ? (clips[emoteItem.id] ?? null) : null} rate={speed} paused={paused} seek={scrub} fx={fxOn} ghost={onlyItem} />
      </div>

      <!-- плашки надетого и переключатель анимации — одна строка: плашки переносятся, после трёх — «+N»,
           переключатель всегда целиком (27.11: «Аура Дымка ×» налезала на «Покой») -->
      <div class="topbar">
        <div class="wearing" aria-label="Надето">
          {#each wornSlots.slice(0, allChips ? wornSlots.length : CHIPS) as s (s)}
            {@const it = byKey.get(`${s}:${look[s]}`)}
            <span class="wchip" class:try={it && !it.owned} style:--rc={it ? RARITY[it.rarity].color : 'var(--ink-3)'}>
              <span class="muted">{SLOT_NAME[s]}</span><span class="wname">{it?.name ?? (String(look[s]).startsWith('atelier-') ? 'Работа из Ателье' : look[s])}</span>
              <button class="ibtn tiny" aria-label="Снять: {it?.name ?? s}" onclick={(e) => (e.stopPropagation(), takeOff(s))}><Icon name="x" size={12} /></button>
            </span>
          {/each}
          {#if wornSlots.length > CHIPS}
            <button class="wchip more" aria-expanded={allChips} onclick={(e) => (e.stopPropagation(), (allChips = !allChips))}>{allChips ? 'Свернуть' : `+${wornSlots.length - CHIPS}`}</button>
          {/if}
        </div>
        <div class="states" role="radiogroup" aria-label="Анимация">
          {#each [['idle', 'Покой'], ['walk', 'Шаг'], ['move', emoteItem?.kind === 'dance' ? 'Танец' : 'Движение']] as [id, label] (id)}
            <button class="seg" role="radio" aria-checked={anim === id} class:on={anim === id} onclick={(e) => (e.stopPropagation(), (anim = id as typeof anim), (paused = false), (scrub = null))}>{label}</button>
          {/each}
        </div>
      </div>

      <div class="tools">
        <button class="ibtn fx" title="Повернуть влево" aria-label="Повернуть влево" onclick={() => (yaw -= 45)}><Icon name="back" size={18} /></button>
        <button class="ibtn fx" title="Повернуть вправо" aria-label="Повернуть вправо" onclick={() => (yaw += 45)}><Icon name="next" size={18} /></button>
        <button class="ibtn fx" title="Приблизить" aria-label="Приблизить" onclick={() => (zoom = Math.min(1.45, zoom + 0.12))}><Icon name="zoomIn" size={18} /></button>
        <button class="ibtn fx" title="Отдалить" aria-label="Отдалить" onclick={() => (zoom = Math.max(0.7, zoom - 0.12))}><Icon name="zoomOut" size={18} /></button>
        <span class="sep"></span>
        <button class="ibtn fx" class:on={playing} title={playing ? 'Остановить движение' : `Показать: ${emoteItem?.name ?? 'движение'}`} aria-label={playing ? 'Остановить движение' : 'Показать движение'} onclick={() => ((anim = playing ? 'idle' : 'move'), (paused = false), (scrub = null))}><Icon name={playing ? 'stop' : 'play'} size={18} /></button>
        <button class="ibtn fx" class:on={!fxOn} title={fxOn ? 'Без эффектов: видна сама форма вещи' : 'Включить эффекты'} aria-pressed={!fxOn} aria-label="Без эффектов" onclick={() => (fxOn = !fxOn)}><Icon name="aura" size={18} /></button>
        <button class="ibtn fx" class:on={onlyItem} title="Только вещь — персонаж прозрачный" aria-pressed={onlyItem} aria-label="Только вещь" onclick={() => (onlyItem = !onlyItem)}><Icon name="eye" size={18} /></button>
        <button class="ibtn fx" class:on={neutral} title="Нейтральный фон — сравнивать вещи в одинаковом свете" aria-pressed={neutral} aria-label="Нейтральный фон" onclick={() => (neutral = !neutral)}><Icon name="image" size={18} /></button>
        <button class="ibtn fx" title="Удиви меня — случайный образ из твоих вещей" aria-label="Случайный образ" onclick={surprise}><Icon name="sparkles" size={18} /></button>
        {#if changed}<button class="ibtn fx" title="Вернуть как было" aria-label="Вернуть как было" onclick={undo}><Icon name="undo" size={18} /></button>{/if}
      </div>

      {#if playing && emoteItem}
        <div class="nowplay" role="group" aria-label="Превью движения">
          <Icon name={emoteItem.kind === 'dance' ? 'dance' : 'star'} size={14} /><b>{emoteItem.name}</b>
          {#if clips[emoteItem.id]}<span class="tag ok" title="Тот же клип, что играет мод Nexus">как в игре</span>{:else}<span class="muted small" title="Клипа этого движения в моде нет — похожая хореография">примерно</span>{/if}
          <button class="ibtn tiny" aria-label={paused ? 'Продолжить' : 'Пауза'} onclick={(e) => (e.stopPropagation(), (paused = !paused), (scrub = null))}><Icon name={paused ? 'play' : 'pause'} size={12} /></button>
          <button class="chip sm" class:on={speed === 0.5} title="Замедлить вдвое" onclick={(e) => (e.stopPropagation(), (speed = speed === 0.5 ? 1 : 0.5))}>0,5×</button>
          <input class="scrub" type="range" min="0" max="1" step="0.01" value={scrub ?? 0} aria-label="Кадр движения" onpointerdown={(e) => e.stopPropagation()} oninput={(e) => ((scrub = Number(e.currentTarget.value)), (paused = true))} />
        </div>
      {/if}
    </div>

    {#if unowned.length}
      <!-- Skin+ не продаётся отдельно — входит в VORDA+; остальные вещи — за ворды, как раньше -->
      {@const buyable = unowned.filter((i) => i.price && !i.soon && i.m !== 'skinplus')}
      {@const needPlus = unowned.some((i) => i.m === 'skinplus')}
      <div class="trybar" role="status">
        <Icon name="eye" size={18} />
        <span><b>Примерка</b> · {unowned.length === 1 ? `«${unowned[0].name}» ещё не твоя` : `${unowned.length} ${plural(unowned.length, ['вещь', 'вещи', 'вещей'])} ещё не твои`} — это видишь только ты.</span>
        {#if needPlus}
          <button class="btn sm primary fx" onclick={() => openWallet('plus')}><Icon name="crown" size={16} />Skin+ — в VORDA+</button>
        {/if}
        {#if buyable.length && shopOpen}
          <button class="btn sm primary fx" onclick={() => askBuy(buyable)}><VordMark size={16} />Купить {buyable.length > 1 ? 'всё' : ''} за {buyable.reduce((s, i) => s + (i.price ?? 0), 0)}</button>
        {/if}
        <button class="btn sm ghost fx" onclick={dropTrying}>Снять примерку</button>
      </div>
    {:else}
      <div class="savebar" class:busy={syncing}>
        <Icon name={syncing ? 'loader' : 'check'} size={16} />
        <span>{syncing ? 'Записываем образ в игру…' : changed ? 'Сохраняем…' : 'Образ сохранён и уже в игре — друзья увидят его в сборках с VORDA Nexus.'}</span>
      </div>
    {/if}

    {#if selected && selState}
      <div class="detail" style:--rc={RARITY[selected.rarity].color}>
        <ItemThumb item={selected} size={selected.slot === 'graffiti' ? 64 : 56} model={allModels[selected.key] ?? null} />
        <div class="dt">
          <b>{selected.name}</b>
          <span><span class="rc">{RARITY[selected.rarity].name}</span> · {selected.kind === 'dance' ? 'Танец' : selected.kind === 'emote' ? 'Эмоция' : SLOT_NAME[selected.slot]}{selected.duo ? ' · парное' : ''}</span>
          {#if selected.about}
            <span class="muted about" class:open={aboutOpen} title={aboutOpen ? undefined : selected.about}>{selected.about}</span>
            {#if selected.about.length > 90}<button class="more fx tight" onclick={() => (aboutOpen = !aboutOpen)}>{aboutOpen ? 'свернуть' : 'ещё'}</button>{/if}
          {/if}
          {#if selConflicts.length}<span class="warnline"><Icon name="info" size={12} />{selConflicts.join(' ')}</span>{/if}
          {#if selected.slot === 'graffiti' && selected.owned}<span class="muted">Уже в колесе граффити: клавиша G в игре.</span>
          {:else if selState === 'streak'}<span class="muted">Откроется, когда «Костёр» горит {selected.streak} дней подряд (рекорд — {streakBest}).</span>
          {:else if selState === 'reward'}<span class="muted">{selected.how ?? 'Выдаётся только наградой.'}</span>
          {:else if selState === 'soon'}<span class="muted">Уже есть в моде Nexus — появится на витрине сайта в ближайшем обновлении.</span>
          {:else if selState === 'closed'}<span class="muted">Витрина откроется вместе с балансом вордов.</span>
          {:else if selected.source !== 'free' && selected.owned}<span class="muted">Твоя навсегда. Видна друзьям в игре.</span>{/if}
        </div>
        {#if !selected.owned && selected.price && !selected.soon && shopOpen}
          <button class="btn primary fx" onclick={() => askBuy([selected!])}><VordMark size={18} />Купить за {selected.price}</button>
        {:else if selState === 'worn' && selected.slot !== 'skin' && selected.slot !== 'emote' && selected.slot !== 'scene'}
          <button class="btn fx" onclick={() => pick(selected!)}>Снять</button>
        {/if}
        {#if selected.source === 'shop' && selected.price && !selected.soon && shopOpen && selected.slot !== 'skin'}
          <button class="btn glass fx" title="Подарить эту вещь другу" onclick={() => gift.open({ item: selected!.key })}><Icon name="gift" size={16} />Подарить</button>
        {/if}
      </div>
    {/if}
  </section>

  <!-- ===== Витрина ===== -->
  <section class="shop">
    <header class="sh">
      <div>
        <h1 class="disp">Мастерская</h1>
        <p class="muted">{tab.hint}</p>
      </div>
      <button class="bal fx" onclick={() => openWallet('topup')} title="Ворды: баланс, пополнение, VORDA+, история">
        <VordMark size={26} />
        <b class="mono">{wallet.data ? wallet.balance : '…'}</b>
        <span class="plusbtn"><Icon name="plus" size={14} /></span>
      </button>
      {#if !wallet.plus}
        <button class="btn sm fx vplus" onclick={() => openWallet('plus')}><Icon name="crown" size={14} />VORDA+</button>
      {/if}
    </header>

    <nav class="tabs scroll" aria-label="Разделы Мастерской" bind:this={tabsEl} use:dragScroll>
      {#each TABS as t (t.id)}
        <button class="tab fx" class:on={f.tab === t.id} aria-pressed={f.tab === t.id} onclick={() => setTab(t.id)}>
          <Icon name={t.icon} size={18} /><span>{t.label}</span>{#if file && t.id !== 'atelier'}<small>{counts[t.id]}</small>{/if}
        </button>
      {/each}
    </nav>

    {#if f.tab !== 'looks' && f.tab !== 'skin' && f.tab !== 'atelier'}
      <div class="fbar">
        <label class="search">
          <Icon name="search" size={16} />
          <input class="input" placeholder="Найти вещь" bind:value={f.q} aria-label="Найти вещь" />
        </label>
        <select class="input sort" bind:value={f.sort} aria-label="Порядок">
          <option value={'order' as Sort}>По порядку</option>
          <option value={'rarity' as Sort}>Сначала редкие</option>
          <option value={'price' as Sort}>По цене</option>
          <option value={'name' as Sort}>По имени</option>
        </select>
      </div>
      <div class="chips">
        {#if season.winter}
          <button class="chip winter" class:on={f.sub === WINTER_SUB} onclick={() => (f = { ...f, sub: f.sub === WINTER_SUB ? null : WINTER_SUB })}><Icon name="snow" size={12} />Зима</button>
        {/if}
        {#each tab.subs ?? [] as [id, label] (id)}
          <button class="chip" class:on={f.sub === id} onclick={() => (f = { ...f, sub: f.sub === id ? null : id })}>{label}</button>
        {/each}
        {#if tab.subs}<span class="sep"></span>{/if}
        <button class="chip" class:on={f.only === 'owned'} onclick={() => (f = { ...f, only: f.only === 'owned' ? 'all' : 'owned' })}><Icon name="check" size={12} />Моё</button>
        <button class="chip" class:on={f.only === 'fav'} onclick={() => (f = { ...f, only: f.only === 'fav' ? 'all' : 'fav' })}><Icon name="star" size={12} />Избранное</button>
        {#if f.tab !== 'graffiti'}
          <button class="chip" class:on={f.only === 'worn'} onclick={() => (f = { ...f, only: f.only === 'worn' ? 'all' : 'worn' })}><Icon name="shirt" size={12} />Надето</button>
        {/if}
      </div>
    {/if}

    {#if f.tab === 'atelier'}
      <div class="grid scroll atelier">
        <Atelier onpreview={(t) => (atelierCape = t)} onturn={(y) => (yaw = y)} onowned={() => void loadAtelier()} onshort={(n) => openWallet('topup', n)}
          onwear={(id) => void wearAtelier(id)} />
      </div>
    {:else}
    <div class="grid scroll" use:dragScroll>
      {#if !file}
        {#each Array(12) as _, k (k)}<div class="skel"></div>{/each}
      {:else if f.tab === 'looks'}
        <div class="looks">
          <div class="newlook">
            <input class="input" placeholder="Название образа" bind:value={outfitName} maxlength="24" />
            <button class="btn primary fx" disabled={outfits.length >= outfitLimit && !outfits.some((o) => o.name === outfitName.trim())} onclick={saveOutfit}><Icon name="plus" size={16} />Сохранить текущий</button>
          </div>
          {#each outfits as o (o.name)}
            <div class="look">
              <span class="lk-mini"><GlThumb skin={o.look.skin === 'custom' && o.look.customSkin ? o.look.customSkin : skinUrl(byKey.get('skin:' + o.look.skin) ?? { id: 'explorer', m: 'png', p: '' })} slim={o.look.model === 'slim'} px={3} yaw={-24} /></span>
              <b>{o.name}</b>
              <span class="muted">{LOOK_SLOTS.filter((s) => o.look[s] !== 'none').length} вещей</span>
              <button class="btn sm fx" onclick={() => ((look = o.look), sfx('select'))}>Надеть</button>
              <button class="ibtn" aria-label="Удалить образ {o.name}" onclick={() => delOutfit(o.name)}><Icon name="trash" size={14} /></button>
            </div>
          {:else}
            <p class="muted empty">Собери образ и сохрани его — переключаться между образами можно одним кликом. До 4 образов, с VORDA+ — до 12.</p>
          {/each}
        </div>
      {:else if f.tab === 'skin'}
        <!-- объёмные скины VORDA Skin+: образы, конструктор, примерка с танцем; классические PNG — третьим разделом -->
        <SkinsTab owned={ownedKeys} {clips} names={Object.fromEntries(items.filter((i) => i.slot === 'emote').map((i) => [i.id, i.name]))} baseSkin={skin} baseSlim={look.model === 'slim'} {shopOpen} plus={wallet.plus} onplus={() => openWallet('plus')}
          onwear={(png, slim, sel) => { look = { ...look, skin: 'custom', customSkin: png, model: slim ? 'slim' : 'default', skinPlus: spToWire(sel) }; sfx('select'); toasts.ok('Образ на персонаже', 'Объёмные части увидят друзья с VORDA Nexus; без мода — обычный скин.'); }}>
          {#snippet classic()}
            <div class="chips">
              <button class="chip" class:on={look.model === 'default'} onclick={() => (look = { ...look, model: 'default' })}>Руки: классика</button>
              <button class="chip" class:on={look.model === 'slim'} onclick={() => (look = { ...look, model: 'slim' })}>узкие</button>
              <button class="chip up" onclick={() => skinInput?.click()}><Icon name="upload" size={12} />Свой PNG 64×64</button>
              <input type="file" accept="image/png" hidden bind:this={skinInput} onchange={uploadSkin} />
            </div>
            <div class="grid">
              {#each list.slice(0, shown) as i, n (i.key)}
                <ItemCard index={n} item={i} st={stateOf(i, savedKeys, lookKeys, shopOpen)} fav={fav.has(i.key)} selected={selected?.key === i.key} {skin} slim={look.model === 'slim'} clip={null} model={null} onpick={() => pick(i)} onfav={() => toggleFav(i)} />
              {/each}
            </div>
          {/snippet}
        </SkinsTab>
      {:else}
        {#if f.tab === 'shop' && !f.q}<div style="grid-column: 1 / -1"><Bundles onbought={() => void loadShowcase()} onshort={(n) => openWallet('topup', n)} /></div>{/if}
        {#each list.slice(0, shown) as i, n (i.key)}
          <ItemCard index={n} item={i} st={stateOf(i, savedKeys, lookKeys, shopOpen)} fav={fav.has(i.key)} selected={selected?.key === i.key} {skin} slim={look.model === 'slim'} clip={i.slot === 'emote' ? (clips[i.id] ?? null) : null} model={allModels[i.key] ?? null} onpick={() => pick(i)} onfav={() => toggleFav(i)} />
        {:else}
          <p class="muted empty">{f.q ? `Ничего не нашли по «${f.q}».` : f.only === 'fav' ? 'Отмечай звёздочкой вещи, которые нравятся.' : 'Здесь пока пусто. Новые вещи появляются по пятницам.'}</p>
        {/each}
        {#if list.length > shown}<div class="more" bind:this={more}>Ещё {list.length - shown}…</div>{/if}
      {/if}
    </div>
    {/if}
  </section>
</div>

{#if buying}
  {@const one = buying.length === 1 ? buying[0] : null}
  {@const top = buying.reduce((a, b) => (RARITY[b.rarity].rank > RARITY[a.rarity].rank ? b : a), buying[0])}
  <Dialog title={one ? 'Новая вещь' : `Набор: ${buying.length} ${buying.length < 5 ? 'вещи' : 'вещей'}`} onclose={() => (buying = null)} {busy}>
    <!-- Окно покупки (22.11, владелец: «интереснее и красивее»): витрина вещи с живым превью и свечением редкости,
         полоса баланса «сколько уйдёт / сколько останется», кнопка в цвете редкости. Логика покупки прежняя. -->
    <div class="buy" style:--rc={RARITY[top.rarity].color}>
      {#if one}
        <div class="show">
          <span class="halo" aria-hidden="true"></span>
          <span class="rays" aria-hidden="true"></span>
          <div class="pv"><ItemThumb item={one} size={132} live={one.slot === 'emote'} {skin} slim={look.model === 'slim'} clip={clips[one.id] ?? null} model={allModels[one.key] ?? null} /></div>
          <span class="rar">{RARITY[one.rarity].name}</span>
          <b class="disp nm">{one.name}</b>
          <span class="kd">{one.kind === 'dance' ? 'Танец' : one.kind === 'emote' ? 'Эмоция' : SLOT_NAME[one.slot]}</span>
        </div>
      {:else}
        <div class="bgrid">
          {#each buying as i (i.key)}
            <div class="bc" style:--rc={RARITY[i.rarity].color} title={i.name}>
              <ItemThumb item={i} size={64} model={allModels[i.key] ?? null} />
              <span class="bn">{i.name}</span>
              <span class="bp mono"><VordMark size={12} />{i.price}</span>
            </div>
          {/each}
        </div>
      {/if}

      {#if wallet.data}<BonusSplit {split} bind:value={bonusPick} share={wallet.prices.bonusShare} disabled={busy} />{/if}

      {#if wallet.data && !enough}
        <div class="short"><Icon name="alert" size={16} />Не хватает {split.short} {split.short === 1 ? 'обычного ворда' : 'обычных вордов'}.{split.bonus < split.max ? ' Возьми больше бонусных или пополни.' : ' Пополни — и сразу купишь.'}</div>
        <button class="btn primary big fx" data-autofocus onclick={() => openWallet('topup', lack)}><Icon name="plus" size={18} />Пополнить на {vords(lack)}</button>
      {:else}
        <button class="btn big fx cta" data-autofocus disabled={busy || !wallet.data} onclick={confirmBuy}>
          {#if busy}<span class="spin"><Icon name="loader" size={18} /></span>Покупаем…{:else}<VordMark size={20} />Купить за {vords(cost)}{/if}
        </button>
      {/if}
      <p class="muted small note"><Icon name="check" size={13} />Навсегда в аккаунте: в лаунчере, на сайте и у друзей в игре с VORDA Nexus. Бонусными вордами — до {wallet.prices.bonusShare}% цены.</p>
      <button class="btn ghost sm fx" onclick={() => (buying = null)} disabled={busy}>Не сейчас</button>
    </div>
  </Dialog>
{/if}

{#if topupOpen}
  <WalletModal view={topupOpen} need={walletNeed} onclose={() => ((topupOpen = null), void wallet.refresh())} />
{/if}

{#if walletOpen}
  <WalletSheet bind:tab={walletTab} need={walletNeed} onclose={() => ((walletOpen = false), void wallet.refresh())} />
{/if}

<style>
  .ws {
    height: 100%;
    display: grid;
    grid-template-columns: minmax(380px, 1fr) minmax(460px, 1.15fr);
    gap: 20px;
    padding: 8px 28px 28px 40px;
    min-height: 0;
  }
  /* ----- сцена ----- */
  .stage-wrap {
    min-width: 0;
    display: grid;
    grid-template-rows: minmax(0, 1fr) auto auto;
    grid-template-columns: minmax(0, 1fr);
    gap: 10px;
    min-height: 0;
  }
  .stage {
    position: relative;
    display: grid;
    place-items: center;
    border-radius: 22px;
    overflow: hidden;
    cursor: grab;
    touch-action: none;
    border: 1px solid var(--line-2);
    box-shadow: inset 0 -80px 120px rgba(0, 0, 0, 0.35);
    transition: background 0.6s;
  }
  .stage:active {
    cursor: grabbing;
  }
  .stage:focus-visible {
    outline: 2px solid var(--ac);
    outline-offset: 2px;
  }
  .floor {
    position: absolute;
    left: 50%;
    bottom: 9%;
    width: 340px;
    height: 80px;
    margin-left: -170px;
    border-radius: 50%;
    /* подиум: светлая кромка и тень под ним, без размытого пятна */
    background: radial-gradient(closest-side, rgba(255, 255, 255, 0.07), rgba(255, 255, 255, 0.025) 72%, transparent 100%);
    box-shadow:
      inset 0 0 0 1px rgba(255, 255, 255, 0.07),
      inset 0 -6px 14px rgba(0, 0, 0, 0.35),
      0 22px 40px -18px color-mix(in srgb, var(--ac) 45%, transparent);
  }
  .fig {
    position: relative;
    margin-top: 4%;
  }
  .topbar {
    position: absolute;
    left: 12px;
    top: 12px;
    right: 12px;
    display: flex;
    align-items: flex-start;
    gap: 8px;
    pointer-events: none;
  }
  .wearing {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .wname {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .wchip.more {
    --rc: var(--ink-3);
    padding: 4px 10px;
    color: var(--ink-2);
    cursor: pointer;
  }
  .wchip {
    pointer-events: auto;
    max-width: 100%;
    display: inline-flex;
    gap: 6px;
    align-items: center;
    padding: 4px 4px 4px 10px;
    border-radius: 99px;
    font-size: 12px;
    font-weight: 700;
    background: rgba(8, 9, 13, 0.86);
    border: 1px solid color-mix(in srgb, var(--rc) 40%, transparent);
  }
  .wchip.try {
    border-style: dashed;
  }
  .wchip .muted {
    font-weight: 600;
  }
  .ibtn.tiny {
    width: 20px;
    height: 20px;
  }
  /* крестик «снять» у надетой вещи — заметный, краснеет при наведении */
  .wchip .ibtn.tiny {
    border-radius: 50%;
    color: var(--ink);
    background: rgba(255, 255, 255, 0.12);
  }
  .wchip .ibtn.tiny:hover {
    color: #fff;
    background: var(--bad);
  }
  .tools {
    position: absolute;
    right: 12px;
    bottom: 12px;
    display: flex;
    gap: 4px;
    padding: 4px;
    border-radius: 14px;
    background: rgba(8, 9, 13, 0.86);
  }
  .tools .on {
    color: var(--ac);
    background: var(--ac-soft);
  }
  .sep {
    width: 1px;
    align-self: stretch;
    background: var(--line-2);
    margin: 4px 2px;
  }
  .states {
    flex: none;
    pointer-events: auto;
    display: flex;
    padding: 3px;
    border-radius: 12px;
    background: rgba(8, 9, 13, 0.86);
  }
  .seg {
    padding: 6px 10px;
    border-radius: 9px;
    font-size: 12px;
    font-weight: 700;
    color: var(--ink-3);
  }
  .seg.on {
    background: var(--ac-soft);
    color: var(--ac);
  }
  .scrub {
    width: 110px;
    accent-color: var(--ac);
  }
  .chip.sm {
    padding: 2px 8px;
    font-size: 11px;
  }
  .warnline {
    display: flex;
    gap: 5px;
    align-items: center;
    color: var(--warn);
  }
  .nowplay {
    position: absolute;
    left: 12px;
    bottom: 64px;
    display: flex;
    gap: 6px;
    align-items: center;
    padding: 6px 12px;
    border-radius: 99px;
    font-size: 12px;
    font-weight: 700;
    background: rgba(8, 9, 13, 0.86);
    color: var(--ac);
  }
  .trybar,
  .savebar {
    display: flex;
    gap: 10px;
    align-items: center;
    padding: 10px 10px 10px 14px;
    border-radius: var(--r2);
    font-size: 13px;
  }
  .trybar {
    background: var(--ac-soft);
    color: var(--ink);
    border: 1px solid var(--ac-line);
    animation: pop var(--t-el) both;
  }
  /* до двух строк: на 1366×768 фраза «ещё не твоя — это видишь только ты» обрезалась на середине */
  .trybar span {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    line-height: 1.35;
  }
  .trybar .btn,
  .detail .btn {
    flex: none;
    white-space: nowrap;
  }
  .savebar {
    color: var(--ink-3);
    background: rgba(255, 255, 255, 0.03);
  }
  .savebar.busy :global(svg) {
    animation: spin 1s linear infinite;
  }
  .detail {
    display: flex;
    gap: 12px;
    align-items: center;
    padding: 10px 12px;
    border-radius: var(--r2);
    position: relative;
    overflow: hidden;
    background: rgba(16, 17, 24, 0.92);
    border: 1px solid color-mix(in srgb, var(--rc) 28%, var(--line));
    animation: pop 220ms var(--ease) both;
  }
  .detail::before {
    content: '';
    position: absolute;
    left: 0;
    top: 0;
    bottom: 0;
    width: 3px;
    background: var(--rc);
  }
  .dt {
    flex: 1;
    display: grid;
    gap: 2px;
    font-size: 12px;
    min-width: 0;
  }
  .dt b {
    font-size: 15px;
  }
  .about {
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    overflow: hidden;
  }
  .about.open {
    display: block;
  }
  .more {
    justify-self: start;
    padding: 0;
    border: 0;
    background: none;
    color: var(--accent, #39d0ff);
    font: inherit;
    font-size: 12px;
    font-weight: 700;
    cursor: pointer;
  }
  .more:hover {
    text-decoration: underline;
  }
  .rc {
    color: var(--rc);
    font-weight: 800;
  }
  .confetti {
    position: absolute;
    inset: 0;
    pointer-events: none;
    z-index: 2;
  }
  .confetti i {
    position: absolute;
    left: 50%;
    top: 45%;
    width: 8px;
    height: 8px;
    background: hsl(calc(var(--k) * 47) 90% 65%);
    animation: burst 1.4s var(--ease-in) forwards;
    --a: calc(var(--k) * 15deg);
  }
  @keyframes burst {
    to {
      transform: rotate(var(--a)) translateY(-240px) rotate(calc(var(--a) * -3));
      opacity: 0;
    }
  }
  /* ----- витрина ----- */
  .shop {
    min-width: 0;
    display: grid;
    grid-template-rows: auto auto auto auto minmax(0, 1fr);
    grid-template-columns: minmax(0, 1fr);
    gap: 10px;
    min-height: 0;
  }
  .sh {
    display: flex;
    align-items: flex-start;
    gap: 10px;
  }
  .sh > div {
    flex: 1;
    display: grid;
    gap: 4px;
  }
  .sh h1 {
    font-size: 26px;
    font-weight: 800;
  }
  .sh p {
    font-size: 13px;
  }
  .bal {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 5px 5px 5px 6px;
    border-radius: 99px;
    background: rgba(14, 15, 21, 0.85);
    border: 1px solid rgba(255, 255, 255, 0.09);
  }
  .bal:hover {
    border-color: rgba(52, 211, 153, 0.4);
  }
  .bal b {
    font-size: 15px;
  }
  .bp {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .plusbtn {
    display: grid;
    place-items: center;
    width: 26px;
    height: 26px;
    border-radius: 50%;
    background: rgba(52, 211, 153, 0.14);
    color: #34d399;
  }
  .vplus {
    color: #ffd36b;
    border-color: rgba(255, 211, 107, 0.35);
  }
  /* листание зажатием мыши (workshop/dragScroll.ts) */
  .tabs:global(.dragging),
  .grid:global(.dragging) {
    cursor: grabbing;
    user-select: none;
  }
  .tabs:global(.dragging) :global(*),
  .grid:global(.dragging) :global(*) {
    pointer-events: none;
  }
  .tabs {
    display: flex;
    gap: 2px;
    overflow-x: auto;
    padding: 4px;
    border-radius: 16px;
    background: rgba(12, 13, 18, 0.82);
    border: 1px solid rgba(255, 255, 255, 0.06);
    scrollbar-width: none;
  }
  .tab {
    position: relative;
    flex: none;
    display: inline-flex;
    align-items: center;
    gap: 7px;
    padding: 8px 12px;
    border-radius: 12px;
    font-size: 13px;
    font-weight: 700;
    color: var(--ink-3);
    white-space: nowrap;
    transition:
      color 120ms var(--ease),
      background 120ms var(--ease);
  }
  .tab:hover {
    color: var(--ink);
    background: rgba(255, 255, 255, 0.04);
  }
  .tab small {
    font-size: 10.5px;
    color: var(--ink-4);
    font-family: var(--f-mono);
  }
  .tab.on {
    color: #fff;
    background: rgba(255, 255, 255, 0.07);
    box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.08);
  }
  .tab.on::after {
    content: '';
    position: absolute;
    left: 12px;
    right: 12px;
    bottom: 2px;
    height: 2px;
    border-radius: 2px;
    background: var(--ac);
  }
  .tab.on :global(svg:not(.vc)) {
    color: var(--ac);
  }
  .tab.on small {
    color: var(--ink-2);
  }
  .fbar {
    display: flex;
    gap: 8px;
  }
  .search {
    flex: 1;
    display: flex;
    align-items: center;
    gap: 8px;
    padding-left: 12px;
    border-radius: var(--r2);
    background: rgba(14, 15, 21, 0.8);
    border: 1px solid var(--line);
    color: var(--ink-3);
  }
  .search .input {
    flex: 1;
    border: 0;
    background: none;
  }
  .sort {
    width: 170px;
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    align-items: center;
  }
  .chips .chip {
    display: inline-flex;
    gap: 5px;
    align-items: center;
  }
  .chip.up {
    border-style: dashed;
  }
  .chip.winter {
    color: #cfeaff;
    border-color: rgba(170, 215, 255, 0.35);
  }
  .chip.winter.on {
    color: #0d1a2a;
    background: #cfeaff;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(136px, 1fr));
    gap: 12px;
    align-content: start;
    padding: 2px 6px 24px 2px;
    min-height: 0;
  }
  .skel {
    height: 140px;
    border-radius: var(--r2);
    background: linear-gradient(90deg, var(--fill), var(--fill-2), var(--fill));
    background-size: 200% 100%;
    animation: pulse 1.4s ease-in-out infinite;
  }
  .empty {
    grid-column: 1 / -1;
    padding: 40px 0;
    text-align: center;
  }
  .more {
    grid-column: 1 / -1;
    text-align: center;
    color: var(--ink-4);
    font-size: 12px;
    padding: 12px;
  }
  .looks {
    grid-column: 1 / -1;
    display: grid;
    gap: 8px;
  }
  .newlook {
    display: flex;
    gap: 8px;
  }
  .newlook .input {
    flex: 1;
  }
  .look {
    display: flex;
    gap: 12px;
    align-items: center;
    padding: 8px 12px;
    border-radius: var(--r2);
    background: rgba(14, 15, 21, 0.8);
    border: 1px solid var(--line);
  }
  .look b {
    flex: 1;
  }
  .lk-mini {
    display: grid;
    place-items: end center;
    width: 48px;
    height: 100px;
    overflow: hidden;
  }
  /* ----- покупка ----- */
  .buy {
    display: grid;
    gap: 14px;
  }
  .show {
    position: relative;
    display: grid;
    justify-items: center;
    gap: 4px;
    padding: 18px 12px 16px;
    border-radius: var(--r3);
    overflow: hidden;
    isolation: isolate;
    text-align: center;
    background: radial-gradient(120% 90% at 50% 20%, color-mix(in srgb, var(--rc) 22%, transparent), transparent 70%), var(--fill);
    border: 1px solid color-mix(in srgb, var(--rc) 35%, transparent);
  }
  .halo {
    position: absolute;
    left: 50%;
    top: 22px;
    width: 170px;
    height: 170px;
    margin-left: -85px;
    border-radius: 50%;
    z-index: -1;
    background: radial-gradient(closest-side, color-mix(in srgb, var(--rc) 45%, transparent), transparent);
    animation: halo 3s ease-in-out infinite;
  }
  .rays {
    position: absolute;
    left: 50%;
    top: 107px;
    width: 300px;
    height: 300px;
    margin: -150px 0 0 -150px;
    z-index: -1;
    opacity: 0.18;
    background: repeating-conic-gradient(from 0deg, var(--rc) 0deg 6deg, transparent 6deg 24deg);
    mask: radial-gradient(closest-side, #000, transparent);
    animation: rays 18s linear infinite;
  }
  @keyframes halo {
    50% {
      transform: scale(1.08);
      opacity: 0.85;
    }
  }
  @keyframes rays {
    to {
      transform: rotate(360deg);
    }
  }
  .pv {
    animation: float 3.4s ease-in-out infinite;
  }
  @keyframes float {
    50% {
      transform: translateY(-5px);
    }
  }
  .rar {
    margin-top: 6px;
    padding: 2px 10px;
    border-radius: 99px;
    font-size: 11px;
    font-weight: 800;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: #0c0d12;
    background: var(--rc);
  }
  .nm {
    font-size: 22px;
  }
  .kd {
    font-size: 12.5px;
    color: var(--ink-3);
  }
  .bgrid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(96px, 1fr));
    gap: 8px;
    max-height: 260px;
    overflow: auto;
  }
  .bc {
    display: grid;
    justify-items: center;
    gap: 4px;
    padding: 10px 6px 8px;
    border-radius: var(--r2);
    text-align: center;
    background: radial-gradient(90% 70% at 50% 25%, color-mix(in srgb, var(--rc) 18%, transparent), transparent), var(--fill);
    border: 1px solid color-mix(in srgb, var(--rc) 30%, transparent);
  }
  .bn {
    font-size: 11.5px;
    font-weight: 700;
    line-height: 1.2;
  }
  .bp {
    display: inline-flex;
    gap: 3px;
    align-items: center;
    font-size: 12px;
    color: var(--ink-2);
  }
  .cta {
    color: #0c0d12;
    background: linear-gradient(135deg, color-mix(in srgb, var(--rc) 55%, #fff), var(--rc));
    box-shadow: 0 8px 26px color-mix(in srgb, var(--rc) 40%, transparent);
  }
  .note {
    display: flex;
    gap: 6px;
    align-items: flex-start;
  }
  .buy > :global(.ghost) {
    justify-self: center;
  }
  :global(:root[data-gfx='low']) .buy :global(*) {
    animation: none !important;
  }
  .short {
    display: flex;
    gap: 8px;
    align-items: center;
    padding: 10px 12px;
    border-radius: var(--r2);
    background: var(--warn-soft);
    color: var(--warn);
    font-size: 13px;
  }
  .small {
    font-size: 12px;
  }
  .spin {
    display: inline-grid;
    animation: spin 1s linear infinite;
  }
</style>
