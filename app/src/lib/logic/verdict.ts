// Вердикт совместимости сборки: «Готова к запуску» / «Может не запуститься» / «Не запустится».
// Источник — отчёт ядра о содержимом (content_check, позже content_verify). Тексты — человеческим
// языком: какой мод, что ему нужно, что сделать.
import type { ContentIssues, ContentItem, Issue, Severity, Verdict } from '../bridge/types';

export const VERDICT_LABEL: Record<Verdict['level'], string> = {
  ok: 'Готова к запуску',
  warning: 'Может не запуститься',
  fatal: 'Не запустится',
};

export const VERDICT_HINT: Record<Verdict['level'], string> = {
  ok: 'Все моды на месте, конфликтов нет.',
  warning: 'Скорее всего запустится, но есть сомнительные моды. Если игра упадёт — начни с них или нажми «Исправить с VORDA AI».',
  fatal: 'В таком виде Minecraft не стартует. Ниже — что именно мешает и как это исправить.',
};

const RANK: Record<Severity, number> = { fatal: 0, warning: 1, info: 2 };

export function levelOf(issues: Pick<Issue, 'severity'>[]): Verdict['level'] {
  if (issues.some((i) => i.severity === 'fatal')) return 'fatal';
  if (issues.some((i) => i.severity === 'warning')) return 'warning';
  return 'ok';
}

/** Сначала то, что не даёт запуститься. */
/** Сравнение имён файлов «по версии»: группы цифр — числами, остальное — как строки. */
export function byVersion(a: string, b: string): number {
  const ta = a.toLowerCase().split(/(\d+)/);
  const tb = b.toLowerCase().split(/(\d+)/);
  for (let i = 0; i < Math.max(ta.length, tb.length); i++) {
    const x = ta[i] ?? '';
    const y = tb[i] ?? '';
    if (x === y) continue;
    const nx = /^\d+$/.test(x) ? Number(x) : NaN;
    const ny = /^\d+$/.test(y) ? Number(y) : NaN;
    if (!Number.isNaN(nx) && !Number.isNaN(ny)) return nx - ny;
    return x < y ? -1 : 1;
  }
  return 0;
}

export function sortIssues<T extends Pick<Issue, 'severity'>>(issues: T[]): T[] {
  return issues.slice().sort((a, b) => RANK[a.severity] - RANK[b.severity]);
}

const list = (a: string[]) => (a.length <= 2 ? a.join(' и ') : `${a.slice(0, -1).join(', ')} и ${a[a.length - 1]}`);

/** Имя мода и его файл по modId/имени/файлу — чтобы в тексте было «JEI», а не «jei-1.20.1-15.2.jar». */
function lookup(items: ContentItem[], key: string) {
  const k = key.toLowerCase();
  return items.find((i) => i.modId?.toLowerCase() === k || i.id.toLowerCase() === k || i.name.toLowerCase() === k || i.file.toLowerCase() === k) ?? null;
}

export function verdictFromReport(r: ContentIssues, items: ContentItem[] = [], now = Date.now()): Verdict {
  const issues: Issue[] = [];
  const name = (k: string) => lookup(items, k)?.name ?? k;

  for (const m of r.missing) {
    const who = m.requiredBy.map(name);
    issues.push({
      id: `missing:${m.modId}`,
      severity: 'fatal',
      kind: 'missing',
      title: `Не хватает мода ${m.modId}`,
      detail: `${list(who)} ${who.length > 1 ? 'не запустятся' : 'не запустится'} без него. Поставь ${m.modId} — лаунчер подберёт версию под эту сборку — или выключи ${list(who)}.`,
      mods: [m.modId, ...who],
      fix: { kind: 'install_mod', label: `Поставить ${m.modId}`, modId: m.modId },
    });
  }
  for (const c of r.conflicts) {
    const b = lookup(items, c.b);
    // Ядро 1.3: мягкий конфликт Fabric (conflicts) — warning, жёсткий (breaks) — fatal
    const soft = c.severity === 'warning';
    issues.push({
      id: `conflict:${c.a}:${c.b}`,
      severity: soft ? 'warning' : 'fatal',
      kind: 'conflict',
      title: soft ? `${name(c.a)} и ${name(c.b)} могут конфликтовать` : `${name(c.a)} и ${name(c.b)} несовместимы`,
      detail: `${c.reason ? c.reason.replace(/\.?$/, '. ') : ''}${soft ? 'Игра запустится, но вместе они могут работать со сбоями. Если что-то сломается — выключи один.' : 'С обоими игра падает при загрузке. Оставь что-то одно.'}`,
      mods: [name(c.a), name(c.b)],
      fix: b ? { kind: 'disable_mod', label: `Выключить ${b.name}`, file: b.file } : null,
    });
  }
  for (const d of r.duplicates) {
    // убрать всё, кроме новейшей версии: числа в имени сравниваются как числа (19.21 новее 19.5, аудит 27.11)
    const extra = [...d.files].sort(byVersion).slice(0, -1);
    issues.push({
      id: `duplicate:${d.modId}`,
      severity: 'warning',
      kind: 'duplicate',
      title: `${name(d.modId)} стоит ${d.files.length} раза`,
      detail: `Файлы: ${d.files.join(', ')}. Две версии одного мода дают случайные вылеты — оставь новую.`,
      mods: [name(d.modId)],
      fix: extra[0] ? { kind: 'remove_file', label: `Убрать ${extra[0]}`, file: extra[0] } : null,
    });
  }
  for (const w of r.wrongLoader ?? []) {
    issues.push({
      id: `loader:${w.file}`,
      severity: 'fatal',
      kind: 'wrong_loader',
      title: `${w.name} — мод для ${w.loader}`,
      detail: `Эта сборка на другом загрузчике, и ${w.name} в ней не запустится. Убери файл или найди версию мода под загрузчик сборки.`,
      mods: [w.name],
      fix: { kind: 'remove_file', label: `Убрать ${w.file}`, file: w.file },
    });
  }
  const sorted = sortIssues(issues);
  return { level: levelOf(sorted), issues: sorted, checkedAt: now };
}

