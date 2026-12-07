// Студия: translate — мок для браузерного превью (скриншоты владельцу): сборка на NeoForge 1.21.1 с модами, квестами и
// книгой; перевод идёт по таймеру (сначала общий кэш, потом VORDA AI), правки и «В сборку»/«Откат» живут в памяти.
import { codesProblem } from './logic';
import type { ApplyReport, Counts, Edit, Origin, Quota, Report, Row, RowFilter, RowPage, RowQuery, RunOptions, RunStatus, SourceRow, Summary } from './types';

interface Line {
  id: string;
  source: string;
  kind: Row['kind'];
  key: string;
  en: string;
  ru: string | null;
  origin: Origin;
  ok: boolean;
  /** что даст «перевод»: из кэша VORDA или от VORDA AI */
  later: { ru: string; via: 'cache' | 'ai' } | null;
}

const SAMPLE: [string, string, string, string][] = [
  // [ключ, english, русский, откуда возьмётся]
  ['block.ars_nouveau.mana_infuser', 'Mana Infuser', 'Наполнитель маны', 'ai'],
  ['ars_nouveau.spell.mana_cost', 'Requires %s mana to cast', 'Нужно %s маны для заклинания', 'ai'],
  ['block.ars_nouveau.archwood_log', '§6Archwood§r Log', 'Бревно §6Archwood§r', 'cache'],
  ['ars_nouveau.glyph_desc.summon', 'Summons a {0} for {1} seconds.', 'Призывает {0} на {1} с.', 'ai'],
  ['block.ars_nouveau.source_jar', 'Source Jar', 'Сосуд источника', 'cache'],
  ['block.ars_nouveau.imbuement_chamber', 'Imbuement Chamber', 'Камера насыщения', 'ai'],
  ['item.ars_nouveau.drygmy_charm', 'Drygmy Charm', 'Амулет дригми', 'ai'],
  ['block.mekanism.electrolytic_separator', 'Electrolytic Separator', 'Электролитический сепаратор', 'cache'],
  ['block.mekanism.pressurized_reaction_chamber', 'Pressurized Reaction Chamber', 'Камера реакций под давлением', 'ai'],
  ['gui.mekanism.redstone_mode', 'Redstone mode: %s', 'Режим редстоуна: %s', 'cache'],
  ['item.mekanism.dust_quartz', 'Nether Quartz Dust', 'Пыль кварца Незера', 'ai'],
  ['tooltip.mekanism.energy', 'Energy: %1$s / %2$s', 'Энергия: %1$s / %2$s', 'cache'],
];

function seed(): Line[] {
  const out: Line[] = [];
  const src = (k: string) => (k.includes('mekanism') ? 'mod:Mekanism-1.21.1-10.7.7.jar' : 'mod:ars_nouveau-1.21.1-5.3.jar');
  for (const [key, en, ru, via] of SAMPLE) out.push({ id: `${src(key)}\u001f${key}`, source: src(key), kind: 'lang', key, en, ru: null, origin: 'none', ok: false, later: { ru, via: via as 'cache' | 'ai' } });
  out.push({ id: 'mod:ars_nouveau-1.21.1-5.3.jar\u001fitem.ars_nouveau.iron', key: 'item.ars_nouveau.iron', source: 'mod:ars_nouveau-1.21.1-5.3.jar', kind: 'lang', en: 'Iron Ingot', ru: 'Железный слиток', origin: 'game', ok: true, later: null });
  out.push({ id: 'mod:Mekanism-1.21.1-10.7.7.jar\u001fblock.mekanism.osmium_ore', key: 'block.mekanism.osmium_ore', source: 'mod:Mekanism-1.21.1-10.7.7.jar', kind: 'lang', en: 'Osmium Ore', ru: 'Осмиевая руда', origin: 'mod', ok: false, later: null });
  const quests: [string, string, string][] = [
    ['chapter.4A2B.title', 'Getting Started', 'С чего начать'],
    ['quest.1C3D.title', 'Your first &aMechanical Press', 'Твой первый &aмеханический пресс'],
    ['quest.1C3D.quest_desc', 'Craft a press and place it above a depot.\nPower it with a water wheel.', 'Скрафти пресс и поставь его над депо.\nЗапусти от водяного колеса.'],
  ];
  for (const [key, en, ru] of quests) out.push({ id: `quests\u001f${key}`, source: 'quests', kind: 'quest', key, en, ru: null, origin: 'none', ok: false, later: { ru, via: 'ai' } });
  out.push({
    id: 'book:ars_nouveau/worn_notebook\u001fars_nouveau/worn_notebook/entries/getting_started/mana.json#pages.0.text',
    source: 'book:ars_nouveau/worn_notebook', kind: 'book', key: 'ars_nouveau/worn_notebook/entries/getting_started/mana.json#pages.0.text',
    en: 'Mana is the $(item)lifeblood$() of every spell.$(br2)Rest to regain it.', ru: null, origin: 'none', ok: false,
    later: { ru: 'Мана — $(item)кровь$() любого заклинания.$(br2)Отдохни, чтобы восстановить её.', via: 'ai' },
  });
  return out;
}

