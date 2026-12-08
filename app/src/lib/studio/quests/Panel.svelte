<!-- Студия → «Квесты и достижения» (docs/handoff/studio-quests.md, концепт docs/concepts-07-12/studio-quests.html, вариант 1A).
     Книга FTB Quests сборки: главы и группы слева, холст главы, свойства квеста справа. Проверка книги — живая,
     сохранение — только изменённые файлы, перед первой записью — снимок «Машины времени», откат одним кликом.
     Вкладка «Достижения» — свои advancements датапаком vorda_studio. -->
<script lang="ts">
  import Icon from '$lib/icons/Icon.svelte';
  import { toasts } from '$lib/state/toasts.svelte';
  import { duoSaved, onDuoChanged } from '$lib/studio/duo/hook';
  import { onMount, tick } from 'svelte';
  import type { StudioPanelProps } from '../modules';
  import Advancements from './Advancements.svelte';
  import { api, forgetIcon, iconOf, wantIcons } from './api';
  import RichText from './RichText.svelte';
  import { BOOK_TEXT_THEMES, capsOf } from './text';
  import { setTextEnv, textThemeOf, type LinkTarget } from './textenv.svelte';
  import TextThemes from './TextThemes.svelte';
  import { toBody } from './toBody';
  import Canvas from './Canvas.svelte';
  import DecorPanel from './DecorPanel.svelte';
  import { canDecorate, imagesOf, THEME_KEYS } from './decor';
  import DraftDialog from './DraftDialog.svelte';
  import AiDialog from './AiDialog.svelte';
  import DuoConflicts from './DuoConflicts.svelte';
  import { mergeBooks, mergeTheme, type BookConflict } from './duomerge';
  import GamePreview from './GamePreview.svelte';
  import Inspector from './Inspector.svelte';
  import ShapeGlyph from './ShapeGlyph.svelte';
  import { Segmented } from '$lib/ui';
  import ItemIcon from './ItemIcon.svelte';
  import ItemPicker from './ItemPicker.svelte';
  import { chapterIcon, loadRegistry, Reg } from './registry';
  import {
    autoLayout,
    breakCycle,
    canLink,
    changeCount,
    chapterName,
    checkBook,
    cloneQuest,
    count,
    dropMissingDeps,
    giveXp,
    isTemp,
    itemVerdict,
    itemsToConfirm,
    verdictFiles,
    type IssueHit,
    type ItemVerdict,
    newChapter,
    newQuest,
    questMarks,
    plain,
    questName,
    removeQuest,
    type Issue,
  } from './logic';
  import { SHAPE_NAMES, SHAPES, type AdvState, type Book, type Chapter, type ItemRef, type LoadResult } from './types';

  let { slug, pack }: StudioPanelProps = $props();

  let res = $state<LoadResult | null>(null);
  let book = $state<Book | null>(null);
  let adv = $state<AdvState | null>(null);
  let base = $state<Book | null>(null);
  let chId = $state('');
  let selected = $state<string | null>(null);
  let tab = $state<'quests' | 'adv'>('quests');
  let busy = $state<'' | 'load' | 'save' | 'undo' | 'create'>('load');
  let error = $state('');
  let checksOpen = $state(false);
  let draftOpen = $state(false);
  let aiOpen = $state(false);
  /** главы-черновики ИИ-агента: на холсте и в проверке, но в книгу попадают, только когда автор их примет */
  let aiDrafts = $state<Record<string, true>>({});
  const isAiDraft = (id: string) => !!aiDrafts[id];
  /** Студия вдвоём: места, которые мы с другом поменяли по-разному (пока стоит моё) */
  let duoConflicts = $state.raw<BookConflict[]>([]);
  /** правка друга пришла, пока панель читала или сохраняла, — подтянуть, когда освободится */
  let duoLater = $state(false);
  $effect(() => {
    if (busy || !duoLater) return;
    duoLater = false;
    if (!edits && !duoConflicts.length) void load();
    else void duoMerge();
  });
  let confirmUndo = $state(false);
  let iconPick = $state(false);
  /** режим холста: квесты или оформление (картинки главы, фон, цвета) */
  let view = $state<'quests' | 'decor' | 'game'>('quests');
  let imageSel = $state<number | null>(null);
  /** своя тема FTB Quests (ключ → значение) и как она лежит на диске */
  let theme = $state<Record<string, string>>({});
  let themeBase = $state<Record<string, string>>({});
  const themeKey = (t: Record<string, string>) => JSON.stringify(THEME_KEYS.map((k) => t[k] ?? ''));
  const themeEdited = $derived(themeKey(theme) !== themeKey(themeBase));
  const decorOk = $derived(canDecorate(book) && !!res?.theme);
  let names = $state<Record<string, string>>({});
  /** справочник сборки по-русски (мобы, достижения, биомы…) — грузится фоном */
  let reg = $state.raw<Reg | null>(null);
  const allNames = $derived(reg ? { ...reg.names(), ...names } : names);
  /** своя картинка PNG: FTB Quests до 1.20.4 (предмет ftbquests:custom_icon с текстурой) */
  const canPicture = $derived(!!book && !book.readOnly && book.format !== 'legacy112' && book.itemStyle !== 'modern');
  let canvas = $state<{ fit: () => void; focus: (id: string, blink?: boolean) => void }>();

  const namespaces = $derived(res ? new Set(res.namespaces) : null);
  const ro = $derived(!!book?.readOnly);
  const chapters = $derived(book ? [...book.chapters].sort((a, b) => a.order - b.order) : []);
  const chIndex = $derived(book ? book.chapters.findIndex((c) => c.id === chId) : -1);
  const chapter = $derived<Chapter | null>(book && chIndex >= 0 ? book.chapters[chIndex] : null);
  const qIndex = $derived(chapter && selected ? chapter.quests.findIndex((q) => q.id === selected) : -1);
  // предметы, которые правда есть в сборке (модель и состояние блока в JAR включённых модов)
  const known = $derived(reg && reg.items.length ? new Set(reg.items.map((e) => e.id)) : null);
  // Предметы, которых нет в справочнике, хотя мод стоит: дочитываем файлы мода (модель, состояние блока, lang) —
  // семена Brewery и Farmer's Respite без строки item.* в lang иначе считались «нет в сборке».
  let verdictTick = $state(0);
  const toConfirm = $derived(book ? itemsToConfirm(book, res?.namespaces ?? null, known) : []);
  $effect(() => {
    const ids = [...new Set(toConfirm.flatMap((id) => Object.values(verdictFiles(id))))];
    if (ids.length) wantIcons(slug, ids, () => verdictTick++);
  });
  const langs = new Map<string, Record<string, unknown> | null>();
  function langOf(url: string | null): Record<string, unknown> | null {
    if (!url) return null;
    if (!langs.has(url)) {
      let v: Record<string, unknown> | null = null;
      try {
        const b = Uint8Array.from(atob(url.slice(url.indexOf(',') + 1)), (c) => c.charCodeAt(0));
        v = JSON.parse(new TextDecoder().decode(b));
      } catch {
        /* битый lang — как нет */
      }
      langs.set(url, v);
    }
    return langs.get(url)!;
  }
  const confirm = $derived.by(() => {
    void verdictTick;
    return (id: string): ItemVerdict | undefined => {
      const f = verdictFiles(id);
      const [m, s, l] = [iconOf(f.model), iconOf(f.blockstate), iconOf(f.lang)];
      if (m === undefined || s === undefined || l === undefined) return undefined;
      return itemVerdict(id, { model: !!m, blockstate: !!s, lang: langOf(l) });
    };
  });
  /** «Пропустить» в проверке: квест|предмет — до перезагрузки книги */
  let skipped = $state<string[]>([]);
  const issues = $derived<Issue[]>(book ? checkBook(book, res?.namespaces ?? null, allNames, known, confirm, new Set(skipped)) : []);
  /** в счёт — без мягких «не удалось подтвердить» */
  const counted = $derived(issues.filter((i) => i.level !== 'info'));
  const marks = $derived(questMarks(issues));
  const errors = $derived(issues.filter((i) => i.level === 'error').length);
  /** раскрытые списки квестов в проверке (по kind) */
  let openIss = $state<Record<string, boolean>>({});
  /** задача или награда, на которой открыть карточку квеста */
  let spot = $state<string | null>(null);
  let replaceHit = $state<IssueHit | null>(null);
  // Правая панель: ширину тянут за левый край (340–560, запоминается), «Развернуть» — широким листом поверх холста
  const SIDE_MIN = 340;
  const SIDE_MAX = 560;
  const clampSide = (w: number) => Math.round(Math.max(SIDE_MIN, Math.min(SIDE_MAX, w)));
  let sideW = $state(clampSide(Number(localStorage.getItem('studio.quests.sideW')) || 360));
  let sheet = $state(false);
  let sideDrag: { x: number; w: number } | null = null;
  function gripDown(e: PointerEvent) {
    if (e.button !== 0) return;
    sideDrag = { x: e.clientX, w: sideW };
    try {
      (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    } catch {
      /* указатель уже отпущен */
    }
  }
  function gripMove(e: PointerEvent) {
    if (sideDrag) sideW = clampSide(sideDrag.w + sideDrag.x - e.clientX);
  }
  function gripUp() {
    if (!sideDrag) return;
    sideDrag = null;
    localStorage.setItem('studio.quests.sideW', String(sideW));
  }
  function gripKey(e: KeyboardEvent) {
    const d = e.key === 'ArrowLeft' ? 20 : e.key === 'ArrowRight' ? -20 : 0;
    if (!d) return;
    e.preventDefault();
    sideW = clampSide(sideW + d);
    localStorage.setItem('studio.quests.sideW', String(sideW));
  }
  const edits = $derived((book && base ? changeCount(base, { ...book, chapters: book.chapters.filter((c) => !isAiDraft(c.id)) }) : 0) + (themeEdited ? 1 : 0));
  const aiCount = $derived(book ? book.chapters.filter((c) => isAiDraft(c.id)).length : 0);
  const groups = $derived.by(() => {
    if (!book) return [];
    const out: { id: string; title: string; chapters: Chapter[] }[] = book.groups.map((g) => ({ id: g.id, title: g.shown ?? g.title, chapters: [] as Chapter[] }));
    const none = { id: '', title: book.groups.length ? 'Без группы' : '', chapters: [] as Chapter[] };
    for (const c of chapters) (out.find((g) => g.id === c.group) ?? none).chapters.push(c);
    return none.chapters.length ? [none, ...out] : out;
  });
  const chapterMark = (c: Chapter) => {
    let m: 'error' | 'warn' | null = null;
    for (const q of c.quests) {
      const k = marks.get(q.id);
      if (k === 'error') return 'error';
      if (k === 'warn') m = 'warn';
    }
    return m;
  };
  const formatText = $derived.by(() => {
    if (!book) return '';
    const f = book.format === 'json5' ? 'JSON5 (26.x)' : book.format === 'snbt' ? 'SNBT' : book.format === 'legacy112' ? '1.12 (папка на главу)' : 'старый формат';
    const l = book.langMode === 'inline' ? 'тексты в главах' : `тексты в lang/${book.lang}`;
    return `FTB Quests · ${f} · ${l}`;
  });

  const clone = <T,>(v: T): T => JSON.parse(JSON.stringify(v));

  // текст книги без кодов (RichText): что умеет версия, шрифты сборки, куда ссылаться, акцент темы текста
  const textCaps = $derived(capsOf(book?.format ?? 'snbt', res?.minecraft || pack.minecraft || ''));
  let packFonts = $state<string[] | null>(null);
  const textLinks = $derived<LinkTarget[]>(
    book
      ? [
          ...chapters.filter((c) => !isTemp(c.id)).map((c): LinkTarget => ({ id: c.id, name: plain(chapterName(c)), kind: 'chapter' })),
          ...chapters.flatMap((c) => c.quests.filter((q) => !isTemp(q.id)).map((q): LinkTarget => ({ id: q.id, name: plain(questName(q, allNames)), kind: 'quest', where: plain(chapterName(c)) }))),
        ]
      : [],
  );
  const textAccent = $derived.by(() => {
    const t = BOOK_TEXT_THEMES.find((x) => x.id === textThemeOf(slug));
    return t ? { id: 'accent', name: `Акцент «${t.name}»`, style: t.accent } : null;
  });
  function loadFonts() {
    const take = () => {
      const u = iconOf('list:fonts');
      if (u === undefined) return false;
      try {
        const bin = atob((u ?? '').slice((u ?? '').indexOf(',') + 1));
        const v = u ? JSON.parse(new TextDecoder().decode(Uint8Array.from(bin, (c) => c.charCodeAt(0)))) : [];
        packFonts = Array.isArray(v) ? v.filter((x): x is string => typeof x === 'string') : [];
      } catch {
        packFonts = [];
      }
      return true;
    };
    if (!take()) wantIcons(slug, ['list:fonts'], take);
  }
  setTextEnv(() => ({
    slug,
    caps: textCaps,
    fonts: packFonts,
    links: textLinks,
    bg: 0x1e1e1e,
    accent: textAccent,
    onfont: () => {
      forgetIcon('list:fonts');
      loadFonts();
    },
  }));

  async function load(lang: string | null = book?.lang ?? null) {
    busy = 'load';
    error = '';
    // черновики ИИ переживают перечитывание книги (сохранение, правка вдвоём)
    const held = book ? book.chapters.filter((c) => isAiDraft(c.id)).map((c) => clone($state.snapshot(c) as Chapter)) : [];
    try {
      const r = await api.load(slug, lang);
      res = r;
      book = r.book ? clone(r.book) : null;
      base = r.book ? clone(r.book) : null;
      duoConflicts = [];
      if (book) book.chapters.push(...held.filter((h) => !book!.chapters.some((c) => c.id === h.id)));
      theme = { ...(r.theme?.values ?? {}) };
      themeBase = { ...theme };
      if (book && !canDecorate(book)) view = 'quests';
      imageSel = null;
      adv = clone(r.adv);
      if (book && !book.chapters.some((c) => c.id === chId)) chId = [...book.chapters].sort((a, b) => a.order - b.order)[0]?.id ?? '';
      if (selected && !book?.chapters.some((c) => c.quests.some((q) => q.id === selected))) selected = null;
      void loadNames();
      loadFonts();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      busy = '';
    }
  }

  async function loadNames() {
    if (!book) return;
    const ids = new Set<string>();
    for (const c of book.chapters) for (const q of c.quests) for (const t of q.tasks) if (t.item && !names[t.item.id]) ids.add(t.item.id);
    if (!ids.size) return;
    try {
      const got = await api.names(slug, [...ids].slice(0, 400));
      names = { ...names, ...got };
    } catch {
      /* названия — по id */
    }
  }

  async function save() {
    if (!book || ro || !edits) return;
    busy = 'save';
    error = '';
    try {
      const snap = $state.snapshot(book) as Book;
      // непринятые черновики ИИ не пишутся; связи на их квесты — тоже
      const draftQ = new Set(snap.chapters.filter((c) => isAiDraft(c.id)).flatMap((c) => c.quests.map((q) => q.id)));
      snap.chapters = snap.chapters.filter((c) => !isAiDraft(c.id));
      for (const c of snap.chapters) for (const q of c.quests) q.deps = q.deps.filter((d) => !draftQ.has(d));
      // подпись квеста без названия для сводки сохранения — как на холсте («2× Хлеб»), а не голый id
      for (const c of snap.chapters)
        for (const q of c.quests) {
          const t = q.tasks.find((x) => x.item);
          const n = questName(q, allNames);
          q.label = !plain(q.shown ?? q.title).trim() && t && t.count > 1 ? `${t.count}× ${n}` : n;
        }
      if (themeEdited) snap.theme = { values: Object.fromEntries(THEME_KEYS.map((k) => [k, theme[k] ?? ''])) };
      const r = await api.save(slug, snap);
      duoSaved(slug, 'quests');
      if (selected && r.ids[selected]) selected = r.ids[selected];
      if (r.ids[chId]) chId = r.ids[chId];
      await load();
      if (r.files.length)
        toasts.ok('Книга сохранена', `${r.changes.length ? r.changes.slice(0, 3).join('; ') + (r.changes.length > 3 ? ` и ещё ${r.changes.length - 3}` : '') + ' · ' : ''}${count(r.files.length, 'файл', 'файла', 'файлов')}${r.snapshotId ? ' · перед записью — снимок «Машины времени»' : ''}`, { label: 'Откатить', run: () => (confirmUndo = true) });
      else toasts.ok('Нечего сохранять', 'Книга на диске уже такая.');
      const lost = issues.find((i) => i.kind === 'missing-item');
      if (lost) toasts.show({ title: 'Есть предметы, которых нет в сборке', text: lost.text, icon: 'alert', ms: 9000, action: { label: 'Показать', run: () => (checksOpen = true) } });
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      busy = '';
    }
  }

  async function undo() {
    confirmUndo = false;
    busy = 'undo';
    try {
      const files = await api.undo(slug);
      await load();
      toasts.ok('Откатили', `${count(files.length, 'файл вернулся', 'файла вернулись', 'файлов вернулись')} к виду до правок Студии.`);
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      busy = '';
    }
  }

  async function createBook() {
    busy = 'create';
    try {
      await api.create(slug);
      await load();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      busy = '';
    }
  }

  // ---------- правка ----------
  function addQuest(x: number, y: number) {
    if (!chapter || ro) return;
    const q = newQuest(x, y);
    chapter.quests.push(q);
    selected = q.id;
  }

  function link(from: string, to: string) {
    if (!book || !chapter) return;
    const q = chapter.quests.find((x) => x.id === to);
    if (!q) return;
    if (q.deps.includes(from)) {
      q.deps = q.deps.filter((d) => d !== from);
      return;
    }
    if (!canLink(book, from, to)) {
      toasts.error('Такая связь замкнёт круг', 'Квесты стали бы ждать друг друга — в игре их не открыть.');
      return;
    }
    q.deps = [...q.deps, from];
  }

  function move(id: string, x: number, y: number) {
    const q = chapter?.quests.find((v) => v.id === id);
    if (q) {
      q.x = x;
      q.y = y;
    }
  }

  function layout() {
    if (!chapter) return;
    const pos = autoLayout(chapter);
    for (const q of chapter.quests) {
      const p = pos.get(q.id);
      if (p) {
        q.x = p.x;
        q.y = p.y;
      }
    }
    void tick().then(() => canvas?.fit());
  }

  function removeSelected() {
    if (!book || !selected || ro) return;
    removeQuest(book, selected);
    selected = null;
  }

  function cloneSelected() {
    if (!chapter || qIndex < 0) return;
    const c = cloneQuest(chapter.quests[qIndex]);
    chapter.quests.push(c);
    selected = c.id;
  }

  function addChapter() {
    if (!book || ro) return;
    const c = newChapter('Новая глава', Math.max(0, ...book.chapters.map((x) => x.order)) + 1);
    c.group = chapter?.group ?? '';
    book.chapters.push(c);
    chId = c.id;
    selected = null;
  }

  function removeChapter() {
    if (!book || !chapter) return;
    if (chapter.quests.length && !confirm(`Удалить главу «${chapterName(chapter)}» и ${count(chapter.quests.length, 'квест', 'квеста', 'квестов')} в ней? До сохранения можно передумать — просто не сохраняй.`)) return;
    const gone = new Set(chapter.quests.map((q) => q.id));
    book.chapters = book.chapters.filter((c) => c.id !== chapter!.id);
    for (const c of book.chapters) for (const q of c.quests) q.deps = q.deps.filter((d) => !gone.has(d));
    chId = book.chapters[0]?.id ?? '';
    selected = null;
  }

  function acceptDraft(c: Chapter) {
    if (!book) return;
    draftOpen = false;
    const ch = clone(c);
    ch.order = Math.max(0, ...book.chapters.map((x) => x.order)) + 1;
    book.chapters.push(ch);
    chId = ch.id;
    selected = null;
    toasts.ok('Черновик в книге', `${count(ch.quests.length, 'квест', 'квеста', 'квестов')}. Поправь тексты и нажми «Сохранить».`);
  }

  function acceptAi(list: Chapter[], b: { title: string; story: string }) {
    if (!book) return;
    aiOpen = false;
    let order = Math.max(0, ...book.chapters.map((x) => x.order));
    for (const c of list) {
      const ch = clone(c);
      ch.order = ++order;
      book.chapters.push(ch);
      aiDrafts[ch.id] = true;
    }
    chId = list[0]?.id ?? chId;
    selected = null;
    void loadNames();
    toasts.ok(`Черновик: «${b.title}»`, `${count(list.length, 'глава', 'главы', 'глав')} на холсте. Посмотри, поправь и прими нужные — непринятые не сохраняются.`);
  }
  function keepAi(id: string | null) {
    const ids = id ? [id] : Object.keys(aiDrafts);
    for (const x of ids) delete aiDrafts[x];
    if (ids.length) toasts.ok(ids.length > 1 ? 'Главы приняты' : 'Глава принята', 'Теперь это обычные главы книги — нажми «Сохранить».');
  }
  function dropAi(id: string) {
    if (!book) return;
    const gone = new Set(book.chapters.find((c) => c.id === id)?.quests.map((q) => q.id) ?? []);
    book.chapters = book.chapters.filter((c) => c.id !== id);
    for (const c of book.chapters) for (const q of c.quests) q.deps = q.deps.filter((d) => !gone.has(d));
    delete aiDrafts[id];
    if (chId === id) chId = chapters.find((c) => c.id !== id)?.id ?? '';
    selected = null;
  }

  /** Квесты замечания: у предметных — с местом в квесте, у остальных — просто квест */
  function rowsOf(i: Issue): IssueHit[] {
    if (i.hits) return i.hits;
    if (!book) return [];
    return i.quests.flatMap((q) => {
      const c = book!.chapters.find((x) => x.quests.some((y) => y.id === q));
      return c ? [{ quest: q, chapter: c.id, item: '', part: 'icon' as const, partId: null }] : [];
    });
  }
  const questOf = (h: IssueHit) => book?.chapters.find((c) => c.id === h.chapter)?.quests.find((q) => q.id === h.quest) ?? null;

  /** К самому квесту: его глава, квест в центре холста, выделен и мигает, карточка — на нужной задаче/награде */
  function goHit(h: IssueHit) {
    if (!book) return;
    checksOpen = false;
    tab = 'quests';
    if (view !== 'quests') view = 'quests';
    imageSel = null;
    chId = h.chapter;
    selected = h.quest;
    spot = h.partId;
    void tick().then(() => canvas?.focus(h.quest, true));
  }

  function show(i: Issue) {
    const rows = rowsOf(i);
    if (rows.length) goHit(rows[0]);
  }

  /** «Заменить предмет…» в проверке: в задаче, награде или значке квеста */
  function replaceItem(h: IssueHit, it: ItemRef) {
    const q = questOf(h);
    if (!q) return;
    if (h.part === 'task') {
      const t = q.tasks.find((x) => x.id === h.partId);
      if (t?.item) t.item = { id: it.id, count: 1 };
    } else if (h.part === 'reward') {
      const r = q.rewards.find((x) => x.id === h.partId);
      if (r?.item) r.item = { id: it.id, count: 1 };
    } else q.icon = it.texture ? it : { id: it.id, count: 1 };
    replaceHit = null;
    toasts.ok('Предмет заменён', `«${questName(q, allNames)}»: ${it.id}. Проверка обновилась.`);
  }

  function fix(i: Issue) {
    if (!book) return;
    if (i.kind === 'cycle') {
      const r = breakCycle(book, i.quests);
      if (r) toasts.ok('Связь убрана', 'Круг разорван — проверь, что порядок квестов тот, что нужен.');
    } else if (i.kind === 'missing-dep') dropMissingDeps(book);
    else if (i.kind === 'no-rewards') giveXp(book, i.quests, 100);
  }

  function key(e: KeyboardEvent) {
    const t = e.target as HTMLElement;
    const typing = t && (t.tagName === 'INPUT' || t.tagName === 'TEXTAREA' || t.tagName === 'SELECT' || t.isContentEditable);
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 's' && tab === 'quests') {
      e.preventDefault();
      void save();
    } else if (!typing && (e.key === 'Delete' || e.key === 'Backspace') && view === 'decor' && imageSel !== null && chIndex >= 0 && book && !ro) {
      e.preventDefault();
      book.chapters[chIndex].images = imagesOf(book.chapters[chIndex]).filter((_, i) => i !== imageSel);
      imageSel = null;
    } else if (!typing && (e.key === 'Delete' || e.key === 'Backspace') && selected && tab === 'quests' && view === 'quests') {
      e.preventDefault();
      removeSelected();
    } else if (!typing && e.key === 'Escape') {
      selected = null;
      imageSel = null;
    }
  }

  /** Друг сохранил книгу, а у меня несохранённое: его правка — поверх, моя остаётся; revs — с диска, чтобы
   *  сохранение не упёрлось в «Файл … изменился после открытия Студии». Где оба меняли одно — выбор (duomerge.ts). */
  async function duoMerge() {
    if (!book || !base) return load();
    busy = 'load';
    error = '';
    try {
      const r = await api.load(slug, book.lang);
      if (!r.book || !book || !base) {
        busy = '';
        return load();
      }
      // снимок — после чтения: правки, сделанные, пока читали, тоже мои
      const snap = $state.snapshot(book) as Book;
      const held = snap.chapters.filter((c) => isAiDraft(c.id));
      const mine = { ...snap, chapters: snap.chapters.filter((c) => !isAiDraft(c.id)) };
      const m = mergeBooks($state.snapshot(base) as Book, mine, r.book, (q) => plain(questName(q, allNames)));
      const themeWas = { ...themeBase };
      res = r;
      base = clone(r.book);
      book = m.book;
      book.chapters.push(...held.filter((h) => !book!.chapters.some((c) => c.id === h.id)));
      themeBase = { ...(r.theme?.values ?? {}) };
      theme = mergeTheme(themeWas, { ...theme }, themeBase);
      if (!book.chapters.some((c) => c.id === chId)) chId = [...book.chapters].sort((a, b) => a.order - b.order)[0]?.id ?? '';
      if (selected && !book.chapters.some((c) => c.quests.some((q) => q.id === selected))) selected = null;
      if (imageSel !== null && (!chapter || imageSel >= imagesOf(chapter).length)) imageSel = null;
      const fresh = new Set(m.conflicts.map((c) => c.key));
      duoConflicts = [...duoConflicts.filter((c) => !fresh.has(c.key)), ...m.conflicts];
      if (!m.conflicts.length) toasts.ok('Правка друга в книге', 'Твои несохранённые правки на месте — сохрани, когда будешь готов.');
      void loadNames();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      busy = '';
    }
  }

  function duoPick(list: BookConflict[], keepMine: boolean) {
    if (!book) return;
    if (!keepMine) for (const c of list) c.take(book);
    const done = new Set(list.map((c) => c.key));
    duoConflicts = duoConflicts.filter((c) => !done.has(c.key));
  }

  function duoFocus(c: BookConflict) {
    if (!book) return;
    const q = /^q:([^/]+)/.exec(c.key)?.[1];
    const ch = /^ch:([^/]+)/.exec(c.key)?.[1];
    if (q) {
      const at = book.chapters.find((x) => x.quests.some((y) => y.id === q));
      if (!at) return;
      chId = at.id;
      selected = q;
      view = 'quests';
      void tick().then(() => canvas?.focus(q));
    } else if (ch && book.chapters.some((x) => x.id === ch)) chId = ch;
  }

  onMount(() => {
    void load(null);
    void loadRegistry(slug).then((d) => d && (reg = new Reg(d)));
    // Студия вдвоём: правка друга уже в файлах — перечитать; при своих несохранённых — слить, свои не теряем
    return onDuoChanged(slug, 'quests', () => {
      duoLater = true;
    });
  });