/* ---------- Проблемы от ядра (BRIDGE 1.3 §9: content_verify, InstallDone.verify, vorda:game issues) ---------- */
export type CoreIssueKind =
  | 'missing-dependency'
  | 'dependency-version'
  | 'wrong-minecraft'
  | 'wrong-loader'
  | 'loader-version'
  | 'java-version'
  | 'breaks'
  | 'conflict'
  | 'duplicate'
  | 'unknown-version'
  | 'forge-on-neoforge'
  | 'no-metadata';
export interface CoreIssue {
  severity: Severity;
  kind: CoreIssueKind;
  mods: string[];
  detail: string;
}

const KIND: Record<CoreIssueKind, Issue['kind']> = {
  'missing-dependency': 'missing',
  'dependency-version': 'missing',
  'wrong-minecraft': 'wrong_loader',
  'wrong-loader': 'wrong_loader',
  'loader-version': 'loader',
  'java-version': 'other',
  breaks: 'conflict',
  conflict: 'conflict',
  duplicate: 'duplicate',
  'unknown-version': 'other',
  'forge-on-neoforge': 'other',
  'no-metadata': 'other',
};

/** Короткий заголовок проблемы: подробности («что сделать») ядро пишет в detail. */
export function coreIssueTitle(i: Pick<CoreIssue, 'kind' | 'mods'>): string {
  const [a, b] = i.mods;
  const m = a ?? 'мод';
  switch (i.kind) {
    case 'missing-dependency':
      return `Не хватает мода ${m}`;
    case 'dependency-version':
      return `Не та версия ${m}`;
    case 'wrong-minecraft':
      return `${m} — для другой версии Minecraft`;
    case 'wrong-loader':
      return `${m} — для другого загрузчика`;
    case 'loader-version':
      return `Нужна другая версия загрузчика${a ? ` для ${m}` : ''}`;
    case 'java-version':
      return `Нужна другая Java${a ? ` для ${m}` : ''}`;
    case 'breaks':
      return b ? `${m} и ${b} несовместимы` : `${m} несовместим со сборкой`;
    case 'conflict':
      return b ? `${m} и ${b} могут конфликтовать` : `${m} может конфликтовать`;
    case 'duplicate':
      return `${m} стоит дважды`;
    case 'unknown-version':
      return `Не удалось проверить версию ${m}`;
    case 'forge-on-neoforge':
      return `${m} — мод Forge в NeoForge`;
    case 'no-metadata':
      return `${m} без описания мода`;
  }
}

/** Действие одной кнопкой там, где оно однозначно: недостающий мод — поставить, версия загрузчика — в настройки. */
function coreFix(i: CoreIssue): Issue['fix'] {
  if (i.kind === 'missing-dependency' && i.mods[0]) return { kind: 'install_mod', label: `Поставить ${i.mods[0]}`, modId: i.mods[0] };
  if (i.kind === 'loader-version') return { kind: 'loader_settings', label: 'Сменить версию загрузчика' };
  return null;
}

export function fromCoreIssue(i: CoreIssue, k = 0): Issue {
  return { id: `${i.kind}:${i.mods.join('+') || k}`, severity: i.severity, kind: KIND[i.kind] ?? 'other', title: coreIssueTitle(i), detail: i.detail, mods: i.mods, fix: coreFix(i) };
}

export function verdictFromCore(r: { issues: CoreIssue[]; verdict?: Verdict['level'] }, now = Date.now()): Verdict {
  const issues = sortIssues(r.issues.map(fromCoreIssue));
  return { level: r.verdict ?? levelOf(issues), issues, checkedAt: now };
}

/**
 * L10 (22.11): «Может не запуститься» — только по реальным данным. fatal ядро говорит уверенно —
 * показываем всегда; warning — «сомнительно» по метаданным, игроку его показываем, только если
 * эта сборка уже вылетала. Ни разу не запускали или запускали без вылета — «Готова к запуску»,
 * а сами замечания остаются в списке (VerdictPanel) для любопытных.
 */
export function shownLevel(level: Verdict['level'] | null | undefined, crashed = false): Verdict['level'] | null {
  if (!level) return null;
  return level === 'warning' && !crashed ? 'ok' : level;
}

/** Подсказка для warning, который мы не показываем как угрозу: замечания есть, но вылетов не было. */
export const QUIET_WARNING_HINT = 'Проверка нашла мелочи, которые обычно не мешают. Если игра вылетит — подскажем, с чего начать.';

/** Можно ли нажимать «Играть» без оговорок. */
export function canPlay(v: Verdict | null | undefined): boolean {
  return !v || v.level !== 'fatal';
}