/** Прочие моды — только числа в сводке. */
const BULK: { id: string; title: string; version: string; total: number; own: number; cache: number; none: number; ai?: number }[] = [
  { id: 'mod:create-1.21.1-6.0.4.jar', title: 'Create', version: '6.0.4', total: 2914, own: 2914, cache: 0, none: 0 },
  { id: 'mod:create_new_age-1.1.2.jar', title: 'Create: New Age', version: '1.1.2', total: 318, own: 0, cache: 293, none: 25 },
  { id: 'mod:sophisticatedbackpacks-3.21.jar', title: 'Sophisticated Backpacks', version: '3.21', total: 611, own: 611, cache: 0, none: 0 },
  { id: 'mod:createenchantmentindustry-2.1.jar', title: 'Create: Enchantment Industry', version: '2.1', total: 402, own: 0, cache: 40, none: 362 },
  { id: 'mod:farmersdelight-1.21.1-1.2.6.jar', title: "Farmer's Delight", version: '1.2.6', total: 905, own: 905, cache: 0, none: 0 },
];

export function createMock() {
  let all = seed();
  const bulk = BULK.map((b) => ({ ai: 0, ...b }));
  let applied: Report['applied'] = null;
  let status: RunStatus = { running: false, phase: '', done: 0, total: 0, cache: 0, ai: 0, failed: 0, stopped: null, error: null, remaining: 400000, finishedAt: null };
  let timer: ReturnType<typeof setInterval> | null = null;
  const quota: Quota = { enabled: true, signedIn: true, plus: false, daily: 400000, used: 0, remaining: 400000, resetsAt: new Date(Date.now() + 8 * 3600e3).toISOString(), price: { free: true, text: 'Бесплатно' }, plusDaily: 0 };

  const empty = (): Counts => ({ total: 0, mod: 0, pack: 0, game: 0, same: 0, cache: 0, ai: 0, manual: 0, none: 0, reviewed: 0, problems: 0 });
  const problem = (l: Line) => (l.ru ? codesProblem(l.en, l.ru, l.kind) : null);
  const add = (c: Counts, l: Line) => {
    c.total++;
    c[l.origin]++;
    if (l.ok) c.reviewed++;
    if (problem(l)) c.problems++;
  };
  const titles: Record<string, string> = {
    'mod:ars_nouveau-1.21.1-5.3.jar': 'Ars Nouveau',
    'mod:Mekanism-1.21.1-10.7.7.jar': 'Mekanism',
    quests: 'Квесты сборки',
    'book:ars_nouveau/worn_notebook': 'Книга Ars Nouveau · worn_notebook',
  };
  // В «Ars Nouveau» и «Mekanism» много строк — показываем их числами сверх примеров.
  const extra: Record<string, { own: number; none: number; cache: number; ai: number }> = {
    'mod:ars_nouveau-1.21.1-5.3.jar': { own: 1040, none: 1120, cache: 512, ai: 0 },
    'mod:Mekanism-1.21.1-10.7.7.jar': { own: 2900, none: 1180, cache: 12, ai: 0 },
  };

  function report(): Report {
    const rows: SourceRow[] = [];
    const total = empty();
    for (const id of Object.keys(titles)) {
      const c = empty();
      for (const l of all.filter((x) => x.source === id)) add(c, l);
      const x = extra[id];
      if (x) {
        c.total += x.own + x.none + x.cache + x.ai;
        c.ai += x.ai;
        c.mod += x.own;
        c.cache += x.cache;
        c.none += x.none;
      }
      rows.push({ id, title: titles[id], kind: id === 'quests' ? 'quest' : id.startsWith('book:') ? 'book' : 'lang', version: id.startsWith('mod:') ? (id.match(/-(\d[\d.]*)\.jar$/)?.[1] ?? null) : null, counts: c, note: id === 'quests' ? null : null });
    }
    for (const b of bulk) {
      const c = { ...empty(), total: b.total, mod: b.own, cache: b.cache, none: b.none, ai: b.ai };
      rows.push({ id: b.id, title: b.title, kind: 'lang', version: b.version, counts: c, note: null });
    }
    for (const r of rows) for (const k of Object.keys(total) as (keyof Counts)[]) total[k] += r.counts[k];
    rows.sort((a, b) => b.counts.none - a.counts.none || a.title.localeCompare(b.title));
    const none = total.none;
    return {
      minecraft: '1.21.1',
      counts: total,
      sources: rows,
      quests: 'lang',
      books: 1,
      dataBooks: 0,
      scriptLines: 14,
      gameTerms: 1214,
      estimate: { lines: none, unique: Math.round(none * 0.86), chars: none * 31, minutes: Math.max(1, Math.ceil(((none * 0.86) / 120) * 28 / 3 / 60)) },
      applied,
    };
  }

  function matches(f: RowFilter, l: Line) {
    switch (f) {
      case 'none':
        return l.origin === 'none';
      case 'ai':
        return l.origin === 'ai' || l.origin === 'cache';
      case 'manual':
        return l.origin === 'manual';
      case 'unreviewed':
        return !l.ok && l.origin !== 'none' && l.origin !== 'same';
      case 'problems':
        return !!problem(l);
      default:
        return true;
    }
  }

  function finishRun() {
    if (timer) clearInterval(timer);
    timer = null;
    status = { ...status, running: false, phase: 'done', finishedAt: new Date().toISOString() };
  }

  return {
    async scan(_slug: string): Promise<Report> {
      return report();
    },
    async summary(_slug: string): Promise<Summary> {
      const r = report();
      return { total: r.counts.total, english: r.counts.none, percentEnglish: Math.round((r.counts.none / r.counts.total) * 100), applied: !!r.applied, minutes: r.estimate.minutes };
    },
    async rows(_slug: string, q: RowQuery): Promise<RowPage> {
      const needle = q.search.trim().toLowerCase();
      const list = all.filter((l) => (!q.source || l.source === q.source) && (!needle || l.en.toLowerCase().includes(needle) || l.key.toLowerCase().includes(needle) || (l.ru ?? '').toLowerCase().includes(needle)));
      const filters = { all: 0, none: 0, ai: 0, manual: 0, unreviewed: 0, problems: 0 } as Record<RowFilter, number>;
      for (const l of list) for (const f of Object.keys(filters) as RowFilter[]) if (matches(f, l)) filters[f]++;
      const hit = list.filter((l) => matches(q.filter, l));
      return {
        total: hit.length,
        filters,
        rows: hit.slice(q.offset, q.offset + q.limit).map((l) => ({ id: l.id, source: l.source, kind: l.kind, key: l.key, en: l.en, ru: l.ru, origin: l.origin, ok: l.ok, problem: problem(l) })),
      };
    },
    async edit(_slug: string, edits: Edit[]): Promise<number> {
      let n = 0;
      for (const e of edits) {
        const l = all.find((x) => x.id === e.id);
        if (!l) continue;
        if (e.ru === '') {
          l.ru = l.origin === 'manual' ? null : l.ru;
          l.origin = l.ru ? l.origin : 'none';
          l.ok = false;
        } else if (e.ru != null) {
          l.ru = e.ru;
          l.origin = 'manual';
          l.ok = !!e.ok;
        } else {
          l.ok = e.ok ?? true;
        }
        n++;
      }
      return n;
    },
    async run(_slug: string, o: RunOptions): Promise<void> {
      if (status.running) throw new Error('Перевод этой сборки уже идёт.');
      const todo = all.filter((l) => l.later && (o.ids?.length ? o.ids.includes(l.id) : l.origin === 'none'));
      const bulkTodo = o.ids?.length ? 0 : bulk.reduce((s, b) => s + b.none, 0) + Object.values(extra).reduce((s, x) => s + x.none, 0);
      status = { running: true, phase: 'lookup', done: 0, total: todo.length + bulkTodo, cache: 0, ai: 0, failed: 0, stopped: null, error: null, remaining: quota.remaining, finishedAt: null };
      let step = 0;
      timer = setInterval(() => {
        step++;
        if (step === 1) {
          // кэш: часть сразу
          for (const l of todo.filter((x) => x.later?.via === 'cache')) Object.assign(l, { ru: l.later!.ru, origin: 'cache', ok: false });
          const fromBulk = Math.round(bulkTodo * 0.42);
          status = { ...status, cache: todo.filter((x) => x.later?.via === 'cache').length + fromBulk, done: todo.filter((x) => x.later?.via === 'cache').length + fromBulk };
          for (const b of bulk) {
            const k = Math.round(b.none * 0.42);
            b.cache += k;
            b.none -= k;
          }
          for (const x of Object.values(extra)) {
            const k = Math.round(x.none * 0.42);
            x.cache += k;
            x.none -= k;
          }
          if (!o.ai) return finishRun();
          status = { ...status, phase: 'ai' };
          return;
        }
        const left = status.total - status.done;
        const chunk = Math.min(left, Math.max(1, Math.round(status.total / 9)));
        const failed = step === 4 ? 6 : 0;
        status = { ...status, done: status.done + chunk, ai: status.ai + chunk - failed, failed: status.failed + failed, remaining: Math.max(0, (status.remaining ?? 0) - chunk) };
        quota.used += chunk;
        quota.remaining = Math.max(0, quota.daily - quota.used);
        if (status.done >= status.total) {
          for (const l of todo.filter((x) => x.later?.via === 'ai' && x.origin === 'none')) Object.assign(l, { ru: l.later!.ru, origin: 'ai', ok: false });
          // всё, что осталось, перевёл VORDA AI; 6 строк не прошли проверку кодов — остались на английском
          for (const g of [...bulk, ...Object.values(extra)]) {
            g.ai += g.none;
            g.none = 0;
          }
          const cei = bulk.find((b) => b.id.startsWith('mod:createenchantmentindustry'));
          if (cei && status.failed) {
            cei.ai -= status.failed;
            cei.none += status.failed;
          }
          finishRun();
        }
      }, 650);
    },
    async status(_slug: string): Promise<RunStatus> {
      return status;
    },
    async cancel(_slug: string): Promise<boolean> {
      if (!status.running) return false;
      finishRun();
      status = { ...status, stopped: 'Остановлено. Уже переведённое сохранено.' };
      return true;
    },
    async apply(_slug: string): Promise<ApplyReport> {
      const n = all.filter((l) => ['cache', 'ai', 'manual', 'game'].includes(l.origin)).length + 18_430;
      applied = { at: new Date().toISOString(), snapshotId: `${Date.now()}-pack`, lines: n, changed: ['resourcepacks/vorda_studio_ru', 'config/ftbquests/quests/lang/ru_ru.snbt', 'options.txt'] };
      return { snapshotId: applied.snapshotId, lines: n, changed: applied.changed, pack: 'resourcepacks/vorda_studio_ru' };
    },
    async undo(_slug: string): Promise<string> {
      const id = applied?.snapshotId ?? '';
      applied = null;
      return id;
    },
    async quota(): Promise<Quota> {
      return { ...quota };
    },
    /** только для тестов мока */
    reset() {
      all = seed();
    },
  };
}