</script>

<svelte:window onkeydown={key} />

<div class="qs panel">
  <div class="head">
    <h3 class="disp">Квесты и достижения</h3>
    <div class="seg">
      <button class:on={tab === 'quests'} onclick={() => (tab = 'quests')}>Квесты FTB</button>
      <button class:on={tab === 'adv'} onclick={() => (tab = 'adv')}>Достижения</button>
    </div>
    {#if tab === 'quests' && book}
      <div class="seg">
        <button class:on={view === 'quests'} onclick={() => ((view = 'quests'), (imageSel = null))}>Квесты</button>
        {#if decorOk}<button class:on={view === 'decor'} onclick={() => ((view = 'decor'), (selected = null))}>Оформление</button>{/if}
        <button class:on={view === 'game'} onclick={() => ((view = 'game'), (imageSel = null))} title="Книга глазами игрока: шрифт, рамки и значки из сборки">Как в игре</button>
      </div>
    {/if}
    {#if tab === 'quests' && book}
      <span class="tag fmt">{formatText}</span>
      {#if book.langMode !== 'inline'}
        <select class="input sm lang" value={book.lang} disabled={edits > 0} title={edits ? 'Сначала сохрани правки' : 'Язык текстов'} onchange={(e) => load(e.currentTarget.value)}>
          {#each [...new Set([...book.languages, 'ru_ru', 'en_us'])] as l (l)}<option value={l}>{l === 'ru_ru' ? 'русский' : l === 'en_us' ? 'английский' : l}</option>{/each}
        </select>
      {/if}
    {/if}
    <span class="grow"></span>
    {#if tab === 'quests' && book}
      <button class="tag fx chk" class:bad={errors > 0} class:warn={!errors && counted.length > 0} class:ok={!counted.length} onclick={() => (checksOpen = true)}>
        {counted.length ? `Проверка: ${counted.length}` : 'Проверка: всё хорошо'}
      </button>
    {/if}
    {#if res?.canUndo}
      <button class="btn sm ghost fx" disabled={busy !== ''} onclick={() => (confirmUndo = true)} aria-label="Машина времени" title="Вернуть все файлы, которые Студия поменяла в квестах и достижениях"><Icon name="undo" size={14} /><span class="mt">Машина времени</span></button>
    {/if}
    {#if tab === 'quests' && book && !ro}
      <button class="btn primary sm fx" disabled={busy !== '' || !edits} onclick={save}>{busy === 'save' ? 'Сохраняю…' : edits ? `Сохранить · ${count(edits, 'правка', 'правки', 'правок')}` : 'Сохранено'}</button>
    {/if}
  </div>

  {#if error}
    <div class="note err"><Icon name="alert" size={16} /><span>{error}</span><button class="btn sm ghost fx" onclick={() => load()}>Обновить книгу</button></div>
  {/if}

  {#if duoConflicts.length && tab === 'quests' && book}
    <DuoConflicts list={duoConflicts} pick={duoPick} onfocus={duoFocus} />
  {/if}

  {#if busy === 'load' && !res}
    <div class="center"><span class="spin"></span>Читаю книгу квестов…</div>
  {:else if tab === 'adv'}
    {#if adv}
      <div class="fill"><Advancements {slug} bind:adv mods={res?.mods ?? []} names={allNames} {namespaces} {reg} canPicture={!!res?.ftbInstalled && book?.itemStyle !== 'modern'} onsaved={() => res && (res.canUndo = true)} /></div>
    {/if}
  {:else if !book}
    <div class="center">
      {#if res?.bookError}
        <b>Книга квестов не читается</b><span class="muted">{res.bookError}</span>
      {:else if res?.ftbInstalled}
        <b>В сборке есть FTB Quests, но книги ещё нет</b>
        <span class="muted">Создай пустую книгу — главы и квесты добавишь здесь. Формат — под Minecraft {res.minecraft || pack.minecraft}.</span>
        <button class="btn primary fx" disabled={busy !== ''} onclick={createBook}>{busy === 'create' ? 'Создаю…' : 'Создать книгу'}</button>
      {:else}
        <b>В сборке нет FTB Quests</b>
        <span class="muted">Поставь мод FTB Quests во вкладке «Моды» — или делай свои достижения во вкладке «Достижения» (работают без модов).</span>
        <button class="btn fx" onclick={() => (tab = 'adv')}>К достижениям</button>
      {/if}
    </div>
  {:else}
    {#if ro}<div class="note warn"><Icon name="lock" size={16} /><span>{book.readOnly}</span></div>{/if}
    {#if book.limits?.length}
      <details class="note info">
        <summary><Icon name="info" size={16} /><span>Книга для 1.12: Студия правит её, кроме нескольких вещей — каких?</span></summary>
        <ul>{#each book.limits as l (l)}<li>{l}</li>{/each}</ul>
      </details>
    {/if}
    {#if book.problems.length}<div class="note warn" title={book.problems.map((p) => `${p.file}: ${p.error}`).join('\n')}><Icon name="alert" size={16} /><span>Студия не трогает: {book.problems.length === 1 ? `${book.problems[0].file.split('/').pop()} — ${book.problems[0].error}` : `${book.problems.map((p) => p.file.split('/').pop()).join(', ')} (почему — при наведении)`}</span></div>{/if}
    <div class="cols" class:wide={!!chapter && (qIndex >= 0 || (view === 'decor' && decorOk))} style:--side-w="{sideW}px">
      <aside class="chap scroll">
        {#each groups as g (g.id)}
          {#if g.title}<div class="lbl grp">{g.title}</div>{/if}
          {#each g.chapters as c (c.id)}
            {@const m = chapterMark(c)}
            <button class="ch fx" class:on={c.id === chId} onclick={() => ((chId = c.id), (selected = null))}>
              <span class="ico"><ItemIcon {slug} id={chapterIcon(c, reg)} size={20} fallback="quest" /></span>
              <span class="nm">{chapterName(c)}</span>
              {#if isAiDraft(c.id)}<span class="aid">ИИ</span>{/if}
              <em>{c.quests.length}</em>
              {#if m}<i class="dot {m === 'error' ? 'bad' : 'warn'}"></i>{/if}
            </button>
            {#if isAiDraft(c.id) && c.id === chId}
              <div class="aibar">
                <span class="small">Черновик ИИ — в книге его ещё нет</span>
                <button class="btn sm primary fx" onclick={() => keepAi(c.id)}><Icon name="check" size={13} />Принять главу</button>
                <button class="btn sm ghost fx" onclick={() => dropAi(c.id)}>Убрать</button>
              </div>
            {/if}
          {/each}
        {/each}
        {#if aiCount > 1}<button class="btn sm ghost fx allai" onclick={() => keepAi(null)}><Icon name="check" size={13} />Принять все черновики ИИ ({aiCount})</button>{/if}
        {#if !ro}
          <div class="acts">
            <button class="btn sm ghost fx" onclick={addChapter}><Icon name="plus" size={14} />Глава</button>
            <button class="btn sm fx gold" onclick={() => (draftOpen = true)}><Icon name="wand" size={14} />Черновик главы по моду</button>
            <button class="btn sm fx" onclick={() => (aiOpen = true)}><Icon name="sparkles" size={14} />ИИ-агент квестов</button>
          </div>
        {/if}
      </aside>

      {#if chapter && view === 'game'}
        <GamePreview
          {slug}
          {book}
          {chIndex}
          theme={decorOk ? theme : {}}
          names={allNames}
          {known}
          {namespaces}
          mods={res?.mods ?? []}
          minecraft={res?.minecraft || pack.minecraft}
          {selected}
          onselect={(id) => (selected = id)}
          onchapter={(i) => ((chId = book!.chapters[i].id), (selected = null))}
        />
      {:else if chapter}
        <Canvas
          bind:this={canvas}
          {slug}
          {chapter}
          {selected}
          {marks}
          names={allNames}
          {reg}
          {namespaces}
          defaultShape={book.defaultShape}
          readOnly={ro}
          theme={decorOk ? theme : {}}
          decor={view === 'decor'}
          {imageSel}
          onimagesel={(i) => (imageSel = i)}
          onimage={(i, p) => {
            const im = book?.chapters[chIndex]?.images?.[i];
            if (im) Object.assign(im, p);
          }}
          onselect={(id) => (selected = id)}
          onlink={link}
          onadd={addQuest}
          onlayout={layout}
          onmove={move}
          onmoved={() => {}}
        />
      {:else}
        <div class="center">Глав пока нет. Добавь главу или собери черновик по моду.</div>
      {/if}

      <aside class="side" class:sheet={sheet && !!chapter && (qIndex >= 0 || (view === 'decor' && decorOk))}>
        {#if chapter && (qIndex >= 0 || (view === 'decor' && decorOk))}
          <button
            type="button"
            class="grip"
            aria-label="Ширина панели: {sideW} точек, стрелки — шире или уже"
            title="Потяни, чтобы сделать панель шире или уже"
            onpointerdown={gripDown}
            onpointermove={gripMove}
            onpointerup={gripUp}
            onpointercancel={gripUp}
            onkeydown={gripKey}
          ></button>
          <div class="stools">
            <button class="btn sm ghost fx" onclick={() => (sheet = !sheet)} title={sheet ? 'Вернуть панель на место справа' : 'Открыть настройки широким листом поверх холста'}><Icon name={sheet ? 'windowed' : 'fullscreen'} size={13} />{sheet ? 'Свернуть' : 'Развернуть'}</button>
          </div>
        {/if}
        {#if chapter && view === 'decor' && decorOk}
          <DecorPanel {slug} bind:book {chIndex} bind:theme bind:imageSel place={res?.theme?.place ?? 'kubejs/assets'} names={allNames} {reg} mods={res?.mods ?? []} readOnly={ro} />
        {:else if chapter && qIndex >= 0}
          <Inspector
            {slug}
            {spot}
            bind:quest={book.chapters[chIndex].quests[qIndex]}
            {book}
            chapterTitle={chapterName(chapter)}
            names={allNames}
            {reg}
            {canPicture}
            mods={res?.mods ?? []}
            {namespaces}
            readOnly={ro}
            onfocus={(id) => {
              const c = book?.chapters.find((x) => x.quests.some((q) => q.id === id));
              if (c) {
                chId = c.id;
                selected = id;
                void tick().then(() => canvas?.focus(id));
              }
            }}
            onclone={cloneSelected}
            onremove={removeSelected}
          />
        {:else if chapter}
          <div class="chform">
            <div class="hd">
              <button class="big fx" disabled={ro} onclick={() => (iconPick = true)} title="Иконка главы"><ItemIcon {slug} id={chapterIcon(chapter, reg)} size={30} fallback="quest" /></button>
              <div><span class="lbl">Глава</span><div class="sub mono">{chapter.filename || 'новая'}{imagesOf(chapter).length ? ` · картинок: ${imagesOf(chapter).length}` : ''}</div></div>
            </div>
            <section>
              <span class="lbl">Название</span>
              <RichText label="Название главы" disabled={ro} value={[book.chapters[chIndex].title]} onchange={(v) => (book!.chapters[chIndex].title = v[0])} />
              <RichText label="Подзаголовок главы" multiline disabled={ro} value={chapter.subtitle} onchange={(v) => (book!.chapters[chIndex].subtitle = v.length === 1 && !v[0] ? [] : v)} placeholder="Подзаголовок" />
            </section>
            <TextThemes {slug} bind:book {chIndex} caps={textCaps} readOnly={ro} />
            <section>
              <span class="lbl">Группа</span>
              <select class="input" disabled={ro || book.format === 'legacy112'} title={book.format === 'legacy112' ? 'Группы глав в 1.12 правятся только в игре' : undefined} bind:value={book.chapters[chIndex].group}>
                <option value="">без группы</option>
                {#each book.groups as g (g.id)}<option value={g.id}>{g.shown ?? g.title}</option>{/each}
              </select>
              <Segmented
                label="Форма квестов по умолчанию"
                size="sm"
                disabled={ro}
                value={book.chapters[chIndex].defaultShape}
                options={[{ value: '', label: 'как в книге', title: `Как в книге: ${SHAPE_NAMES[book.defaultShape] ?? book.defaultShape}` }, ...SHAPES.map((s) => ({ value: s as string, title: SHAPE_NAMES[s] }))]}
                onchange={(v) => (book!.chapters[chIndex].defaultShape = v)}
              >
                {#snippet item(o)}{#if o.value}<ShapeGlyph shape={o.value} />{:else}<span class="small">{o.label}</span>{/if}{/snippet}
              </Segmented>
            </section>
            <section>
              <span class="lbl">Название книги</span>
              <input class="input" disabled={ro || book.format === 'legacy112'} title={book.format === 'legacy112' ? 'В 1.12 название книги правится только в игре' : 'Заголовок окна квестов в игре (без него FTB пишет «Модпак»)'} bind:value={book.title} placeholder="Без названия — в игре будет «Модпак»" />
            </section>
            <section class="stat">
              <span>Квестов <b class="mono">{chapter.quests.length}</b></span>
              <span>Связей <b class="mono">{chapter.quests.reduce((a, q) => a + q.deps.length, 0)}</b></span>
              <span>Наград <b class="mono">{chapter.quests.reduce((a, q) => a + q.rewards.length, 0)}</b></span>
            </section>
            <p class="small muted pad">Выбери квест на холсте, чтобы править задачи и награды. Двойной щелчок по пустому месту — новый квест.</p>
            {#if !ro}<div class="pad"><button class="btn sm danger fx" onclick={removeChapter}><Icon name="trash" size={14} />Удалить главу</button></div>{/if}
          </div>
        {/if}
      </aside>
    </div>
  {/if}
</div>

{#if checksOpen}
  <div class="scrim" use:toBody onpointerdown={(e) => e.target === e.currentTarget && (checksOpen = false)} role="presentation">
    <div class="dlg panel" role="dialog" aria-modal="true" aria-labelledby="ck-h">
      <header>
        <h3 id="ck-h" class="disp">Проверка книги</h3>
        <span class="tag">{count(book?.chapters.length ?? 0, 'глава', 'главы', 'глав')} · {count(book?.chapters.reduce((a, c) => a + c.quests.length, 0) ?? 0, 'квест', 'квеста', 'квестов')}</span>
        <span class="grow"></span>
        {#if errors}<span class="tag bad">{count(errors, 'ошибка', 'ошибки', 'ошибок')}</span>{/if}
        {#if counted.length - errors}<span class="tag warn">{count(counted.length - errors, 'замечание', 'замечания', 'замечаний')}</span>{/if}
        <button class="btn sm ghost fx" onclick={() => (checksOpen = false)}>Esc</button>
      </header>
      <div class="list scroll">
        {#each issues as i, n (n)}
          {@const rows = rowsOf(i)}
          {@const open = !!openIss[i.kind]}
          <div class="iss {i.level}">
            <span class="mk"><Icon name={i.level === 'error' ? 'alert' : 'info'} size={15} /></span>
            <div class="txt">{i.text}</div>
            <div class="btns">
              {#if rows.length === 1}<button class="btn sm ghost fx" onclick={() => show(i)}>Показать</button>
              {:else if rows.length > 1}<button class="btn sm ghost fx" aria-expanded={open} onclick={() => (openIss[i.kind] = !open)}>{open ? 'Свернуть' : `Квесты · ${rows.length}`}<Icon name={open ? 'up' : 'down'} size={13} /></button>{/if}
              {#if !ro && i.kind === 'cycle'}<button class="btn sm primary fx" onclick={() => fix(i)}>Убрать связь</button>{/if}
              {#if !ro && i.kind === 'missing-dep'}<button class="btn sm fx" onclick={() => fix(i)}>Убрать связи</button>{/if}
              {#if !ro && i.kind === 'no-rewards'}<button class="btn sm fx" onclick={() => fix(i)}>+100 опыта всем</button>{/if}
            </div>
          </div>
          {#if (open || rows.length === 1) && rows.length && i.hits}
            <ul class="hits" class:one={rows.length === 1}>
              {#each rows.slice(0, 60) as h (h.quest + '|' + h.item + '|' + (h.partId ?? 'icon'))}
                {@const q = questOf(h)}
                {@const c = book?.chapters.find((x) => x.id === h.chapter)}
                <li>
                  <button class="hit fx" onclick={() => goHit(h)} title="Открыть квест на холсте">
                    <ItemIcon {slug} id={h.item || (q?.icon?.id ?? '')} size={22} />
                    <span class="hq"><b>{q ? questName(q, allNames) : h.quest}</b><small>{c ? chapterName(c) : ''} · {h.part === 'task' ? 'задача' : h.part === 'reward' ? 'награда' : 'значок'} · <span class="mono">{h.item}</span></small></span>
                  </button>
                  {#if !ro && h.item}
                    <button class="btn sm fx" onclick={() => (replaceHit = h)}>Заменить предмет…</button>
                    <button class="btn sm ghost fx" title="Не показывать это замечание до перезагрузки книги" onclick={() => (skipped = [...skipped, `${h.quest}|${h.item}`])}>Пропустить</button>
                  {/if}
                </li>
              {/each}
              {#if rows.length > 60}<li class="muted small">и ещё {rows.length - 60}</li>{/if}
            </ul>
          {:else if open && rows.length}
            <ul class="hits">
              {#each rows.slice(0, 60) as h (h.quest)}
                {@const q = questOf(h)}
                {@const c = book?.chapters.find((x) => x.id === h.chapter)}
                <li>
                  <button class="hit fx" onclick={() => goHit(h)} title="Открыть квест на холсте">
                    <ItemIcon {slug} id={q?.icon?.id ?? q?.tasks.find((t) => t.item)?.item?.id ?? ''} size={22} />
                    <span class="hq"><b>{q ? questName(q, allNames) : h.quest}</b><small>{c ? chapterName(c) : ''}</small></span>
                  </button>
                </li>
              {/each}
              {#if rows.length > 60}<li class="muted small">и ещё {rows.length - 60}</li>{/if}
            </ul>
          {/if}
        {:else}
          <p class="muted">Всё хорошо: циклов нет, все предметы из модов сборки, у квестов есть награды.</p>
        {/each}
      </div>
    </div>
  </div>
{/if}

{#if replaceHit && book}
  {@const h = replaceHit}
  <ItemPicker {slug} {reg} mods={res?.mods ?? []} title="Заменить предмет" withCount={false} initial={{ id: h.item, count: 1 }} picture={null} onclose={() => (replaceHit = null)} onpick={(it) => replaceItem(h, it)} />
{/if}

{#if confirmUndo}
  <div class="scrim" use:toBody onpointerdown={(e) => e.target === e.currentTarget && (confirmUndo = false)} role="presentation">
    <div class="dlg small panel" role="alertdialog" aria-modal="true" aria-labelledby="un-h">
      <h3 id="un-h" class="disp">Вернуть как было?</h3>
      <p class="muted">Все файлы книги и достижений, которые Студия поменяла{res?.undoAt ? ` с ${new Date(res.undoAt).toLocaleTimeString('ru-RU', { hour: '2-digit', minute: '2-digit' })}` : ''}, вернутся к прежнему виду. Несохранённые правки пропадут. Полный снимок сборки остаётся в «Машине времени».</p>
      <div class="row2"><span class="grow"></span><button class="btn ghost fx" onclick={() => (confirmUndo = false)}>Отмена</button><button class="btn primary fx" onclick={undo}>Откатить</button></div>
    </div>
  </div>
{/if}

{#if aiOpen && res && book}
  <AiDialog
    {slug}
    mods={res.mods}
    pack={{ name: pack.name ?? slug, minecraft: res.minecraft || pack.minecraft || '', loader: res.loader || '' }}
    caps={textCaps}
    theme={textThemeOf(slug) ?? ''}
    onclose={() => (aiOpen = false)}
    onresult={acceptAi}
  />
{/if}
{#if draftOpen && res}
  <DraftDialog {slug} mods={res.mods} lang={book?.lang ?? 'ru_ru'} onclose={() => (draftOpen = false)} onaccept={acceptDraft} />
{/if}

{#if iconPick && chapter && book}
  <ItemPicker {slug} {reg} mods={res?.mods ?? []} title="Иконка главы" withCount={false} initial={chapter.icon} picture={canPicture ? chapterName(chapter) : null} onclose={() => (iconPick = false)} onpick={(it) => ((iconPick = false), (book!.chapters[chIndex].icon = it.texture ? it : { id: it.id, count: 1 }))} />
{/if}

<style>
  .qs {
    display: flex;
    flex-direction: column;
    height: max(520px, calc(100vh - 300px));
    padding: 0;
    overflow: hidden;
  }
  .head {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 14px;
    border-bottom: 1px solid var(--line);
    flex-wrap: wrap;
    container-type: inline-size;
  }
  /* шапка в одну строку: на узкой панели «Машина времени» — только значок, ещё уже — без тега формата */
  @container (max-width: 1180px) {
    .mt {
      display: none;
    }
  }
  @container (max-width: 1000px) {
    .fmt {
      display: none;
    }
  }
  h3 {
    margin: 0;
    font-size: 15px;
  }
  .grow {
    flex: 1;
  }
  /* переключатели: подложка и обводка видны на тёмной панели; выбранное — мягкий акцент темы и полоска снизу */
  .seg {
    display: flex;
    gap: 3px;
    padding: 3px;
    border-radius: 11px;
    background: var(--fill);
    box-shadow: inset 0 0 0 1px var(--line-2);
  }
  .seg button {
    height: 28px;
    padding: 0 12px;
    border: 0;
    border-radius: 8px;
    background: none;
    color: var(--ink-2);
    font-weight: 650;
    font-size: 12.5px;
    cursor: pointer;
    transition:
      background 0.15s,
      color 0.15s;
  }
  .seg button:hover:not(.on) {
    background: var(--fill);
    color: var(--ink);
  }
  .seg button.on {
    background: var(--ac-soft);
    color: var(--ink);
    box-shadow: inset 0 -2px 0 var(--ac);
  }
  .seg button:focus-visible {
    outline: 2px solid var(--ac-line);
    outline-offset: 1px;
  }
  .lang {
    width: auto;
    height: 28px;
    font-size: 12px;
  }
  .chk {
    border: 0;
    cursor: pointer;
  }
  .note {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 14px;
    font-size: 13px;
    border-bottom: 1px solid var(--line);
  }
  .note.err {
    color: #ff9b9b;
    background: rgba(52, 14, 14, 0.5);
  }
  .note.warn {
    color: var(--warn);
    background: rgba(48, 38, 8, 0.4);
  }
  details.note {
    display: block;
    color: var(--ink-3);
  }
  details.note summary {
    display: flex;
    align-items: center;
    gap: 10px;
    cursor: pointer;
    list-style: none;
  }
  details.note summary::-webkit-details-marker {
    display: none;
  }
  details.note ul {
    margin: 6px 0 2px 26px;
    padding: 0;
    display: grid;
    gap: 3px;
  }
  .center {
    flex: 1;
    display: grid;
    place-content: center;
    justify-items: center;
    gap: 10px;
    text-align: center;
    padding: 40px;
    max-width: 560px;
    margin: auto;
  }
  .cols {
    display: grid;
    grid-template-columns: 232px minmax(0, 1fr) 300px;
    flex: 1;
    min-height: 0;
  }
  .fill {
    flex: 1;
    min-height: 0;
    display: grid;
  }
  .cols {
    position: relative;
  }
  .cols.wide {
    grid-template-columns: 232px minmax(0, 1fr) var(--side-w, 360px);
  }
  .chap {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 10px 10px 12px;
    border-right: 1px solid var(--line);
    overflow: auto;
  }
  .grp {
    margin: 10px 8px 4px;
  }
  .ch {
    display: flex;
    align-items: center;
    gap: 9px;
    min-height: 36px;
    padding: 0 10px;
    border: 0;
    border-radius: 10px;
    background: none;
    color: var(--ink-2);
    font-weight: 650;
    font-size: 13px;
    cursor: pointer;
    text-align: left;
  }
  .ch:hover {
    background: var(--fill-2);
  }
  .ch.on {
    background: rgba(255, 196, 77, 0.12);
    color: var(--ink);
  }
  .ch .nm {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .ch em {
    font-style: normal;
    font-size: 11.5px;
    color: var(--ink-4);
  }
  .ico {
    width: 22px;
    display: grid;
    place-items: center;
    flex: none;
  }
  .acts {
    margin-top: auto;
    padding-top: 12px;
    display: grid;
    gap: 6px;
  }
  .gold {
    background: rgba(255, 196, 77, 0.14);
    color: #ffc44d;
  }
  .side {
    position: relative;
    border-left: 1px solid var(--line);
    min-width: 0;
    min-height: 0;
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    overflow: hidden;
  }
  .side.sheet {
    position: absolute;
    top: 0;
    right: 0;
    bottom: 0;
    width: min(920px, calc(100% - 232px - 24px));
    z-index: 6;
    background: var(--bg-2);
    box-shadow: -24px 0 48px rgba(0, 0, 0, 0.5);
  }
  .grip {
    padding: 0;
    border: 0;
    background: none;
    position: absolute;
    top: 0;
    bottom: 0;
    left: -4px;
    width: 8px;
    z-index: 3;
    cursor: col-resize;
    touch-action: none;
  }
  .grip:hover,
  .grip:focus-visible {
    outline: none;
    background: linear-gradient(90deg, transparent 3px, var(--ac-line) 3px, var(--ac-line) 5px, transparent 5px);
  }
  .sheet .grip {
    display: none;
  }
  .side:has(.stools) {
    grid-template-rows: auto minmax(0, 1fr);
  }
  .stools {
    display: flex;
    justify-content: flex-end;
    padding: 4px 8px;
    border-bottom: 1px solid var(--line);
  }
  .stools :global(.btn) {
    height: 26px;
    font-size: 12px;
  }
  .chform {
    overflow: auto;
  }
  .chform .hd {
    display: flex;
    gap: 12px;
    align-items: center;
    padding: 14px 16px;
    border-bottom: 1px solid var(--line);
  }
  .big {
    width: 46px;
    height: 46px;
    border-radius: 13px;
    border: 0;
    background: #1a1c24;
    display: grid;
    place-items: center;
    cursor: pointer;
  }
  .sub {
    font-size: 12px;
    color: var(--ink-3);
  }
  section {
    display: grid;
    gap: 6px;
    padding: 12px 16px;
    border-bottom: 1px solid var(--line);
  }
  .stat {
    display: flex;
    gap: 14px;
    font-size: 12.5px;
    color: var(--ink-3);
  }
  .stat b {
    color: var(--ink);
  }
  .pad {
    padding: 12px 16px;
  }
  .input.sm {
    height: 28px;
  }
  .scrim {
    position: fixed;
    inset: 0;
    z-index: 60;
    background: rgba(3, 4, 6, 0.72);
    backdrop-filter: blur(6px);
    display: grid;
    place-items: center;
  }
  .dlg {
    width: min(900px, calc(100vw - 48px));
    max-height: calc(100vh - 100px);
    display: grid;
    grid-template-rows: auto minmax(0, 1fr);
    gap: 14px;
    padding: 18px 20px;
  }
  .dlg.small {
    width: min(480px, calc(100vw - 48px));
    grid-template-rows: auto;
    gap: 10px;
  }
  .dlg header,
  .row2 {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .dlg h3 {
    font-size: 18px;
  }
  .list {
    display: grid;
    gap: 8px;
    overflow: auto;
    align-content: start;
  }
  .iss {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 12px 14px;
    border-radius: 14px;
    background: var(--fill-2);
  }
  .mk {
    width: 28px;
    height: 28px;
    border-radius: 9px;
    display: grid;
    place-items: center;
    flex: none;
  }
  .iss.error .mk {
    background: rgba(255, 107, 107, 0.16);
    color: #ff9b9b;
  }
  .iss.warn .mk {
    background: rgba(255, 196, 77, 0.14);
    color: var(--warn);
  }
  .txt {
    flex: 1;
    font-size: 13px;
    line-height: 1.4;
  }
  .iss.info {
    color: var(--ink-3);
  }
  .iss.info .mk {
    background: var(--fill);
    color: var(--ink-3);
  }
  .hits {
    list-style: none;
    margin: -2px 0 4px 40px;
    padding: 0;
    display: grid;
    gap: 4px;
  }
  .hits li {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
  }
  .hit {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 6px 10px;
    border-radius: 10px;
    background: var(--fill);
    text-align: left;
  }
  .hit:hover {
    background: var(--fill-2);
  }
  .hq {
    display: grid;
    min-width: 0;
  }
  .hq b,
  .hq small {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .hq small {
    color: var(--ink-3);
    font-size: 11.5px;
  }
  .btns {
    display: flex;
    gap: 6px;
    flex: none;
  }
  .aid {
    font-size: 10px;
    font-weight: 750;
    letter-spacing: 0.04em;
    padding: 1px 5px;
    border-radius: 6px;
    color: #17130a;
    background: var(--gold, #e8b64c);
  }
  .aibar {
    display: grid;
    grid-template-columns: 1fr auto;
    gap: 6px;
    margin: 2px 4px 8px 30px;
    padding: 8px;
    border-radius: 11px;
    background: var(--fill-2);
  }
  .aibar .small {
    grid-column: 1 / -1;
    color: var(--ink-3);
  }
  .allai {
    margin: 6px 4px;
  }
</style>
