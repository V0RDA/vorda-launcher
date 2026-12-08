// Адаптер к ядру по docs/BRIDGE.md v1.0. Интерфейс говорит на своих типах (types.ts),
// здесь они переводятся в команды и события ядра. Всё, чего в контракте нет, честно
// отклоняется русским текстом — интерфейс покажет его в тосте или пустом состоянии.
import { clampUiScale } from '../logic/uiScale';
import { catalogRef, parseSharedPack, shareItemRefs } from '../logic/sharedPack';
import { friendPacks as rememberedFriendPacks, pickFriendPack, rememberFriendPack, type PackIdentity } from '../logic/friendPack';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type { BridgeImpl } from './index';
import type * as T from './types';
import { shopTauri } from './shop-tauri';
import { asksOf, cardsOf, feedOf, friendItems, friendProfileOf, wallCommentOf, wallOf, invitesOf, lobbyOf, lobbyRoomOf, mineOf, presenceOf, activityLabel, reactionsOf } from './friends';
// 04.12: слушатели «Попросить приглашение» — их кормит опрос GET invites (подписка 'invite')
const askListeners = new Set<(a: T.InviteAsk) => void>();
const seenAsks = new Set<string>();
import { watchTauri } from './watch-tauri';
import { monetizeTauri } from './monetize-tauri';
import { quests2Tauri } from './quests2-tauri';
import { atelierTauri } from './atelier-tauri';
import { pulseTauri, pulseFromGame } from './pulse-tauri';
import { inviteLinksTauri } from './invite-links';
import { guideTauri } from './guide';
import { chatTauri } from './chat';
import { hostingTauri } from './hosting-tauri';
import { migrateTauri } from './migrate';
import { selftestTauri } from './selftest';
import { filmingTauri } from './filming';
import { companyTauri } from './company';
import { prefsFromCore, prefsToCore, type CorePrefs } from './prefs-map';
import { verdictFromCore, verdictFromReport, type CoreIssue } from '../logic/verdict';
import { msStart, type MsPending } from '../logic/gameAuth';
import { pickGenres, rankPicks, themesFromNote } from '../logic/aiPick';
import { plural } from '../logic/text';
import { genesisTauri } from './genesis';
import { rememberAvatar } from '../state/avatars.svelte';
/** Ссылка на загруженную аватарку из ответа сайта (только наш /api/avatars/<hash>.png) */
const avatarUrlOf = (x: Record<string, unknown>) => (typeof x.avatarUrl === 'string' && /^\/api\/avatars\/[0-9a-f]{32}\.png$/.test(x.avatarUrl) ? 'https://playvorda.ru' + x.avatarUrl : null);

/* ---------- Типы ядра (BRIDGE.md), только нужные поля ---------- */
type BLoader = 'vanilla' | 'fabric' | 'forge' | 'neoforge' | 'quilt';
type BFit = 'good' | 'ok' | 'bad';
interface BCard {
  id: string;
  name: string;
  phrase: string;
  cover: string;
  minecraft: string | null;
  versions: string[];
  loader: BLoader | null;
  modCount: number | null;
  ru: boolean;
  themes: string[];
  effect: T.Effect;
  fit: BFit;
  needRamMb: number;
  install: 'vorda' | 'curseforge' | 'modrinth' | 'none';
  installed: string | null;
  featured: boolean;
}
interface BPack extends BCard {
  description: string;
  author: string;
  image: string;
  gallery: string[];
  mods: string[];
  modsVerified: boolean;
  downloads: number | null;
}
interface BInstance {
  id: string;
  name: string;
  minecraft: string | null;
  loader: BLoader | null;
  catalogId: string | null;
  loaderVersion?: string | null;
  logo: string | null;
  lastPlayedAt: string | null;
  playtimeMin: number;
  modCount: number;
  effect: T.Effect;
  blocked: { name: string; fileName: string; website: string | null; folder: string }[];
  verify?: { verdict: T.Verdict['level']; fatal: number; warnings: number } | null;
  warning?: string | null;
}
interface BUser {
  id: string;
  nickname: string;
  avatar: string | null;
  email: string | null;
}
type BAuth =
  | { ok: true; user: BUser }
  | { pending: true; pendingId: string; email: string; resendIn: number }
  | { ok: true; resendIn: number }
  | { error: string; code: 'invalid' | 'rate-limit' | 'taken' | 'gone' | 'mail' | 'old-launcher' | 'network' | 'server'; retryAfter?: number; action?: 'resend' | 'login' | 'reset-password' };
interface BGameAccounts {
  accounts: { id: string; type: T.GameAccountKind; name: string; uuid: string; skin: string | null; slim?: boolean; cape?: string | null }[];
  selectedId: string | null;
  microsoftReady: boolean;
  elybyReady?: boolean;
  microsoftFlow?: 'device' | 'window';
  pending: null | MsPending;
  failure?: { code: T.GameAuthFailureCode; message: string } | null;
  stale?: string[];
}
interface BInstall {
  jobId: string;
  title: string;
  slug: string | null;
  catalogId: string | null;
  stage: string;
  done: number;
  total: number;
  bytesDone: number;
  bytesTotal: number;
  speedBps: number;
}
interface BGameEvent {
  slug: string;
  notice?: string | null;
  /** Волна 3: идентификатор запуска — ошибки показываем только своему запуску */
  launchId?: string;
  phase: string;
  reason?: string;
  issues?: CoreIssue[];
  done?: number;
  total?: number;
  /** L13: байты внутри этапа, если ядро их передаёт (Reporter знает их, GameEvent — пока нет) */
  bytes?: number;
  bytesTotal?: number;
  error?: string;
  crash?: { title: string };
  /** Пульс: при closed без краша — были лаги */
  pulse?: { lagSeconds: number; top: T.PulseModShare | null };
  since?: number;
}
type BFix = { type: 'set-memory'; mb: number } | { type: 'disable-mod'; file: string } | { type: 'install-dependency'; modId: string } | { type: 'reinstall-java' } | { type: 'repair' } | { type: 'open-logs' } | { type: 'tuning'; profile: 'weak' | 'auto' } | { type: 'reset-config'; path: string } | { type: 'disable-shaders' };
interface BCrash {
  slug: string;
  at: string;
  title: string;
  diagnoses: { title: string; explain: string; actions: BFix[] }[];
}

const call = <R>(cmd: string, args?: Record<string, unknown>) => invoke<R>(cmd, args);
/** Рецепт своей сборки для присутствия (30.11): считается долго (Modrinth) — держим 10 минут на сборку. */
const recipeCache = new Map<string, { at: number; recipe: Promise<Record<string, unknown> | null> }>();
function presenceRecipe(slug: string): Promise<Record<string, unknown> | null> {
  const hit = recipeCache.get(slug);
  if (hit && Date.now() - hit.at < 10 * 60_000) return hit.recipe;
  const recipe = call<Record<string, unknown> | null>('pack_invite_recipe', { slug }).catch(() => null);
  recipeCache.set(slug, { at: Date.now(), recipe });
  // 30.11: сбой (сеть до Modrinth и т. п.) не запоминаем на 10 минут — иначе друзья всё это время видят «нет сборки»
  void recipe.then((r) => r || recipeCache.delete(slug));
  return recipe;
}
/**
 * 30.11 (скрин владельца: «У тебя нет сборки друга «Minecraft 1.21.1 · Forge»…» — «сборка сама должна ставиться»): у хозяина
 * нет рецепта (старый лаунчер, сбой подсчёта) — но в «паспорте» сборки всегда есть версия Minecraft и загрузчик. Из них —
 * такая же сборка без модов: для «Minecraft 1.21.1 · Forge» это и есть сборка друга.
 */
/** «forge-52.1.20» → «52.1.20»: гостю тот же загрузчик, что у хозяина (без версии ядро берёт свежий) */
function loaderVersionOf(recipe: Record<string, unknown> | null | undefined): string | undefined {
  const l = typeof recipe?.loader === 'string' ? recipe.loader : '';
  const v = l.includes('-') ? l.slice(l.indexOf('-') + 1) : '';
  return /^[\w.+-]{1,60}$/.test(v) ? v : undefined;
}
/** Сборка с тем же загрузчиком, что у хозяина; такой версии загрузчика нет (или нет связи) — свежий */
async function createLike(name: string, minecraft: string, loader: BLoader, loaderVersion: string | undefined): Promise<BInstance> {
  if (loaderVersion && loader !== 'vanilla') {
    const exact = await call<BInstance>('library_create', { name, minecraft, loader, loaderVersion }).catch(() => null);
    if (exact) return exact;
  }
  return call<BInstance>('library_create', { name, minecraft, loader });
}
/** Хозяин без «паспорта» (совсем старый лаунчер): «minecraft-1.21.1-forge-2» → Minecraft 1.21.1, Forge */
export function identityFromSlug(slug: unknown): Record<string, unknown> | null {
  const m = typeof slug === 'string' ? /^minecraft-(\d+\.\d+(?:\.\d+)?)(?:-(forge|fabric|neoforge|quilt))?(?:-\d+)?$/.exec(slug) : null;
  return m ? { minecraft: m[1], loader: m[2] ?? 'vanilla' } : null;
}
export function recipeFromIdentity(identity: unknown): Record<string, unknown> | null {
  const id = identity && typeof identity === 'object' ? (identity as Record<string, unknown>) : null;
  const mc = typeof id?.minecraft === 'string' ? id.minecraft : '';
  if (!/^(?:1\.\d{1,2}|2\d\.\d{1,2})(?:\.\d{1,2})?$/.test(mc)) return null;
  const loader = typeof id?.loader === 'string' && /^(vanilla|(forge|fabric|neoforge|quilt)(-[\w.+-]{1,60})?)$/.test(id.loader) ? id.loader : 'vanilla';
  const name = (typeof id?.name === 'string' && id.name.trim()) || `Minecraft ${mc}`;
  return { name: name.slice(0, 80), minecraft: mc, loader, files: [] };
}
const api = <R>(method: 'GET' | 'POST' | 'PUT' | 'DELETE', route: string, body?: object) => call<{ status: number; data: R }>('vorda_api', { method, route, body });
const notYet = (what: string) => Promise.reject(`${what} появится в следующей версии ядра лаунчера.`);
/* ---------- 1.5: «Исправить с VORDA AI» ----------
 * План составляет сайт VORDA AI (POST assistant/fix-plan, docs: side-notes ai-fix-plan.md), исполняет ядро
 * (pack_fix_plan_apply, только белый список действий). Здесь — перевод шага сайта {action, args} в шаг ядра. */
interface BJob { jobId: string; kind: string; slug: string; done: number; total: number; finished: boolean; error: string | null; step?: string }
type SiteStep = { id: string; action: string; args: Record<string, unknown>; why: string; confidence: number; fallback?: { action: string; args: Record<string, unknown>; why: string } };
interface SitePlan {
  planId: string;
  outcome: T.FixPlan['outcome'];
  diagnosis: { title: string; explain: string };
  steps: SiteStep[];
  manual: string[];
  missing: string[];
}
type CoreFallback = { core: Record<string, unknown>; title: string; why: string };
const fixPlans = new Map<string, { ui: T.FixPlan; core: { schemaVersion: 1; summary: string; steps: Record<string, unknown>[] }; fallbacks: Map<string, CoreFallback> }>();
let fixRun: { slug: string; planId: string; ids: string[] } | null = null;

/** Шаг сайта → шаг ядра (BRIDGE §9 FixStep) и понятная подпись. null — шаг ядро не умеет: уходит в «сделай сам». */
export function siteStepToCore(st: SiteStep): { core: Record<string, unknown>; title: string } | null {
  const a = st.args;
  const str = (k: string) => (typeof a[k] === 'string' ? (a[k] as string) : '');
  switch (st.action) {
    case 'remove_mod':
      // подпись — по тому, что реально удалится (аудит AI: 5)
      return str('file') ? { core: { action: 'remove_mod', file: str('file') }, title: `Удалить файл мода ${str('file')}` } : null;
    case 'toggle_mod':
      return { core: { action: 'toggle_mod', file: str('file'), enabled: !!a.enabled }, title: `${a.enabled ? 'Включить' : 'Выключить'} мод ${str('file')}` };
    case 'add_dependency':
      return str('modId') ? { core: { action: 'add_dependency', modId: str('modId') }, title: `Поставить мод ${str('modId')}` } : null;
    case 'set_loader_version': {
      const v = str('version').replace(/^>=\s*/, '');
      return v ? { core: { action: 'set_loader_version', version: v }, title: `Версия загрузчика → ${v}` } : null;
    }
    case 'edit_config_key':
      // игрок видит файл, ключ и новое значение (аудит AI: 5)
      return { core: { action: 'edit_config_key', file: str('path') || str('file'), key: str('key'), value: String(a.value ?? '') }, title: `В ${(str('path') || str('file')).split('/').pop()}: ${str('key')} = ${String(a.value ?? '')}` };
    case 'replace_mod_version':
      // BRIDGE 1.6: ядро само ищет проект (по SHA-1 старого jar на Modrinth, затем modId как slug); range/toVersion шаг отклоняет
      return str('modId') && str('file') ? { core: { action: 'replace_mod_version', file: str('file'), modId: str('modId') }, title: `Заменить файл ${str('file')} другой версией мода ${str('modId')}` } : null;
    default:
      return null;
  }
}

/** Подпись шага по тому, что выполнит ядро (после сухого прогона имя файла может измениться). */
export function coreStepTitle(core: Record<string, unknown>): string {
  const s = (k: string) => (typeof core[k] === 'string' ? (core[k] as string) : '');
  switch (core.action) {
    case 'remove_mod':
      return `Удалить файл мода ${s('file')}`;
    case 'toggle_mod':
      return `${core.enabled ? 'Включить' : 'Выключить'} мод ${s('file')}`;
    case 'add_dependency':
      return `Поставить мод ${s('modId')}`;
    case 'set_loader_version':
      return `Версия загрузчика → ${s('version')}`;
    case 'edit_config_key':
      return `В ${s('file').split('/').pop()}: ${s('key')} = ${String(core.value ?? '')}`;
    case 'replace_mod_version':
      return `Заменить файл ${s('file')} другой версией мода ${s('modId') || s('file')}`;
    default:
      return 'Шаг плана';
  }
}

/** L11: ответ ядра pack_fix_plan_check — сухой прогон одного шага */
export interface CoreStepCheck {
  index: number;
  ok: boolean;
  step: Record<string, unknown> | null;
  changed: boolean;
  note: string;
  next: string;
}
export type PlannedStep = { id: string; title: string; why: string; core: Record<string, unknown> };
/**
 * L11 (22.11): контракт «предложение = выполнимо». Игрок видит только шаги, которые ядро выполнит:
 * исправленные (другое имя файла, «включить» вместо «поставить») — с новой подписью и пояснением,
 * невыполнимые — в списке «Не буду делать» с причиной и следующим шагом. checks = null — старое ядро без
 * сухого прогона: план как есть.
 */
export function mergeCoreCheck(planned: PlannedStep[], checks: CoreStepCheck[] | null): { steps: PlannedStep[]; skipped: NonNullable<T.FixPlan['skipped']> } {
  if (!checks) return { steps: planned, skipped: [] };
  const steps: PlannedStep[] = [];
  const skipped: NonNullable<T.FixPlan['skipped']> = [];
  planned.forEach((st, k) => {
    const c = checks.find((x) => x.index === k);
    if (!c) return void steps.push(st);
    if (!c.ok || !c.step) return void skipped.push({ title: st.title, why: c.note || 'Ядро не сможет это выполнить.', next: c.next });
    const why = c.note && !st.why.includes(c.note) ? `${st.why} ${c.note}` : st.why;
    steps.push({ id: st.id, title: c.changed ? coreStepTitle(c.step) : st.title, why, core: c.step });
  });
  return { steps, skipped };
}

type FixReportCore = { ok: boolean; message: string; verdict: T.Verdict['level']; issues: CoreIssue[]; steps: { action: string; ok: boolean; message: string }[] };
/** Отчёт ядра → результат экрана: шаги по порядку плана; не прошедшие — с сообщением ядра и запасным вариантом сайта */
function fixResult(r: FixReportCore, slug: string, ids: string[], fallbacks: Map<string, CoreFallback>): T.FixResult {
  const failed = (r.steps ?? [])
    .map((s, k) => ({ s, id: ids[k] }))
    .filter((x) => x.id && !x.s.ok)
    .map(({ s, id }) => {
      const fb = fallbacks.get(id);
      return { stepId: id, message: s.message, fallback: fb ? { title: fb.title, why: fb.why } : null };
    });
  return { ok: r.ok, undoId: slug, verdict: verdictFromCore({ issues: r.issues }), message: r.ok ? 'Всё исправлено — можно играть' : r.message, failed };
}

async function fixPlan(slug: string, fromCrash: boolean): Promise<T.FixPlan> {
  const inst = await call<BInstance>('library_get', { slug });
  // L11: VORDA AI получает реальный список модов (файл, id, версия, загрузчики, зависимости, вкл/выкл) и журналы
  // игры, а не только 60 строк журнала лаунчера — иначе «причину определить не удалось».
  const [verify, mods, crash, latest, crashLog] = await Promise.all([
    call<{ issues: CoreIssue[]; verdict: T.Verdict['level'] }>('content_verify', { slug }).catch(() => null),
    call<{ file: string; name: string; enabled: boolean; depends: string[]; modId: string | null; version?: string | null; loaders?: string[] }[]>('content_list', { slug, kind: 'mods' }).catch(() => []),
    fromCrash ? call<{ logTail?: string; code?: number } | null>('crash_last', { slug }).catch(() => null) : Promise.resolve(null),
    call<string>('logs_read', { slug, file: 'latest' }).catch(() => ''),
    call<string>('logs_read', { slug, file: 'crash' }).catch(() => ''),
  ]);
  const r = await api<SitePlan>('POST', 'assistant/fix-plan', {
    pack: { name: inst.name, minecraft: inst.minecraft ?? '', loader: inst.loader ?? 'vanilla', loaderVersion: inst.loaderVersion ?? undefined, catalogId: inst.catalogId ?? undefined },
    verify: verify ? { verdict: verify.verdict, issues: verify.issues } : undefined,
    mods: mods.slice(0, 2000).map((m) => ({ file: m.file, modId: m.modId ?? undefined, name: m.name, version: m.version ?? undefined, loaders: m.loaders ?? [], depends: m.depends, enabled: m.enabled })),
    logs: { latest: latest ? latest.slice(-60_000) : undefined, crash: crashLog ? crashLog.slice(-60_000) : undefined, launch: crash?.logTail || undefined },
    exitCode: typeof crash?.code === 'number' ? crash.code : undefined,
  }).catch((e) => {
    throw new Error(/403|запрещ|forbidden/i.test(String(e)) ? 'План исправления от VORDA AI подключается — скоро заработает. Пока можно разобрать проблему в чате VORDA AI.' : String(e instanceof Error ? e.message : e));
  });
  const p = r.data;
  if (!p || !Array.isArray(p.steps)) throw new Error('VORDA AI не прислал план. Попробуй ещё раз или спроси в чате.');
  const planned: PlannedStep[] = [];
  const siteFallbacks = new Map<string, CoreFallback>();
  const manual = [...(p.manual ?? [])];
  for (const st of p.steps) {
    const m = siteStepToCore(st);
    if (!m) {
      manual.push(st.why);
      continue;
    }
    planned.push({ id: st.id, title: m.title, why: st.why, core: m.core });
    // Запасной вариант сайта (обычно «выключить мод»), если шаг не пройдёт — например, новой версии нет
    const fb = st.fallback ? siteStepToCore({ id: st.id + ':fb', action: st.fallback.action, args: st.fallback.args, why: st.fallback.why, confidence: 0 }) : null;
    if (fb) siteFallbacks.set(st.id, { core: fb.core, title: fb.title, why: st.fallback!.why });
  }
  // L11: сухой прогон в ядре до показа плана (pack_fix_plan_check). Старое ядро без команды — план как есть.
  const dry = (steps: Record<string, unknown>[]): Promise<CoreStepCheck[] | null> =>
    steps.length
      ? call<{ steps: CoreStepCheck[] }>('pack_fix_plan_check', { slug, plan: { schemaVersion: 1, summary: '', steps } })
          .then((x) => x.steps)
          .catch(() => null)
      : Promise.resolve([]);
  const fbIds = [...siteFallbacks.keys()];
  const [checks, fbChecks] = await Promise.all([dry(planned.map((s) => s.core)), dry(fbIds.map((id) => siteFallbacks.get(id)!.core))]);
  const { steps: runnable, skipped } = mergeCoreCheck(planned, checks);
  const fallbacks = new Map<string, CoreFallback>();
  fbIds.forEach((id, k) => {
    const fb = siteFallbacks.get(id)!;
    const c = fbChecks?.find((x) => x.index === k);
    if (!fbChecks) fallbacks.set(id, fb);
    else if (c?.ok && c.step) fallbacks.set(id, { ...fb, core: c.step, title: c.changed ? coreStepTitle(c.step) : fb.title });
  });
  // Все шаги выброшены — честно: сам не сделаю, и что сделать вместо (причины — в skipped).
  let outcome = p.outcome;
  let title = p.diagnosis?.title ?? 'План исправления';
  let explain = p.diagnosis?.explain ?? '';
  if (planned.length && !runnable.length) {
    outcome = manual.length ? 'partial' : 'unknown';
    if (!manual.length) title = 'Сам это исправить не смогу';
    explain = [explain, 'Шаги, которые предложил VORDA AI, в этой сборке не выполнить — ниже почему и что сделать.'].filter(Boolean).join('\n');
  }
  const ui: T.FixPlan = { planId: p.planId, outcome, title, explain, steps: runnable.map(({ id, title: t, why }) => ({ id, title: t, why })), manual: [...new Set(manual)], skipped };
  fixPlans.set(p.planId, { ui, core: { schemaVersion: 1, summary: ui.title, steps: runnable.map((s) => s.core) }, fallbacks });
  return ui;
}

/** Команда волны 3: если ядро её ещё не знает (Tauri: «command … not found»), честное «появится позже». */
/** Пати ядра (party.rs): аватар участника — сырое значение сайта; приводим к своим, как у друзей */
function partyView(p: T.Party | null): T.Party | null {
  if (!p) return null;
  return { ...p, members: (p.members ?? []).map((m) => ({ ...m, avatar: (AVATARS as string[]).includes(String(m.avatar)) ? m.avatar : 'traveler' })) };
}

async function wave3<R>(cmd: string, args: unknown, what: string): Promise<R> {
  try {
    return await call<R>(cmd, args as Record<string, unknown>);
  } catch (e) {
    if (/not found|unknown command/i.test(String(e))) return notYet(what);
    throw e;
  }
}

/* ---------- Переводы ---------- */
const LOADER: Record<BLoader, T.Loader> = { vanilla: 'Vanilla', fabric: 'Fabric', forge: 'Forge', neoforge: 'NeoForge', quilt: 'Quilt' };
const toLoader = (l: BLoader | null): T.Loader => (l ? LOADER[l] : 'Vanilla');
const fromLoader = (l: T.Loader): BLoader => l.toLowerCase() as BLoader;
const FIT: Record<BFit, T.Fit> = { good: 'good', ok: 'maybe', bad: 'bad' };
const AVATARS: T.AvatarId[] = ['traveler', 'knight', 'mage', 'fox', 'creeper', 'ender'];
const ts = (iso: string | null | undefined) => (iso ? Date.parse(iso) || null : null);
const MB = 1024 * 1024;

const STAGE: Record<string, string> = {
  info: 'Читаем сборку',
  pack: 'Скачиваем сборку',
  resolve: 'Ищем файлы модов',
  mods: 'Скачиваем моды',
  overrides: 'Раскладываем конфиги',
  minecraft: 'Скачиваем Minecraft',
  java: 'Ставим Java',
  loader: 'Ставим загрузчик',
  libraries: 'Скачиваем библиотеки',
  assets: 'Скачиваем звуки и текстуры',
  done: 'Готово',
  verify: 'Проверяем файлы',
  account: 'Проверяем аккаунт',
  tuning: 'Настраиваем игру',
  launch: 'Запускаем Minecraft',
};

// Локальные настройки интерфейса, которых нет у ядра
const UI_LOCAL = 'vorda.ui.';
const localGet = <V>(k: string, d: V): V => {
  try {
    const s = localStorage.getItem(UI_LOCAL + k);
    return s === null ? d : (JSON.parse(s) as V);
  } catch {
    return d;
  }
};
const localSet = (k: string, v: unknown) => {
  try {
    localStorage.setItem(UI_LOCAL + k, JSON.stringify(v));
  } catch {
    /* нет хранилища */
  }
};

function account(u: BUser): T.VordaAccount {
  const avatar = (AVATARS as string[]).includes(u.avatar ?? '') ? (u.avatar as T.AvatarId) : 'traveler';
  localSet('lastNick', u.nickname);
  return { id: u.id, nick: u.nickname, email: u.email ?? '', avatar, level: 0, plus: false };
}

function authCode(r: Extract<BAuth, { error: string }>, ctx: 'login' | 'register' | 'confirm'): T.AuthErrorCode {
  switch (r.code) {
    case 'invalid':
      return ctx === 'login' ? 'bad_credentials' : ctx === 'confirm' ? 'code_invalid' : /ник|логин/i.test(r.error) ? 'nick_invalid' : 'email_invalid';
    case 'rate-limit':
      return 'rate_limited';
    case 'taken':
      return /ник|логин/i.test(r.error) ? 'nick_taken' : 'email_taken';
    case 'gone':
      return r.action === 'login' ? 'link_already_used' : 'code_expired';
    case 'network':
      return 'offline';
    default:
      return 'server';
  }
}
function authResult(r: BAuth, ctx: 'login' | 'register' | 'confirm'): T.AuthResult {
  if ('error' in r) return { ok: false, code: authCode(r, ctx), retryAfter: r.retryAfter, message: r.error };
  if ('user' in r) return { ok: true, account: account(r.user) };
  return { ok: false, code: 'server', message: 'Сервер ответил неожиданно. Попробуй ещё раз.' };
}

function card(c: BCard): T.PackSummary {
  return {
    id: c.id,
    name: c.name,
    phrase: c.phrase || '',
    genres: c.themes as T.Genre[],
    loader: toLoader(c.loader),
    version: c.minecraft ?? c.versions[0] ?? '—',
    versions: c.versions,
    modCount: c.modCount,
    ru: c.ru,
    cover: c.cover || null,
    author: '',
    downloads: null,
    effect: c.effect,
    minRamMb: c.needRamMb,
    installable: c.install !== 'none',
    friendsPlaying: [],
    fit: FIT[c.fit],
  };
}

async function instance(i: BInstance): Promise<T.Instance> {
  const worlds = await call<{ folder: string; name: string; lastPlayed: string | null }[]>('worlds_list', { slug: i.id }).catch(() => []);
  return {
    slug: i.id,
    packId: i.catalogId,
    name: i.name,
    phrase: phrases.get(i.catalogId ?? '') ?? `${toLoader(i.loader)} ${i.minecraft ?? ''}`.trim(),
    loader: toLoader(i.loader),
    version: i.minecraft ?? '—',
    loaderVersion: i.loaderVersion ?? null,
    modCount: i.modCount || null,
    cover: i.logo,
    effect: i.effect,
    // Без закрытого мода сборка не стартует, а без ресурспака или шейдера — играет: ошибка только за моды (аудит 26.11)
    state: running === i.id ? 'running' : i.blocked.some((b) => b.folder === 'mods') ? 'error' : jobsBySlug.has(i.id) ? 'installing' : 'ready',
    progress: jobsBySlug.get(i.id) ?? null,
    error: i.blocked.some((b) => b.folder === 'mods') ? `Скачай вручную: ${i.blocked.filter((b) => b.folder === 'mods').length} ${plural(i.blocked.filter((b) => b.folder === 'mods').length, ['мод', 'мода', 'модов'])} — автор запретил раздачу через лаунчеры` : null,
    blocked: i.blocked.map((b) => ({ name: b.name, fileName: b.fileName, website: b.website ?? null, folder: b.folder })),
    playMinutes: i.playtimeMin,
    lastPlayed: ts(i.lastPlayedAt),
    worlds: worlds.map((w) => ({ id: w.folder, name: w.name, lastPlayed: ts(w.lastPlayed), mode: 'Одиночный мир' })),
    memoryMb: null,
    favorite: false,
    verify: i.verify ? { level: i.verify.verdict, fatal: i.verify.fatal, warnings: i.verify.warnings } : null,
    warning: i.warning ?? null,
  };
}
async function libraryList(): Promise<T.Instance[]> {
  const snap = await call<{ instances: (BInstance & { source?: string })[] }>('library_list');
  // служебная сборка испытаний (ядро ставит её само) — не в Библиотеке
  return Promise.all(snap.instances.filter((i) => i.source !== 'vorda-challenges' && i.id !== 'vorda-challenges' && i.source !== 'vorda-selftest').map(instance));
}

function fixToAction(f: BFix, slug: string): T.AiAction {
  const id = `${f.type}-${Math.random().toString(36).slice(2, 8)}`;
  switch (f.type) {
    case 'set-memory':
      return { id, kind: 'set_memory', title: `Поставить ${Math.round(f.mb / 1024)} ГБ`, detail: 'Память для этой сборки', undoable: true, payload: { slug, fix: f } };
    case 'disable-mod':
      return { id, kind: 'disable_mod', title: `Выключить мод ${f.file}`, detail: 'Файл получит .disabled, вернуть можно в «Содержимом»', undoable: true, payload: { slug, fix: f } };
    case 'repair':
      return { id, kind: 'repair', title: 'Починить сборку', detail: 'Проверю файлы и докачаю испорченные', undoable: false, payload: { slug, fix: f } };
    case 'open-logs':
      return { id, kind: 'open_folder', title: 'Открыть папку логов', detail: 'crash-reports и latest.log', undoable: false, payload: { slug, folder: 'logs' } };
    case 'install-dependency':
      return { id, kind: 'repair', title: `Поставить ${f.modId}`, detail: 'Не хватает обязательного мода', undoable: true, payload: { slug, fix: f } };
    case 'reinstall-java':
      return { id, kind: 'repair', title: 'Переустановить Java', detail: 'Скачаю нужную версию заново', undoable: false, payload: { slug, fix: f } };
    case 'tuning':
      return f.profile === 'auto'
        ? { id, kind: 'repair', title: 'Включить автонастройку', detail: 'Настройки графики под этот ПК, бэкап настроек', undoable: true, payload: { slug, fix: f } }
        : { id, kind: 'repair', title: 'Включить «Для слабых ПК»', detail: 'Дальность 8, симуляция 6, бэкап настроек', undoable: true, payload: { slug, fix: f } };
    case 'disable-shaders':
      // Natysik53 (03.12): игра падала при включении шейдерпака на встроенной видеокарте
      return { id, kind: 'repair', title: 'Выключить шейдеры', detail: 'Шейдерпак останется — включить обратно можно в игре', undoable: true, payload: { slug, fix: f } };
    case 'reset-config': {
      // жалоба игрока (22.11): испорченный конфиг мода — сброс с копией <файл>.vorda-bak рядом, отменяется
      const file = f.path ? f.path.split('/').pop() : '';
      return { id, kind: 'repair', title: file ? `Сбросить настройки ${file}` : 'Сбросить испорченные настройки мода', detail: 'Мод создаст файл заново, копия старого сохранится', undoable: true, payload: { slug, fix: f } };
    }
  }
}

/* ---------- Состояние адаптера ---------- */
let pendingId: string | null = null;
const jobsBySlug = new Map<string, number>(); // slug → прогресс 0–1
const jobByCatalog = new Map<string, string>(); // catalogId → jobId
const contentKind = new Map<string, 'mods' | 'shaderpacks' | 'resourcepacks'>();
const settingsUndo = new Map<string, () => Promise<unknown>>();
const phrases = new Map<string, string>();
let running: string | null = null;
let storageRoot = '';

/* ---------- Команды ---------- */
type H = { [K in T.CmdName]: (a: T.CmdArgs<K>) => Promise<T.CmdResult<K>> };

const h: H = {
  ...shopTauri(call, api),
  ...monetizeTauri(api),
  ...quests2Tauri(call, api),
  ...atelierTauri(api),
  // «Смотреть друга» — только во внутренней сборке (VITE_VORDA_WATCH=1): условие прямо здесь, чтобы Rollup выкинул
  // мост целиком и в публичном tauri-*.js не было ни команд watch_*, ни маршрутов watch/* (аудит R2-1)
  ...(import.meta.env.VITE_VORDA_WATCH === '1' ? watchTauri(call, api) : ({} as ReturnType<typeof watchTauri>)),
  ...inviteLinksTauri(call, api),
  ...chatTauri(api),
  // Genesis (docs/genesis/SPEC.md): архитектор, проекты и каталог — сайт; установка и запуск — ядро
  ...genesisTauri(api, call),
  ...hostingTauri(call, api),
  ...migrateTauri(call),
  ...selftestTauri(call),
  ...filmingTauri(call),
  ...companyTauri(call),
  // Путеводитель — только во внутренней сборке (VITE_VORDA_GUIDE=1), как «Смотреть друга» и Пульс: условие здесь,
  // чтобы Rollup выкинул мост целиком и в публичном tauri-*.js не было команд guide_* и маршрута guide
  ...(import.meta.env.VITE_VORDA_GUIDE === '1' ? guideTauri(call, api) : ({} as ReturnType<typeof guideTauri>)),
  // Пульс — только во внутренней сборке (VITE_VORDA_PULSE=1), как «Смотреть друга» (аудит R2-2)
  ...(import.meta.env.VITE_VORDA_PULSE === '1' ? pulseTauri(call) : ({} as ReturnType<typeof pulseTauri>)),
  async system_info() {
    const [s, st] = await Promise.all([
      call<{ ramMb: number; cpuThreads: number; cpuName: string; gpuName: string; weak?: boolean; platform?: T.SystemInfo['platform']; secretStorage?: T.SystemInfo['secretStorage']; secretWarning?: string | null; gpus?: T.SystemInfo['gpus']; gameGpu?: T.SystemInfo['gameGpu'] }>('system_info'),
      call<{ root: string; drives: { root: string; label: string; free: number }[] }>('storage_info').catch(() => null),
    ]);
    storageRoot = st?.root ?? '';
    return {
      ramMb: s.ramMb,
      cpuName: s.cpuName,
      cpuThreads: s.cpuThreads,
      gpuName: s.gpuName || null,
      weak: s.weak,
      platform: s.platform,
      secretStorage: s.secretStorage,
      secretWarning: s.secretWarning ?? null,
      gpus: s.gpus ?? [],
      gameGpu: s.gameGpu ?? null,
      disks: (st?.drives ?? []).map((d) => ({ path: d.root, label: d.label, freeMb: Math.round(d.free / MB), totalMb: 0 })),
    };
  },
  async read_preferences() {
    const p = await call<CorePrefs>('read_preferences');
    return prefsFromCore(p, { storagePath: storageRoot, clock24: localGet('clock24', true), uiScale: localGet<number>('uiScale', 100), season: localGet<'auto' | 'on' | 'off'>('season', 'auto') });
  },
  async save_preferences({ prefs: v }) {
    localSet('clock24', v.clock24);
    localSet('uiScale', clampUiScale(v.uiScale ?? 100));
    localSet('season', v.season ?? 'auto');
    // Первый запуск: выбранный диск становится хранилищем
    if (v.storagePath && v.storagePath !== storageRoot) {
      const r = await call<{ root: string }>('storage_choose', { drive: v.storagePath.slice(0, 3) }).catch(() => null);
      if (r) storageRoot = r.root;
    }
    const patch = prefsToCore(v);
    await call('save_preferences', { patch });
    return { ...v, storagePath: storageRoot || v.storagePath };
  },

  async auth_session() {
    const u = await call<BUser | null>('account_get', { verify: false });
    return u ? account(u) : null;
  },
  async auth_last_nick() {
    return localGet<string | null>('lastNick', null);
  },
  async auth_login({ email, password }) {
    return authResult(await call<BAuth>('account_login', { login: email, password }), 'login');
  },
  async auth_register_start({ email, nick, password, consent }) {
    const r = await call<BAuth>('account_register', { login: nick, email, password, consent });
    if ('pending' in r) {
      pendingId = r.pendingId;
      return { ok: true };
    }
    if ('error' in r) return { ok: false, code: authCode(r, 'register'), retryAfter: r.retryAfter, message: r.error };
    return { ok: true };
  },
  async auth_register_resend() {
    if (!pendingId) pendingId = (await call<{ pendingId: string } | null>('account_pending'))?.pendingId ?? null;
    if (!pendingId) return { ok: false, code: 'code_expired' };
    const r = await call<BAuth>('account_register_resend', { pendingId });
    return 'error' in r ? { ok: false, code: authCode(r, 'confirm'), retryAfter: r.retryAfter, message: r.error } : { ok: true };
  },
  async auth_register_confirm({ code }) {
    if (!pendingId) pendingId = (await call<{ pendingId: string } | null>('account_pending'))?.pendingId ?? null;
    if (!pendingId) return { ok: false, code: 'code_expired' };
    return authResult(await call<BAuth>('account_register_confirm', { pendingId, code }), 'confirm');
  },
  async auth_device_start() {
    const d = await call<{ code: string; url: string; expiresAt: string; interval: number }>('account_device_start');
    return { userCode: d.code, verifyUrl: d.url, expiresIn: Math.max(0, Math.round((Date.parse(d.expiresAt) - Date.now()) / 1000)), interval: Math.max(5, d.interval) };
  },
  async auth_device_poll() {
    // Ядро само опрашивает сайт; интерфейс только смотрит, появился ли пользователь
    const u = await call<BUser | null>('account_get', { verify: false });
    return u ? { state: 'done', account: account(u) } : { state: 'pending' };
  },
  async auth_sign_out() {
    await call('account_logout');
  },
  async auth_reset_link() {
    return 'https://playvorda.ru/reset';
  },

  async game_accounts() {
    return gameAccounts(await call<BGameAccounts>('game_accounts'));
  },
  async game_account_add_offline({ name }) {
    const r = gameAccounts(await call<BGameAccounts>('game_account_add_offline', { name }));
    await call('game_account_select', { id: r.find((a) => a.name === name)?.id ?? '' }).catch(() => {});
    const added = r.find((a) => a.name === name) ?? r[r.length - 1];
    syncPlayingAs(added);
    return added;
  },
  async game_account_status() {
    const r = await call<BGameAccounts>('game_accounts');
    return { microsoftReady: r.microsoftReady, elybyReady: r.elybyReady ?? false };
  },
  async game_account_microsoft_start(args) {
    // Свой client id — код устройства; без него ядро открывает окно login.live.com (pending.window, L20),
    // а mode 'code' — код устройства тем же клиентом (окно зависло или не открылось).
    return msStart((await call<BGameAccounts>('game_account_microsoft_start', { mode: args?.mode ?? null })).pending);
  },
  // Ядро опрашивает Microsoft само; здесь — только состояние: код ещё ждёт, ошибка или выбран вошедший аккаунт.
  async game_account_microsoft_poll() {
    const r = await call<BGameAccounts>('game_accounts');
    if (r.pending) return { state: 'pending' };
    if (r.failure) return r.failure.code === 'expired' ? { state: 'expired' } : { state: 'failed', error: r.failure.message, code: r.failure.code };
    const picked = gameAccounts(r).find((a) => a.active && a.kind === 'microsoft');
    if (picked) syncPlayingAs(picked);
    return picked ? { state: 'done', account: picked } : { state: 'expired' };
  },
  async game_account_microsoft_cancel() {
    await call('game_account_microsoft_cancel');
  },
  async game_account_elyby_login({ login, password, totp }) {
    const r = await call<{ ok: true; view: BGameAccounts } | { error: string; code: T.GameAuthFailureCode }>('game_account_elyby_login', { login, password, totp: totp || null });
    if ('error' in r) return { ok: false, error: r.error, code: r.code };
    const account = gameAccounts(r.view).find((a) => a.active);
    if (account) syncPlayingAs(account);
    return account ? { ok: true, account } : { ok: false, error: 'Ely.by не вернул профиль.', code: 'server' };
  },
  async game_account_select({ id }) {
    const list = gameAccounts(await call<BGameAccounts>('game_account_select', { id }));
    const active = list.find((a) => a.active);
    if (active) syncPlayingAs(active);
    return list;
  },
  async game_account_remove({ id }) {
    return gameAccounts(await call<BGameAccounts>('game_account_remove', { id }));
  },

  async catalog_query({ query: q }) {
    const page = Math.floor(q.offset / 48);
    const r = await call<{ items: BCard[]; total: number }>('catalog_query', {
      query: {
        text: q.text || undefined,
        themes: q.filters.genres.length ? q.filters.genres : undefined,
        minecraft: q.filters.version ?? undefined,
        loader: q.filters.loader && q.filters.loader !== 'Vanilla' ? fromLoader(q.filters.loader) : undefined,
        fitsPc: q.filters.fitsMyPc || q.sort === 'fit' || undefined,
        friends: q.filters.withFriends ? friendPacks : undefined,
        sort: q.sort === 'fit' ? 'popular' : q.sort === 'new' ? 'updated' : q.sort,
        page,
      },
    });
    r.items.forEach((c) => phrases.set(c.id, c.phrase));
    return { items: r.items.map(card), total: r.total, offset: page * 48 };
  },
  async catalog_pack({ id }) {
    const p = await call<BPack>('catalog_get', { id }).catch(() => null);
    if (!p) return null;
    return { ...card(p), author: p.author, downloads: p.downloads, description: p.description, gallery: p.gallery.length ? p.gallery : p.image ? [p.image] : [], doList: [], mods: p.mods, modsVerified: p.modsVerified, sizeMb: null };
  },
  async catalog_recommend({ limit }) {
    return (await call<BCard[]>('catalog_recommend', { limit })).map(card);
  },
  async catalog_ai_pick({ prompt, answers }) {
    // L25: ответы карточками — темы для ядра, ранжирование под выбор и значки «почему» (ПК — по fit ядра)
    if (answers) {
      const play = [...new Set([...answers.play, ...themesFromNote(answers.note ?? '')])];
      const themes = pickGenres({ play });
      const pool = (await call<BCard[]>('catalog_recommend', { themes: themes.length ? themes : undefined, limit: 40 })).map(card);
      const wide = pool.length < 6 ? (await call<BCard[]>('catalog_recommend', { limit: 40 })).map(card) : [];
      return rankPicks([...pool, ...wide], { ...answers, play }, null);
    }
    // Подбор по словам: темы из запроса → рекомендации ядра под этот ПК
    const m = prompt.toLowerCase();
    const themes = [
      /маги|колд|фэнт|босс|подземел/.test(m) && 'rpg',
      /техн|завод|механ|create|автомат/.test(m) && 'technology',
      /выжив|хардкор/.test(m) && 'survival',
      /уют|строит|ферм/.test(m) && 'cozy',
      /страш|хоррор|ужас/.test(m) && 'horror',
      /скай|остров/.test(m) && 'skyblock',
      /покемон/.test(m) && 'pokemon',
    ].filter(Boolean) as string[];
    const r = await call<BCard[]>('catalog_recommend', { themes: themes.length ? themes : undefined, limit: 3 });
    return r.map((c) => ({ pack: card(c), reason: `${c.phrase}. ${c.fit === 'good' ? 'Твой ПК потянет с запасом' : c.fit === 'ok' ? 'Пойдёт, если закрыть браузер' : 'Будет тяжело'}: нужно около ${Math.round(c.needRamMb / 1024)} ГБ памяти.` }));
  },
  async catalog_versions() {
    const r = await call<{ facets: { versions: [string, number][] } }>('catalog_query', { query: { page: 0 } });
    return r.facets.versions.slice(0, 14).map(([v]) => v);
  },

  library_list: libraryList,
  async instance_content({ slug }) {
    const kinds = [
      ['mods', 'mod'],
      ['shaderpacks', 'shader'],
      ['resourcepacks', 'resourcepack'],
    ] as const;
    const out: T.ContentItem[] = [];
    for (const [bk, k] of kinds) {
      const list = await call<{ file: string; name: string; enabled: boolean; depends: string[]; modId: string | null }[]>('content_list', { slug, kind: bk }).catch(() => []);
      for (const c of list) {
        contentKind.set(c.file, bk);
        // Конфликты у файла ядро не отдаёт — они приходят отчётом content_check (вердикт сборки)
        out.push({ id: c.file, modId: c.modId ?? null, kind: k, name: c.name || c.file, file: c.file, enabled: c.enabled, requires: c.depends ?? [], conflicts: [] });
      }
    }
    return out;
  },
  async instance_toggle_content({ slug, id, on }) {
    const r = await call<{ ok: boolean; breaks: string[]; needs: string[] }>('content_toggle', { slug, kind: contentKind.get(id) ?? 'mods', file: id, enabled: on });
    if (r.ok) return { ok: true, changed: [id] };
    if (r.breaks.length) return { ok: false, reason: 'required_by', dependents: r.breaks };
    return { ok: false, reason: 'requires', missing: r.needs };
  },
  async instance_remove_content({ slug, id }) {
    await call('content_remove', { slug, kind: contentKind.get(id) ?? 'mods', file: id });
  },
  async instance_verify({ slug }) {
    // BRIDGE 1.3: content_verify — полная проверка (зависимости с диапазонами, Minecraft, загрузчик, Java, дубли).
    // Старое ядро без этой команды — собираем вердикт из content_check
    try {
      const v = await call<{ issues: CoreIssue[]; verdict: T.Verdict['level']; checkedAt: string }>('content_verify', { slug });
      return verdictFromCore(v, ts(v.checkedAt) ?? Date.now());
    } catch (e) {
      if (!/unknown|not found|not allowed|command/i.test(String(e))) throw e;
    }
    const [r, items] = await Promise.all([call<T.ContentIssues>('content_check', { slug }), h.instance_content({ slug })]);
    return verdictFromReport(r, items);
  },
  async instance_fix({ slug, fix }) {
    if (fix.kind === 'install_mod') {
      const r = await call<{ ok: boolean; message: string }>('crash_fix', { slug, action: { type: 'install-dependency', modId: fix.modId } });
      return { ok: r.ok, message: r.message };
    }
    if (fix.kind === 'disable_mod') {
      const r = await call<{ ok: boolean }>('content_toggle', { slug, kind: contentKind.get(fix.file) ?? 'mods', file: fix.file, enabled: false, force: true });
      return { ok: r.ok, message: r.ok ? `${fix.file} выключен — вернуть можно в «Содержимом»` : 'Не получилось выключить мод' };
    }
    if (fix.kind === 'remove_file') {
      await call('content_remove', { slug, kind: contentKind.get(fix.file) ?? 'mods', file: fix.file });
      return { ok: true, message: `${fix.file} убран` };
    }
    if (fix.kind === 'repair') {
      await call('pack_repair', { slug });
      return { ok: true, message: 'Проверяем и докачиваем файлы' };
    }
    return { ok: false, message: 'Это нужно поправить в настройках сборки' };
  },
  async instance_add_files({ slug, kind, paths }) {
    const bk = kind === 'mod' ? 'mods' : kind === 'shader' ? 'shaderpacks' : 'resourcepacks';
    try {
      const added = await call<{ file: string }[]>('content_add_files', { slug, kind: bk, paths });
      return { ok: true, added: added.map((a) => a.file), message: added.length > 1 ? `Добавлено файлов: ${added.length}` : `${added[0]?.file ?? 'Файл'} добавлен` };
    } catch (e) {
      // 1.2: мод под чужой загрузчик ядро отклоняет с именем мода
      return { ok: false, added: [], message: typeof e === 'string' ? e : (e as Error).message };
    }
  },
  async mod_search({ slug, query }) {
    const i = await call<BInstance>('library_get', { slug });
    const facets = JSON.stringify([[`categories:${i.loader ?? 'fabric'}`], [`versions:${i.minecraft ?? ''}`], ['project_type:mod']]);
    const r = await api<{ hits?: { project_id: string; title: string; description: string; icon_url: string | null; downloads: number }[] }>('GET', `mr/search?query=${encodeURIComponent(query)}&limit=12&facets=${encodeURIComponent(facets)}`);
    return (r.data?.hits ?? []).map((x) => ({ source: { kind: 'modrinth' as const, projectId: x.project_id }, name: x.title, summary: x.description, icon: x.icon_url, downloads: x.downloads }));
  },
  async instance_install_mod({ slug, source }) {
    const r = await call<Omit<T.ModInstallResult, 'issues'> & { issues?: CoreIssue[] }>('content_install', { slug, source });
    return { ...r, issues: verdictFromCore({ issues: r.issues ?? [] }).issues };
  },
  async instance_snapshots({ slug }) {
    const list = await call<{ id: string; label: string; createdAt: string; sizeBytes: number; auto: boolean }[]>('snapshots_list', { slug });
    return list.map((s) => ({ id: s.id, label: s.label || (s.auto ? 'Автоснимок' : 'Снимок'), kind: s.auto ? 'auto' : 'manual', createdAt: ts(s.createdAt) ?? Date.now(), sizeMb: Math.round(s.sizeBytes / MB) }));
  },
  async instance_snapshot_create({ slug, label }) {
    const id = await call<string>('snapshot_create', { slug, kind: 'pack', label });
    return { id, label, kind: 'manual', createdAt: Date.now(), sizeMb: 0 };
  },
  async instance_snapshot_restore({ slug, id }) {
    await call('snapshot_restore', { slug, id });
  },
  async instance_snapshot_delete({ slug, id }) {
    await call('snapshot_delete', { slug, id });
  },
  async instance_duplicate({ slug }) {
    const r = await call<{ name?: string }>('pack_duplicate', { slug });
    return { name: String(r?.name ?? 'Копия') };
  },
  // 30.11: «VORDA Link» у кнопки «Играть» — настройка сборки link (on — мир сам открывается друзьям при входе)
  async link_pack_get({ slug }) {
    const s = await call<{ link?: string }>('library_settings', { slug });
    return s.link === 'on' || s.link === 'off' ? s.link : 'inherit';
  },
  async link_pack_set({ slug, on }) {
    await call('library_save_settings', { slug, patch: { link: on ? 'on' : 'off' } });
    // игра этой сборки уже идёт — сразу: включили — мир откроется сам, выключили — друзья больше не войдут
    const g = await call<{ running?: { slug?: string } | null }>('game_state').catch(() => null);
    if (g?.running?.slug === slug) await call('link_auto_open', { on }).catch(() => null);
  },
  async instance_settings({ slug }) {
    const s = await call<{ memoryMode: string; memoryMb: number; javaPath: string; jvmArgs: string; gameTuning: string; link: string; effect: T.Effect | 'catalog'; gameWindow?: 'inherit' | 'window' | 'fullscreen'; gameWidth?: number; gameHeight?: number }>('library_settings', { slug });
    const inst = await call<BInstance>('library_get', { slug }).catch(() => null);
    return {
      memoryMb: s.memoryMode === 'manual' ? s.memoryMb : null,
      javaPath: s.javaPath || null,
      jvmArgs: s.jvmArgs,
      autoTune: s.gameTuning !== 'off',
      lowPc: s.gameTuning === 'weak',
      // 30.11: включён только явно (on); inherit — ещё не спрашивали (спросит окно перед первым запуском)
      link: s.link === 'on',
      effect: s.effect === 'catalog' ? (inst?.effect ?? 'none') : s.effect,
      fullscreen: s.gameWindow === 'fullscreen' ? 'on' : s.gameWindow === 'window' ? 'off' : 'default',
      gameWidth: s.gameWidth ?? 0,
      gameHeight: s.gameHeight ?? 0,
    };
  },
  async instance_settings_save({ slug, settings: s }) {
    // VORDA Link: «не спрашивали» не превращаем в «выключен» при сохранении других настроек
    const curLink = await call<{ link?: string }>('library_settings', { slug }).then((x) => x.link).catch(() => undefined);
    await call('library_save_settings', {
      slug,
      patch: {
        memoryMode: s.memoryMb === null ? 'auto' : 'manual',
        memoryMb: s.memoryMb ?? undefined,
        javaPath: s.javaPath ?? '',
        jvmArgs: s.jvmArgs,
        gameTuning: s.lowPc ? 'weak' : s.autoTune ? 'auto' : 'off',
        link: s.link ? 'on' : curLink === 'inherit' ? undefined : 'off',
        effect: s.effect,
        gameWindow: s.fullscreen === 'on' ? 'fullscreen' : s.fullscreen === 'off' ? 'window' : 'inherit',
        gameWidth: s.gameWidth,
        gameHeight: s.gameHeight,
      },
    });
    return s;
  },
  async instance_repair({ slug }) {
    await call('pack_repair', { slug });
  },
  async instance_update({ slug }) {
    const i = await call<BInstance>('library_get', { slug });
    if (!i.catalogId) throw 'Эта сборка добавлена не из каталога — обновить её можно только вручную.';
    await call('install_pack', { source: { kind: 'catalog', id: i.catalogId } });
  },
  instance_russify: () => notYet('Русификация модов'),
  // Делимся https-ссылкой (кликабельна в Telegram/Discord/VK), vorda:// игрок не видит. docs/ideas/pack-links.md
  async instance_share({ slug }) {
    // 29.11: сборка из каталога VORDA — страница /discover/<id>. Раньше id брался из pack_identity: у сборок
    // CurseForge/Modrinth он «cf-<id>» — такой страницы на сайте нет («Сборка не найдена»). Теперь только каталог VORDA.
    const i = await call<BInstance>('library_get', { slug }).catch(() => null);
    if (i?.catalogId && !/^(local|cf|mr)-/.test(i.catalogId)) return { url: `https://playvorda.ru/discover/${i.catalogId}`, manual: [] };
    // Сборка CurseForge/Modrinth целиком или своя (моды с Modrinth) — рецепт собирает ядро, ссылку /p/<код> выдаёт сайт
    const r = await wave3<{ pack: object; manual: string[] }>('pack_share_recipe', { slug }, 'Ссылка на сборку');
    const res = await api<{ url?: string; error?: string }>('POST', 'pack-links', { pack: r.pack });
    if (!res.data?.url) throw new Error(res.data?.error ?? 'Сайт не выдал ссылку. Попробуй ещё раз.');
    return { url: res.data.url, manual: r.manual ?? [] };
  },
  async link_guests() {
    const s = await call<{ running: null | { slug: string }; state: { guests?: 'any' | 'licensed'; nexusOffer?: boolean; bedrock?: string | null } }>('link_state').catch(() => null);
    if (!s) return null;
    return { guests: s.state.guests ?? 'any', nexusOffer: !!s.state.nexusOffer, slug: s.running?.slug ?? null, bedrock: s.state.bedrock ?? null };
  },
  nexus_enable: ({ slug }) => call('nexus_enable', { slug }),
  nexus_choice: ({ slug, mode }) => call('nexus_choice', { slug, mode: mode ?? null }),
  optifine_versions: ({ minecraft }) => call('optifine_versions', { minecraft }),
  optifine_info: ({ slug }) => call('optifine_info', { slug }),
  optifine_set: ({ slug, on, disableConflicts }) => call('optifine_set', { slug, on, disableConflicts: disableConflicts ?? false }),
  pack_identity: ({ slug }) => call('pack_identity', { slug }),
  pack_ref: ({ slug }) => call('pack_ref', { slug }),
  boost_status: ({ slug }) => call('boost_status', { slug }),
  boost_set: ({ slug, on }) => call('boost_set', { slug: slug ?? null, on: on ?? null }),
  boost_report: ({ slug }) => call('boost_report', { slug }),
  boost_undo: ({ slug }) => call('boost_undo', { slug }),
  boost_bench: ({ slug, world }) => call('boost_bench', { slug, world: world ?? null }),
  boost_bench_cancel: ({ slug }) => call('boost_bench_cancel', { slug }),
  labs_get: () => call('labs_get'),
  async presence_set({ activity, linkGuests, world }) {
    // ядро при выключенном «Друзья видят, во что я играю» оставит только статус и linkGuests.
    // world — открытый мир (адрес VORDA Link + сборка + её «паспорт» для проверки у друга); null — мир закрыт
    let w: unknown = world === undefined ? undefined : null;
    if (world) {
      const identity = await call<Record<string, unknown> | null>('pack_identity', { slug: world.slug }).catch(() => null);
      // 30.11: и рецепт — друг без этой сборки по «Присоединиться» соберёт её сам (рецепт кэшируется: он ходит в Modrinth)
      const recipe = await presenceRecipe(world.slug);
      w = { server: world.server, slug: world.slug, identity: identity ?? undefined, ...(recipe ? { recipe } : {}) };
    }
    await api('POST', 'presence', { activity, linkGuests: linkGuests ?? null, world: w });
  },
  async world_open_friends() {
    // Мир уходит друзьям только по явному нажатию (аудит безопасности); после выхода из мира — нажать снова
    const r = await call<{ ok?: true; address?: string; error?: string; ask?: string; retry?: boolean }>('link_open_world', { confirm: true });
    if (r.ok && r.address) return { ok: true as const, address: r.address };
    return { ok: false as const, error: r.error ?? 'Не получилось открыть мир.', retry: !!r.retry, askLink: r.ask === 'link' };
  },
  deep_link_pending: () => call<T.DeepLink | null>('deep_link_pending').catch(() => null),
  referral_pending: () => call<string | null>('referral_pending').catch(() => null),
  link_direct_status: () => call<T.LinkDirectStatus>('link_direct_status').catch(() => ({ guest: null, host: [] })),
  // 29.11: все три вида ссылок сайта (custom, catalog, recipe старого лаунчера 1.x) — logic/sharedPack.ts.
  // code «cf-<id>» / «mr-<id>» — ссылка vorda://pack/cf-… от лаунчера 2.0.0: сборка CurseForge/Modrinth целиком.
  async shared_pack_get({ code }) {
    const cat = catalogRef(code);
    if (cat) {
      const pr = await call<{ hit?: { title?: string } }>('catalog_project', { key: `${cat.source === 'curseforge' ? 'cf' : 'mr'}:${cat.projectId}`, target: null }).catch(() => null);
      return { code, name: pr?.hit?.title ?? (cat.source === 'curseforge' ? 'Сборка с CurseForge' : 'Сборка с Modrinth'), minecraft: '', loader: null, catalogId: null, catalog: cat, items: [], manual: 0 };
    }
    const r = await api<{ pack?: unknown }>('GET', `pack-links/${code}`);
    const p = r.status < 300 ? parseSharedPack(code, r.data?.pack) : null;
    if (!p) throw new Error(r.status === 404 || r.status < 300 ? 'Ссылка больше не работает — попроси новую у друга.' : 'Сайт VORDA не ответил — попробуй ещё раз через минуту.');
    return p;
  },
  async shared_pack_install({ code }) {
    const p = await h.shared_pack_get({ code });
    if (p.catalogId) {
      const jobId = await call<string>('install_pack', { source: { kind: 'catalog', id: p.catalogId } });
      jobByCatalog.set(p.catalogId, jobId);
      return { slug: null, jobId, via: 'install' as const };
    }
    if (p.catalog) {
      const c = p.catalog;
      const source = c.source === 'curseforge' ? { kind: 'curseforge', projectId: Number(c.projectId), fileId: c.fileId ? Number(c.fileId) : null } : { kind: 'modrinth', projectId: c.projectId, versionId: c.fileId };
      return { slug: null, jobId: await call<string>('install_pack', { source }), via: 'install' as const };
    }
    // Своя сборка друга: такая же версия и загрузчик, моды — одним планом ядра (зависимости, проверка совместимости,
    // параллельная загрузка). Раньше — content_install по одному без зависимостей, ошибки молча пропускались.
    if (!p.minecraft || !p.loader) throw new Error('В ссылке нет версии Minecraft — попроси у друга новую ссылку.');
    // 30.11 (как в 1.x): в ссылке состав с SHA-1 файлов — ставим ровно эти файлы (pack_replicate), не свежие версии проектов
    const raw = await api<{ pack?: { kind?: string; recipe?: Record<string, unknown> } }>('GET', `pack-links/${code}`).catch(() => null);
    const recipe = raw?.data?.pack?.kind === 'recipe' && Array.isArray(raw.data.pack.recipe?.files) && (raw.data.pack.recipe.files as unknown[]).length ? raw.data.pack.recipe : null;
    const inst = recipe ? await createLike(p.name, p.minecraft, fromLoader(p.loader), loaderVersionOf(recipe)) : await call<BInstance>('library_create', { name: p.name, minecraft: p.minecraft, loader: fromLoader(p.loader) });
    const jobId = recipe ? await call<string>('pack_replicate', { slug: inst.id, recipe }) : await call<string>('catalog_build', { slug: inst.id, items: shareItemRefs(p.items) });
    return { slug: inst.id, jobId, via: 'build' as const };
  },
  async instance_open_folder({ slug, folder }) {
    await call('open_folder', { slug, folder });
  },
  async instance_delete({ slug }) {
    await call('library_delete', { slug });
  },
  async instance_create_vanilla({ version, loader, loaderVersion }) {
    return instance(await call<BInstance>('library_create', { minecraft: version, loader: fromLoader(loader), loaderVersion: loaderVersion ?? undefined }));
  },
  async minecraft_versions() {
    const v = await call<{ id: string; type: string }[]>('minecraft_versions', { snapshots: false });
    return v.filter((x) => x.type === 'release').map((x) => x.id);
  },
  async loader_version_list({ minecraft, loader }) {
    try {
      // 1.4: { versions, source: 'network'|'cache', fetchedAt }, новые первыми
      const r = await call<{ versions: T.LoaderVersion[] } | T.LoaderVersion[]>('loader_version_list', { minecraft, loader: fromLoader(loader) });
      return Array.isArray(r) ? r : r.versions;
    } catch (e) {
      if (!/unknown|not found|command/i.test(String(e))) throw e;
    }
    // Ядро без списка версий: только новейшая стабильная, она же рекомендуемая
    const r = await call<Partial<Record<Exclude<BLoader, 'vanilla'>, string | null>>>('loader_versions', { minecraft });
    const id = r[fromLoader(loader) as Exclude<BLoader, 'vanilla'>];
    return id ? [{ id, recommended: true, latest: true, stable: true }] : [];
  },
  async instance_set_loader({ slug, loaderVersion, unlink }) {
    // 1.4: ядро само проверяет моды; при fatal (и для сборки из каталога без unlink, и для несуществующей версии)
    // ничего не меняет и отвечает ok=false с message и issues. loader не передаём — остаётся тот же
    const r = await call<{ ok: boolean; message: string; issues: CoreIssue[] }>('library_set_loader', { slug, loaderVersion, unlink: unlink || undefined });
    return { ok: r.ok, message: r.message, verdict: r.issues?.length ? verdictFromCore({ issues: r.issues }) : r.ok ? { level: 'ok', issues: [], checkedAt: Date.now() } : null };
  },
  async memory_preview({ modCount, catalogId }) {
    const p = await call<T.MemPlan>('memory_preview', { modCount, catalogId });
    return { mode: p.mode, heapMb: p.heapMb, needMb: p.needMb, maxHeapMb: p.maxHeapMb, warning: p.warning, minMb: p.minMb ?? null, source: p.source ?? 'mods' };
  },
  async instance_memory_plan({ slug }) {
    const p = await call<T.MemPlan>('memory_plan', { slug });
    return { mode: p.mode, heapMb: p.heapMb, needMb: p.needMb, maxHeapMb: p.maxHeapMb, warning: p.warning, minMb: p.minMb ?? null, source: p.source ?? 'mods' };
  },
  async app_update_result() {
    return await call<T.Commands['app_update_result'][1]>('app_update_result').catch(() => null);
  },
  async app_update_restart() {
    await call('app_update_restart');
  },
  async app_check_update() {
    try {
      return await call<T.AppUpdate>('app_check_update');
    } catch {
      return { current: (await call<{ version: string }>('app_info')).version, latest: null, url: null, configured: false };
    }
  },
  async storage_move({ drive }) {
    const r = await call<{ ok: boolean; root: string; cleanupWarning: string }>('storage_move', { drive });
    if (r.ok) storageRoot = r.root;
    return { ok: r.ok, root: r.root, message: r.cleanupWarning || 'Сборки перенесены, файлы проверены' };
  },
  async instance_add_server({ address, version, loader, loaderVersion }) {
    // Версию и загрузчик называет игрок: ядро пока не спрашивает их у сервера — не обещаем того, чего нет
    const i = await call<BInstance>('library_create', { name: address, minecraft: version, loader: fromLoader(loader), loaderVersion: loaderVersion ?? undefined });
    await call('library_save_settings', { slug: i.id, patch: { server: address } });
    return instance(i);
  },
  async instance_import({ path }) {
    const jobId = await call<string>('install_pack', { source: { kind: 'file', path } });
    const name = path.split(/[\\/]/).pop()!.replace(/\.(mrpack|zip)$/i, '');
    return { slug: jobId, packId: null, name, phrase: 'Ставим из файла', loader: 'Vanilla', version: '—', loaderVersion: null, modCount: null, cover: null, effect: 'none', state: 'installing', progress: 0, error: null, playMinutes: 0, lastPlayed: null, worlds: [], memoryMb: null, favorite: false };
  },

  async install_pack({ id }) {
    const jobId = await call<string>('install_pack', { source: { kind: 'catalog', id } });
    jobByCatalog.set(id, jobId);
  },
  async install_cancel({ id }) {
    await call('install_cancel', { jobId: jobByCatalog.get(id) ?? id });
  },
  install_pause: () => notYet('Пауза загрузок'),
  async installs() {
    return (await call<BInstall[]>('installs_list')).map(progress);
  },

  async launch({ slug, world, force, newWorld }) {
    const server = world && /[.:]/.test(world) ? world : undefined;
    // force — «Запустить всё равно» при fatal. 1.5: world — только ПАПКА существующего мира; новый мир — newWorld
    // (игра откроет главное меню). Окно/полный экран ядро берёт из настроек (gameWindow), launchId приходит в событиях.
    await call('game_launch', {
      slug,
      options: { server, world: server || newWorld ? undefined : (world ?? undefined), ignoreIssues: force || undefined, newWorld: newWorld || undefined },
    });
  },
  async game_state() {
    const g = await call<{ running: null | { slug: string; since: number }; preparing: null | { slug: string; phase: string; done: number; total: number } }>('game_state');
    running = g.running?.slug ?? null;
    if (g.running) return { state: 'running', slug: g.running.slug, startedAt: g.running.since };
    if (g.preparing) return { state: 'preparing', slug: g.preparing.slug, stage: STAGE[g.preparing.phase] ?? g.preparing.phase, progress: g.preparing.total ? g.preparing.done / g.preparing.total : 0, phase: g.preparing.phase, done: g.preparing.done, total: g.preparing.total };
    return { state: 'idle' };
  },
  async game_stop() {
    const g = await call<{ running: unknown; preparing: unknown }>('game_state');
    await call(g.preparing && !g.running ? 'game_cancel' : 'game_stop');
  },

  async worlds_list() {
    const r = await api<unknown>('GET', 'servers');
    const list = Array.isArray(r.data) ? r.data : ((r.data as { servers?: unknown[] })?.servers ?? []);
    return (list as Record<string, unknown>[]).map((s) => ({
      id: String(s.id ?? s.slug ?? s.name),
      name: String(s.name ?? s.title ?? 'Мир VORDA'),
      kind: 'vorda' as const,
      phrase: String(s.phrase ?? s.description ?? '').slice(0, 120),
      address: (s.address ?? s.host ?? null) as string | null,
      packId: (s.packId ?? s.pack ?? null) as string | null,
      cover: (s.image ?? s.cover ?? null) as string | null,
      online: typeof s.online === 'number' ? s.online : null,
      maxOnline: typeof s.maxOnline === 'number' ? s.maxOnline : null,
      since: (s.since ?? null) as string | null,
    }));
  },

  async friends_list() {
    // Сайт (lib/service.mjs, GET friends) отдаёт {items:[…]} — принятые и заявки вместе (status accepted / pending).
    // Раньше здесь ждали массив или {friends} — и на странице «Друзья» было пусто, хотя в профиле друзья есть (27.11).
    const all = friendItems(await api<unknown>('GET', 'friends'));
    // 01.12: аватарки всех из списка (и заявок) — в общий справочник: чат, пати, приглашения берут их оттуда
    for (const f of all) rememberAvatar(String(f.id), avatarUrlOf(f));
    const list = all.filter((f) => !f.status || f.status === 'accepted');
    const out = list.map((f): T.Friend => {
      const pack = (f.packId ?? f.pack ?? null) as string | null;
      const presence = presenceOf(f);
      return {
        id: String(f.id),
        nick: String(f.nickname ?? f.nick ?? f.name ?? 'Игрок'),
        avatar: (AVATARS as string[]).includes(String(f.avatar)) ? (f.avatar as T.AvatarId) : 'traveler',
        // свой аватар — только картинка с сайта по хешу (site/lib/avatars.mjs)
        avatarUrl: typeof f.avatarUrl === 'string' && /^\/api\/avatars\/[0-9a-f]{32}\.png$/.test(f.avatarUrl) ? 'https://playvorda.ru' + f.avatarUrl : null,
        presence,
        activity: activityLabel(f.activity),
        packId: pack,
        joinable: !!(f.joinable ?? (presence === 'playing' && f.server)),
        lastSeen: ts(f.lastSeen as string | null),
        // 'offline' на сайте — вход без лицензии под ником VORDA
        // кого пускает его открытый мир — когда сайт начнёт отдавать (ядро: guests хоста)
        linkGuests: f.linkGuests === 'any' || f.linkGuests === 'licensed' ? f.linkGuests : null,
        playingAs: f.mcType && f.mcName ? { kind: f.mcType === 'microsoft' ? 'microsoft' : f.mcType === 'elyby' ? 'elyby' : 'vorda', name: String(f.mcName) } : null,
      };
    });
    friendPacks = out.filter((f) => f.packId).map((f) => f.packId!);
    return out;
  },
  async friend_requests() {
    // Заявки — те же items со status 'pending'; входящая — если заявку отправил он (requestedBy = его id)
    const r = await api<unknown>('GET', 'friends').catch(() => ({ status: 0, data: null }));
    const items = friendItems(r);
    for (const x of items) rememberAvatar(String(x.id), avatarUrlOf(x));
    return items
      .filter((x) => x.status === 'pending')
      .map((x) => ({
        id: String(x.id),
        nick: String(x.nickname ?? x.nick ?? 'Игрок'),
        avatar: (AVATARS as string[]).includes(String(x.avatar)) ? (x.avatar as T.AvatarId) : 'traveler',
        incoming: x.requestedBy === x.id,
        sentAt: ts(x.createdAt as string) ?? Date.now(),
      }));
  },
  async friend_request_answer({ id, accept }) {
    // Сайт: принять — PUT friends {userId, action:'accept'}, отклонить — DELETE friends {userId}.
    // 29.11: код ответа проверяется — раньше 409/401 тоже показывались как «теперь в друзьях».
    const r = accept ? await api<{ error?: string }>('PUT', 'friends', { userId: id, action: 'accept' }) : await api<{ error?: string }>('DELETE', 'friends', { userId: id });
    if (r.status < 300) return { ok: true as const };
    return { ok: false as const, message: (typeof r.data?.error === 'string' && r.data.error) || (r.status === 401 ? 'Войди в аккаунт VORDA — друзья привязаны к нему.' : 'Сайт VORDA не ответил. Попробуй ещё раз.') };
  },
  async friend_add({ nick }) {
    // 29.11: причину отказа сайта (не найден, уже в друзьях, лимит, нужен вход) — игроку как есть, а не «проверь ник»
    const r = await api<{ error?: string }>('POST', 'friends', { nickname: nick.trim().replace(/^@/, '') });
    if (r.status < 300) return { ok: true, accepted: (r.data as { accepted?: boolean } | null)?.accepted === true };
    const message = typeof r.data?.error === 'string' ? r.data.error : undefined;
    return { ok: false, code: r.status === 429 ? 'rate_limited' : r.status === 0 ? 'offline' : r.status >= 500 ? 'server' : 'nick_invalid',
      message: message ?? (r.status === 401 ? 'Войди в аккаунт VORDA — друзья привязаны к нему.' : undefined) };
  },
  async friend_search({ q }) {
    const query = q.trim().replace(/^@/, '');
    if (!/^[A-Za-z0-9_]{2,16}$/.test(query)) return [];
    const r = await api<{ items?: Record<string, unknown>[] }>('GET', `friends/search?q=${encodeURIComponent(query)}`).catch(() => null);
    const items = r && r.status < 300 && Array.isArray(r.data?.items) ? r.data.items : [];
    return items.map((x) => ({
      id: String(x.id),
      nick: String(x.nickname ?? 'Игрок'),
      avatar: (AVATARS as string[]).includes(String(x.avatar)) ? (x.avatar as T.AvatarId) : 'traveler',
      avatarUrl: typeof x.avatarUrl === 'string' && /^\/api\/avatars\/[0-9a-f]{32}\.png$/.test(x.avatarUrl) ? 'https://playvorda.ru' + x.avatarUrl : null,
      byMinecraft: x.byMinecraft === true,
      friendship: x.friendship === 'accepted' || x.friendship === 'pending' ? x.friendship : null,
      requestedByMe: x.requestedByMe === true,
    }));
  },
  // 29.11: раньше уходило {to, identity} — сайт ждёт userId, адрес мира и packIdentity, приглашение отклонялось (400),
  // а лаунчер всё равно писал «Позвали». Теперь — адрес открытого мира VORDA Link и рецепт сборки: друг без неё соберёт такую же.
  async friend_invite({ friendId, slug }) {
    const [identity, link, recipe] = await Promise.all([
      call<Record<string, unknown> | null>('pack_identity', { slug }).catch(() => null),
      call<{ running: { slug: string } | null; state: { address?: string | null } }>('link_state').catch(() => null),
      call<Record<string, unknown> | null>('pack_invite_recipe', { slug }).catch(() => null),
    ]);
    let address = link?.running?.slug === slug ? (link.state.address ?? null) : null;
    // 29.11: мир ещё не открыт, но игра этой сборки идёт — откроем его друзьям сами (как кнопка «Открыть мир друзьям»)
    if (!address && link?.running?.slug === slug) {
      const o = await call<{ ok?: true; address?: string; error?: string }>('link_open_world', { confirm: true }).catch(() => null);
      address = o?.ok && o.address ? o.address : null;
      if (!address) throw new Error(o?.error ?? 'Не получилось открыть мир друзьям — зайди в одиночный мир и попробуй ещё раз.');
    }
    if (!address) throw new Error('Запусти эту сборку и зайди в мир — лаунчер откроет его друзьям и позовёт их.');
    const r = await api<{ error?: string }>('POST', 'invites', { userId: friendId, address, ...(identity ? { packIdentity: identity } : {}), ...(identity && recipe ? { recipe } : {}) });
    if (r.status >= 300) throw new Error(r.data?.error ?? 'Сайт VORDA не принял приглашение. Попробуй ещё раз.');
  },
  async invite_pack_install({ packId, recipe, name, identity, slug }) {
    // 30.11: своя копия этого друга уже есть — досинхронизировать её с его сборкой (лишнее убрать, недостающее докачать)
    if (slug && recipe && Array.isArray((recipe as { files?: unknown }).files)) {
      if (!((recipe as { files: unknown[] }).files.length)) return { jobId: null, slug };
      return { jobId: await call<string>('pack_replicate', { slug, recipe, prune: true }), slug };
    }
    // Сборка из каталога VORDA — по id; CurseForge/Modrinth — тот же файл; своя — моды по рецепту одним планом ядра.
    if (packId && !/^(local|cf|mr)-/.test(packId)) {
      return { jobId: await call<string>('install_pack', { source: { kind: 'catalog', id: packId } }), slug: null };
    }
    const recipe2 = recipe ?? (packId && !/^(local|cf|mr)-/.test(packId) ? null : recipeFromIdentity(identity));
    const shared = recipe2 ? parseSharedPack('invite', { kind: 'recipe', name, recipe: recipe2 }) : null;
    const cf = /^(cf|mr)-([a-z0-9]{1,20})$/i.exec(packId);
    const cat = shared?.catalog ?? (cf ? { source: cf[1] === 'cf' ? 'curseforge' : 'modrinth', projectId: cf[2], fileId: null } : null);
    if (cat && !shared?.items.length) {
      const source = cat.source === 'curseforge' ? { kind: 'curseforge', projectId: Number(cat.projectId), fileId: cat.fileId ? Number(cat.fileId) : null } : { kind: 'modrinth', projectId: cat.projectId, versionId: cat.fileId };
      return { jobId: await call<string>('install_pack', { source }), slug: null };
    }
    // 30.11: сборка друга без модов (только версия и загрузчик) — просто создаём такую же, собирать нечего
    if (shared && !shared.items.length && !shared.manual && !shared.catalog && shared.minecraft && shared.loader) {
      const inst = await createLike(shared.name, shared.minecraft, fromLoader(shared.loader), loaderVersionOf(recipe2));
      const hostCatalog0 = typeof identity?.catalogId === 'string' ? identity.catalogId : '';
      if (hostCatalog0) rememberFriendPack(hostCatalog0, inst.id);
      return { jobId: null, slug: inst.id };
    }
    if (!shared || (!shared.items.length && !shared.manual)) throw new Error('Друг прислал приглашение без состава сборки. Попроси его нажать «Поделиться сборкой» и открой ссылку — лаунчер соберёт её сам.');
    if (!shared.minecraft || !shared.loader) throw new Error('В приглашении нет версии Minecraft — попроси друга позвать ещё раз.');
    const inst = await createLike(shared.name, shared.minecraft, fromLoader(shared.loader), loaderVersionOf(recipe2));
    // 30.11 (как в 1.x, владелец: «сделай, чтобы работало так же, как в первом»): ровно файлы хозяина — по SHA-1 с Modrinth
    // и по отпечатку с CurseForge (ядро: pack_replicate), а не «те же проекты свежих версий» (там Forge не пускал: mod mismatch)
    const jobId = await call<string>('pack_replicate', { slug: inst.id, recipe: recipe2 });
    const hostCatalog = typeof identity?.catalogId === 'string' ? identity.catalogId : '';
    if (hostCatalog) rememberFriendPack(hostCatalog, inst.id);
    return { jobId, slug: inst.id };
  },
  async friend_join({ friendId, invite }) {
    const p = await api<{ server?: string; slug?: string; identity?: unknown; recipe?: unknown }>('GET', `presence/${friendId}`).catch(() => ({ status: 0, data: null }));
    // 30.11 (владелец: «в старом лаунчере всё работало — посмотри»): 1.x заходил по самому приглашению — адрес мира, паспорт и
    // рецепт сборки лежат в нём. Присутствие на сайте могло опоздать или пустовать — тогда «нет сборки» / «друг не открыл мир»,
    // хотя приглашение полное. Теперь: адрес — из присутствия (свежий порт) или из приглашения; паспорт и рецепт — так же.
    const pd = (p?.data ?? {}) as { server?: string; slug?: string; identity?: unknown; recipe?: unknown };
    const r = { data: { server: pd.server || invite?.address || undefined, slug: pd.slug || '', identity: pd.identity ?? invite?.identity ?? undefined, recipe: pd.recipe ?? invite?.recipe ?? undefined } };
    // 29.11 (владелец: «Друг сейчас не в открытом мире» — «должно быть всё автоматически»): мира нет — просим друга
    // позвать: ему приходит сообщение, он жмёт «Позвать друзей» (мир откроется сам), у нас всплывает приглашение.
    if (!r.data.server) {
      const asked = await api('POST', 'messages', { to: friendId, text: 'Хочу к тебе в мир! Нажми «Позвать друзей» в лаунчере — мир откроется сам, и я сразу зайду.' }).then((x) => x.status < 300).catch(() => false);
      throw asked ? 'Друг пока не открыл мир — попросили его позвать тебя. Как позовёт, нажми «Принять» — зайдёшь сразу.' : 'Друг сейчас не в открытом мире. Попроси его нажать «Позвать друзей» в лаунчере.';
    }
    // 29.11: своя сборка гостя ищется по «паспорту» (logic/friendPack.ts), а не по имени папки хозяина.
    const want = r.data.identity && typeof r.data.identity === 'object' ? (r.data.identity as PackIdentity) : null;
    // 30.11 (обращение №5, «r.map is not a function» у гостя): ядро отдаёт {instances: […]}, а не массив — вход к другу
    // (по приглашению и «Присоединиться») падал здесь всегда, игра даже не запускалась.
    const lib = await call<{ instances?: BInstance[] }>('library_list').then((s) => (Array.isArray(s?.instances) ? s.instances : [])).catch(() => [] as BInstance[]);
    const pick = await pickFriendPack(want, r.data.slug, lib.map((i) => ({ slug: i.id, minecraft: i.minecraft, name: i.name })), (slug) => call<PackIdentity | null>('pack_identity', { slug }), rememberedFriendPacks(), (slug) => call<string[]>('pack_mods', { slug }), r.data.recipe ?? null, invite?.trust ?? null);
    // своя копия этого друга есть, но его моды поменялись — досинхронизировать её (interface → invite_pack_install со slug)
    if (pick?.sync) throw Object.assign(new Error('Обновляем сборку друга до его версии…'), { code: 'no_pack', pack: { identity: want, recipe: r.data.recipe ?? null, name: want?.name ?? null, slug: pick.slug } });
    // 30.11: сборки нет — вместе с отказом отдаём, из чего её собрать (рецепт хозяина из присутствия): интерфейс соберёт и зайдёт
    if (!pick) throw Object.assign(new Error(`У тебя нет сборки друга${want?.name ? ` «${want.name}»` : ''}. Попроси его позвать тебя — лаунчер соберёт её сам — или нажать «Поделиться сборкой».`), { code: 'no_pack', pack: { identity: want, recipe: r.data.recipe ?? recipeFromIdentity(want) ?? recipeFromIdentity(identityFromSlug(r.data.slug)), name: want?.name ?? null } });
    // 03.12 (пати, B4): у меня уже идёт Minecraft. Та же сборка — ядро берёт гостевой тикет и просит мод VORDA Link 1.0.4+
    // зайти без перезапуска (игрок не в мире). Другая сборка, игрок в мире, старый мод, нет ответа — `game_running`:
    // интерфейс закрывает игру и зовёт friend_join снова (обычный запуск с входом).
    const g = await call<{ running?: { slug?: string } | null; preparing?: unknown } | null>('game_state').catch(() => null);
    if (g?.running || g?.preparing) {
      const same = !g.preparing && g.running?.slug === pick.slug && !!r.data.server;
      if (same && (await call<boolean>('game_join_running', { slug: pick.slug, server: r.data.server, linkHost: friendId }))) return { slug: pick.slug, live: true };
      throw Object.assign(new Error('Чтобы зайти к другу, Minecraft нужно перезапустить.'), { code: 'game_running' });
    }
    // 1.6: linkHost — id хозяина мира; ядро берёт гостевой тикет VORDA Link до запуска игры. Строгая сверка — только у точной.
    await call('game_launch', { slug: pick.slug, options: { server: r.data.server, linkHost: friendId, expectedIdentity: pick.exact ? want ?? undefined : undefined } });
    return { slug: pick.slug };
  },
  async friend_report({ friendId, reason }) {
    await api('POST', 'safety/reports', { userId: friendId, reason });
  },
  // Сверка с 1.x (29.11): «Удалить из друзей» и «Заблокировать» были в 1.x (friends.mjs, safety.mjs), в 2.0 пропали.
  // Сайт: DELETE friends {userId}; POST safety/blocks {userId} (site/lib/safety.mjs). Отказ сайта — игроку как есть.
  async friend_remove({ friendId }) {
    const r = await api<{ error?: string }>('DELETE', 'friends', { userId: friendId });
    if (r.status >= 300) throw (typeof r.data?.error === 'string' && r.data.error) || 'Сайт VORDA не ответил. Попробуй ещё раз.';
  },
  async friend_block({ friendId }) {
    const r = await api<{ error?: string }>('POST', 'safety/blocks', { userId: friendId });
    if (r.status >= 300) throw (typeof r.data?.error === 'string' && r.data.error) || 'Сайт VORDA не ответил. Попробуй ещё раз.';
  },
  // 28.11 (проверка прода, site-release): сайт принимает ответ на приглашение как PUT invites {id, action}
  // (site/lib/service.mjs, так же game_bridge.rs). Прежний POST invites/<id> ядро отклоняло белым списком — кнопки молчали.
  async world_guests() {
    const l = await call<{ state?: { inWorld?: unknown } } | null>('link_state').catch(() => null);
    return Array.isArray(l?.state?.inWorld) ? (l.state.inWorld as unknown[]).filter((n): n is string => typeof n === 'string') : [];
  },
  // 04.12 (friends-v2): лента друзей и «Попросить приглашение» — site/lib/friends-feed.mjs
  async friends_feed({ before, kind, limit }) {
    const qs = new URLSearchParams({ limit: String(Math.max(1, Math.min(30, limit ?? 20))), ...(kind && kind !== 'all' ? { kind } : {}), ...(before ? { before } : {}) });
    const r = await api<unknown>('GET', `feed?${qs.toString()}`);
    if (r.status >= 300) throw new Error('Лента друзей сейчас недоступна.');
    return feedOf(r);
  },
  async feed_react({ id, kind, on }) {
    const r = await api<{ reactions?: unknown; mine?: unknown; error?: string }>('POST', 'feed/react', { id, kind, on });
    if (r.status >= 300) throw new Error((typeof r.data?.error === 'string' && r.data.error) || 'Реакция не сохранилась.');
    return { reactions: reactionsOf(r.data?.reactions), mine: mineOf(r.data?.mine) };
  },
  async invite_ask({ friendId }) {
    const r = await api<{ error?: string }>('POST', 'invites/ask', { userId: friendId }).catch(() => ({ status: 0, data: null as { error?: string } | null }));
    if (r.status > 0 && r.status < 300) return { ok: true as const };
    // старый сайт без invites/ask (до выкладки) — просьба уходит сообщением, как раньше в friend_join
    if (r.status === 404 && !r.data?.error?.includes('друг')) {
      const sent = await api('POST', 'messages', { to: friendId, text: 'Позови меня к себе в мир! Нажми «Позвать» у моего ника в «Друзьях» — приглашение придёт сразу.' }).then((x) => x.status < 300).catch(() => false);
      if (sent) return { ok: true as const };
    }
    return { ok: false as const, message: (typeof r.data?.error === 'string' && r.data.error) || (r.status === 0 ? 'Нет связи с сайтом VORDA — попробуй через минуту.' : 'Не получилось попросить приглашение.') };
  },
  // 06.12 (friends-v2): карточки и профиль друга, стена — site/lib/friend-card.mjs, profile-social.mjs
  async skin_publish(body) {
    const r = body ? await api<{ skin?: { hash?: string } }>('PUT', 'profile/skin', body).catch(() => null) : await api('DELETE', 'profile/skin', {}).catch(() => null);
    if (!r || r.status >= 300) throw new Error('Скин не отправился.');
    const hash = (r.data as { skin?: { hash?: string } } | null)?.skin?.hash;
    return typeof hash === 'string' ? { hash } : null;
  },
  async friends_cards() {
    const r = await api<unknown>('GET', 'friends/cards').catch(() => null);
    return r && r.status < 300 ? cardsOf(r) : [];
  },
  async friend_profile({ id }) {
    const r = await api<{ error?: string }>('GET', `profile/card/${encodeURIComponent(id)}`);
    const p = r.status < 300 ? friendProfileOf(r) : null;
    if (!p) throw new Error((typeof r.data?.error === 'string' && r.data.error) || 'Профиль не загрузился.');
    return p;
  },
  async wall_list({ nick, before }) {
    const r = await api<{ error?: string }>('GET', `profile/comments/${encodeURIComponent(nick)}${before ? '?before=' + encodeURIComponent(before) : ''}`);
    if (r.status >= 300) throw new Error((typeof r.data?.error === 'string' && r.data.error) || 'Стена не загрузилась.');
    return wallOf(r);
  },
  async wall_post({ nick, text }) {
    const r = await api<{ error?: string; comment?: Record<string, unknown> }>('POST', `profile/comments/${encodeURIComponent(nick)}`, { text }).catch(() => ({ status: 0, data: null as { error?: string; comment?: Record<string, unknown> } | null }));
    if (r.status > 0 && r.status < 300 && r.data?.comment) return { ok: true as const, comment: wallCommentOf(r.data.comment) };
    return { ok: false as const, message: (typeof r.data?.error === 'string' && r.data.error) || (r.status === 0 ? 'Нет связи с сайтом VORDA — попробуй через минуту.' : 'Комментарий не отправился.') };
  },
  async wall_delete({ nick, id }) {
    const r = await api<{ error?: string }>('DELETE', `profile/comments/${encodeURIComponent(nick)}/${encodeURIComponent(id)}`, {});
    if (r.status >= 300) throw new Error((typeof r.data?.error === 'string' && r.data.error) || 'Не получилось удалить.');
  },
  async wall_report({ commentId, reason }) {
    const r = await api<{ error?: string }>('POST', 'safety/reports', { reason, place: 'profile', commentId });
    if (r.status >= 300) throw new Error((typeof r.data?.error === 'string' && r.data.error) || 'Жалоба не отправилась.');
  },
  async invite_ask_dismiss({ friendId }) {
    await api('DELETE', 'invites/ask', { userId: friendId }).catch(() => null);
  },
  async invites_outgoing() {
    const r = await api<{ outgoing?: Record<string, unknown>[] }>('GET', 'invites').catch(() => null);
    const list = Array.isArray(r?.data?.outgoing) ? r.data.outgoing : [];
    const ok = ['pending', 'accepted', 'declined', 'expired', 'failed'] as const;
    return list
      .map((x) => ({ to: String(x.toUser ?? x.to_user ?? ''), status: (ok as readonly string[]).includes(String(x.status)) ? (x.status as (typeof ok)[number]) : 'expired', at: Date.parse(String(x.createdAt ?? x.created_at ?? '')) || 0 }))
      .filter((x) => x.to && x.at);
  },
  async invite_fail({ id }) {
    await api('PUT', 'invites', { id, action: 'fail' }).catch(() => null);
  },
  async invite_answer({ id, accept }) {
    // истёкшее (410) или уже обработанное (409) приглашение не мешает зайти к другу — вход идёт через VORDA Link
    await api('PUT', 'invites', { id, action: accept ? 'accept' : 'decline' }).catch(() => null);
  },
  // Сайт отдаёт {items, mine}, а не массив — «Поиск пати» был всегда пустым
  async party_lobbies() {
    const r = await api<unknown>('GET', 'lobbies');
    const d = r.data as { items?: unknown } | unknown[] | null;
    const raw = (Array.isArray(d) ? d : Array.isArray((d as { items?: unknown })?.items) ? (d as { items: unknown[] }).items : []) as Record<string, unknown>[];
    return raw.map(lobbyOf).filter((l): l is T.Lobby => !!l);
  },
  async party_join({ id }) {
    const r = await api<{ error?: string }>('POST', `lobbies/${encodeURIComponent(id)}/join`, {});
    if (r.status >= 300) throw new Error(r.data?.error ?? 'Не получилось вступить в пати.');
  },
  async party_lobby_mine() {
    const r = await api<{ mine?: string | null }>('GET', 'lobbies');
    return r.status < 300 ? (r.data?.mine ?? null) : null;
  },
  async party_lobby_get({ id }) {
    const r = await api<{ lobby?: Record<string, unknown>; error?: string }>('GET', `lobbies/${encodeURIComponent(id)}`);
    if (r.status >= 300 || !r.data?.lobby) throw new Error(r.data?.error ?? 'Пати уже закрыто.');
    return lobbyRoomOf(r.data.lobby);
  },
  async party_lobby_say({ id, text }) {
    const r = await api<{ lobby?: Record<string, unknown>; error?: string }>('POST', `lobbies/${encodeURIComponent(id)}/message`, { text });
    if (r.status >= 300 || !r.data?.lobby) throw new Error(r.data?.error ?? 'Сообщение не отправилось.');
    return lobbyRoomOf(r.data.lobby);
  },
  async party_lobby_leave({ id }) {
    await api('POST', `lobbies/${encodeURIComponent(id)}/leave`, {});
  },

  async profile_get() {
    const [u, p, s, w] = await Promise.all([
      call<BUser | null>('account_get', { verify: false }),
      api<Record<string, unknown>>('GET', 'profile').catch(() => null),
      api<Record<string, unknown>>('GET', 'streak').catch(() => null),
      // баланс игрока — hosting/balance (копейки; /api/wallet на сайте — админский, отвечал 404 на каждом открытии профиля)
      api<Record<string, unknown>>('GET', 'hosting/balance').catch(() => null),
    ]);
    const acc = account(u ?? { id: '', nickname: 'Игрок', avatar: null, email: null });
    acc.level = Number(p?.data?.level ?? 0);
    return {
      account: acc,
      streakDays: Number(s?.data?.days ?? 0),
      streakBest: Number(s?.data?.best ?? 0),
      wordBalance: w && w.status < 300 ? Math.floor(Number((w.data?.balance as { total?: unknown } | undefined)?.total ?? 0) / 100) : 0,
      achievements: ((p?.data?.achievements as T.Achievement[] | undefined) ?? []).map((a) => ({ ...a, progress: a.progress ?? null })),
    };
  },
  async profile_set_avatar({ avatar }) {
    await api('PUT', 'profile', { avatar });
    return h.profile_get(undefined as never);
  },
  async quests_week() {
    const r = await api<unknown>('GET', 'quests');
    return (Array.isArray(r.data) ? r.data : []) as T.Quest[];
  },
  async cosmetics() {
    const r = await api<unknown>('GET', 'cosmetics');
    return (Array.isArray(r.data) ? r.data : []) as T.CosmeticItem[];
  },
  async cosmetics_equip({ id }) {
    await api('PUT', 'cosmetics/equipped', { id });
  },

  async ai_ask({ message, slug, history, mode, hints }) {
    const actions: T.AiAction[] = [];
    const m = message.toLowerCase();
    // Действия берём из ядра: план памяти и разбор краша — это настоящие данные, не догадки
    if (slug && /памят|лаг|тормоз|фриз|fps|фпс/.test(m)) {
      const plan = await call<{ heapMb: number; needMb: number; maxHeapMb: number }>('memory_plan', { slug }).catch(() => null);
      if (plan && plan.heapMb < plan.needMb) actions.push(fixToAction({ type: 'set-memory', mb: Math.min(plan.needMb, plan.maxHeapMb) }, slug));
    }
    if (slug && /краш|вылет|ошибк|не запуск/.test(m)) {
      const c = await call<BCrash | null>('crash_analyze', { slug }).catch(() => null);
      c?.diagnoses[0]?.actions.forEach((f) => actions.push(fixToAction(f, slug)));
    }
    // Запрос — по ai/BLOCKS.md: mode + question + context (строка JSON состояния лаунчера, ai/LAUNCHER-AI.md §2) + history
    const inst = slug ? await call<BInstance>('library_get', { slug }).catch(() => null) : null;
    // L11: ИИ советует по реальным файлам — список модов с зависимостями, проблемы проверки и журнал вылета.
    // Сервер пропускает кнопки с файлом только из этого списка (launcherModFiles), так что выдумать файл ИИ не может.
    const [mods, verify, last, crashLog] = slug
      ? await Promise.all([
          call<{ file: string; enabled: boolean; depends: string[]; modId: string | null; version?: string | null }[]>('content_list', { slug, kind: 'mods' }).catch(() => []),
          inst?.verify && inst.verify.verdict !== 'ok' ? call<{ issues: CoreIssue[] }>('content_verify', { slug }).catch(() => null) : Promise.resolve(null),
          mode === 'crash' ? call<{ title?: string; code?: number; at?: string } | null>('crash_last', { slug }).catch(() => null) : Promise.resolve(null),
          mode === 'crash' ? call<string>('logs_read', { slug, file: 'crash' }).catch(() => '') : Promise.resolve(''),
        ])
      : [[], null, null, ''];
    const context = JSON.stringify({
      vordaLauncher: 1,
      screen: mode === 'crash' ? 'crash' : inst ? 'pack' : 'home',
      pack: inst
        ? {
            name: inst.name,
            minecraft: inst.minecraft ?? '',
            loader: inst.loader ?? 'vanilla',
            loaderVersion: inst.loaderVersion ?? undefined,
            modCount: inst.modCount,
            verdict: inst.verify?.verdict,
            issues: verify?.issues?.slice(0, 25),
            mods: mods.slice(0, 400).map((x) => ({ file: x.file, modId: x.modId ?? undefined, version: x.version ?? undefined, enabled: x.enabled, depends: x.depends?.slice(0, 6) })),
          }
        : undefined,
      lastCrash: last ? { pack: inst?.name, reason: last.title, exitCode: last.code, at: last.at, log: (crashLog || '').slice(-40_000) || undefined } : undefined,
      // Подбор «во что поиграть»: ПК, установленные сборки, друзья в сети (без ников) — сайт выбирает сборки под них
      pc: hints?.pc,
      library: hints?.library?.slice(0, 40),
      friends: hints?.friends,
    });
    const r = await api<{ text?: string; reply?: string; ui?: unknown }>('POST', 'assistant', { mode: mode ?? 'chat', question: message, context, history: (history ?? []).slice(-10) });
    return {
      text: r.data?.text ?? r.data?.reply ?? 'VORDA AI сейчас не ответил. Попробуй ещё раз или напиши во вкладку «Обращение».',
      actions,
      ui: r.data?.ui,
    };
  },
  async ai_full_pack({ request }) {
    const r = await api<{ result?: { mods?: { name?: string; slug?: string; why?: string }[] }; error?: string }>('POST', 'assistant', { mode: 'build', question: request, context: '', history: [] });
    if (r.status >= 400 || !r.data?.result) throw new Error(r.data?.error ?? 'VORDA AI сейчас не ответил.');
    const mods = (r.data.result.mods ?? []).filter((m) => typeof m?.name === 'string' && m.name).map((m) => ({ name: String(m.name), slug: typeof m.slug === 'string' ? m.slug : '', why: typeof m.why === 'string' ? m.why : '' }));
    return { mods };
  },
  async ai_apply({ action }) {
    const p = action.payload as { slug: string; fix?: BFix; folder?: T.Folder };
    if (action.kind === 'open_folder') {
      await call('open_folder', { slug: p.slug, folder: p.folder ?? 'logs' });
      return { ok: true, message: 'Папка открыта.', undoToken: null };
    }
    if (p.fix?.type === 'set-memory') {
      const before = await call<{ memoryMode: string; memoryMb: number }>('library_settings', { slug: p.slug });
      await call('library_save_settings', { slug: p.slug, patch: { memoryMode: 'manual', memoryMb: p.fix.mb } });
      const token = 'mem-' + Date.now();
      settingsUndo.set(token, () => call('library_save_settings', { slug: p.slug, patch: before }));
      return { ok: true, message: `Готово: ${Math.round(p.fix.mb / 1024)} ГБ для этой сборки.`, undoToken: token };
    }
    if (p.fix) {
      const r = await call<{ ok: boolean; message: string; undoId: string | null }>('crash_fix', { slug: p.slug, action: p.fix });
      return { ok: r.ok, message: r.message, undoToken: r.undoId };
    }
    return { ok: false, message: 'Это действие пока нельзя выполнить автоматически.', undoToken: null };
  },
  async ai_undo({ token }) {
    const local = settingsUndo.get(token);
    if (local) {
      await local();
      settingsUndo.delete(token);
    } else await call('crash_undo', { undoId: token });
    return { ok: true, message: 'Вернул как было.', undoToken: null };
  },
  async crash_last(a) {
    // 1.5: только этой сборки и только свежий (30 мин)
    const c = await call<BCrash | null>('crash_last', a && a.slug ? { slug: a.slug } : {});
    if (!c) return null;
    const d = c.diagnoses[0];
    const inst = await call<BInstance>('library_get', { slug: c.slug }).catch(() => null);
    return { slug: c.slug, packName: inst?.name ?? c.slug, title: d?.title ?? c.title, at: ts(c.at) ?? Date.now(), summary: c.title, cause: d?.explain ?? 'В журнале нет строки с явной ошибкой. «Исправить с VORDA AI» прочитает журнал целиком и предложит шаги.', fixes: (d?.actions ?? []).map((f) => fixToAction(f, c.slug)) };
  },
  async crash_report_send({ slug }) {
    // 29.11: до этого 2.0 не присылал команде ни одного отчёта о вылете (crash_send.rs)
    const body = await call<Record<string, unknown> | null>('crash_report_payload', { slug });
    if (!body) throw new Error('Отчёт о вылете уже устарел — запусти сборку и, если она снова упадёт, отправь сразу.');
    const r = await api<{ id?: string; queued?: boolean }>('POST', 'support/crash-report', body);
    return { id: String(r.data?.id ?? '—'), queued: !!r.data?.queued };
  },
  async support_ticket({ subject, text, attachLogs, slug }) {
    // Сборку и хвост логов прикладываем сами — чтобы поддержке не спрашивать «какая сборка?»
    const inst = slug ? await call<BInstance>('library_get', { slug }).catch(() => null) : null;
    const logs = attachLogs && slug ? await call<string>('logs_read', { slug, file: 'latest' }).catch(() => '') : '';
    const r = await api<{ id?: string }>('POST', 'support/message', { subject, text, attachLogs, pack: inst?.name ?? null, packId: inst?.catalogId ?? null, minecraft: inst?.minecraft ?? null, loader: inst?.loader ?? null, modCount: inst?.modCount ?? null, log: logs.slice(-60_000) });
    return { id: String(r.data?.id ?? '—') };
  },

  // В контракте 1.0 нет ленты уведомлений: она собирается из событий ядра
  async notifications_list() {
    return [];
  },
  async notifications_read() {},

  async window_action({ action }) {
    await call('window_action', { action });
  },
  async window_fullscreen({ on }) {
    return call<boolean>('set_fullscreen', { on });
  },

  // Волна 3: команды ядра ещё в работе — зовём их, а если ядро их не знает, говорим честно
  ai_fix_plan: (a) => fixPlan(a.slug, a.fromCrash),
  async ai_fix_apply({ slug, planId }) {
    const p = fixPlans.get(planId);
    if (!p) throw new Error('План устарел — построй его заново.');
    fixRun = { slug, planId, ids: p.ui.steps.map((s) => s.id) };
    try {
      const r = await call<FixReportCore>('pack_fix_plan_apply', { slug, plan: p.core });
      return fixResult(r, slug, p.ui.steps.map((s) => s.id), p.fallbacks);
    } finally {
      fixRun = null;
    }
  },
  async ai_fix_fallback({ slug, planId, stepIds }) {
    const p = fixPlans.get(planId);
    if (!p) throw new Error('План устарел — построй его заново.');
    const fbs = stepIds.map((id) => p.fallbacks.get(id)).filter((x): x is CoreFallback => !!x);
    if (!fbs.length) throw new Error('Запасного варианта нет — разберём в чате.');
    fixRun = { slug, planId, ids: stepIds };
    try {
      const r = await call<FixReportCore>('pack_fix_plan_apply', { slug, plan: { schemaVersion: 1, summary: 'Запасной вариант', steps: fbs.map((f) => f.core) } });
      return fixResult(r, slug, stepIds, new Map());
    } finally {
      fixRun = null;
    }
  },
  async ai_fix_undo({ slug }) {
    await call<string>('pack_fix_undo', { slug });
    return { ok: true, message: 'Вернули сборку как было до исправления.' };
  },
  // 1.5: ядро хранит только снимок для отката; какой уровень применён и когда — помнит интерфейс
  pack_optimize_state: async ({ slug }) => localGet<T.OptimizeState>('opt:' + slug, { applied: null, at: null, report: null }),
  async pack_optimize({ slug, level, disableHeavy }) {
    const r = await call<Omit<T.OptimizeReport, 'verdict'> & { verdict: T.Verdict['level']; issues: CoreIssue[] }>('pack_optimize', { slug, level, disableHeavy });
    const report: T.OptimizeReport = { ...r, level, verdict: verdictFromCore({ issues: r.issues }) };
    localSet('opt:' + slug, { applied: level, at: Date.now(), report });
    return report;
  },
  async pack_optimize_undo({ slug }) {
    await call<string>('pack_optimize_undo', { slug });
    localSet('opt:' + slug, { applied: null, at: null, report: null });
    return { ok: true, message: 'Вернули сборку как было до оптимизации.' };
  },
  party_current: () => wave3<T.Party | null>('party_current', {}, 'Пати').then(partyView).catch(() => null),
  party_create: (a) => wave3<T.Party>('party_create', a, 'Пати с друзьями').then((p) => partyView(p)!),
  party_invite: (a) => wave3<T.Party>('party_invite', a, 'Пати с друзьями').then((p) => partyView(p)!),
  party_add_members: (a) => wave3<T.Party>('party_add_members', a, 'Пати с друзьями').then((p) => partyView(p)!),
  party_start: (a) => wave3('party_start', a, 'Пати с друзьями'),
  // 01.12 («Поиск пати»: своё пати не видно): пати публикуется лобби сайта — ответ {lobby} в форме комнаты
  async lobby_create(a) {
    const r = await api<{ lobby?: Record<string, unknown>; error?: string }>('POST', 'lobbies', a);
    if (r.status >= 300 || !r.data?.lobby) throw new Error(r.data?.error ?? 'Не получилось показать пати в «Поиске пати».');
    return lobbyRoomOf(r.data.lobby);
  },
  async lobby_beat({ id, status }) {
    const r = await api<{ lobby?: Record<string, unknown>; error?: string }>('POST', `lobbies/${encodeURIComponent(id)}/beat`, { status });
    if (r.status === 404 || r.status === 403) return null;
    if (r.status >= 300 || !r.data?.lobby) throw new Error(r.data?.error ?? 'Сайт VORDA не ответил.');
    return lobbyRoomOf(r.data.lobby);
  },
  async lobby_close({ id }) {
    await api('POST', `lobbies/${encodeURIComponent(id)}/leave`, {}).catch(() => null);
  },
  party_leave: (a) => wave3('party_leave', a, 'Пати с друзьями'),
  async set_window_size({ size }) {
    await call('set_window_size', { size });
  },
  async set_sleep({ sleeping }) {
    await call('set_idle', { idle: sleeping });
  },
  async open_url({ url }) {
    await call('open_external', { url });
  },
};

let friendPacks: string[] = [];

/**
 * Сообщает сайту, чем игрок сейчас заходит в игру (видно друзьям), — только тип, ник и UUID, без токенов.
 * `POST /api/account/minecraft`: microsoft | elyby (ник и UUID) или offline (ник VORDA берёт сайт). Ответ не важен:
 * сайт без типа 'elyby' вернёт 400 — это не ошибка входа, поэтому всё молча.
 */
function syncPlayingAs(a: T.GameAccount) {
  const body = a.kind === 'offline' ? { type: 'offline' } : { type: a.kind, name: a.name, uuid: a.uuid };
  void call('vorda_api', { method: 'POST', route: 'account/minecraft', body }).catch(() => {});
}

function gameAccounts(r: BGameAccounts): T.GameAccount[] {
  const stale = new Set(r.stale ?? []);
  return r.accounts.map((a) => ({
    id: a.id,
    kind: a.type,
    name: a.name,
    uuid: a.uuid,
    skinUrl: a.skin,
    slim: a.slim ?? false,
    capeUrl: a.cape ?? null,
    active: a.id === r.selectedId,
    stale: stale.has(a.id),
  }));
}

// Тихая строка статуса: ядро само повторяет и уходит на зеркало, интерфейс только сообщает
const lastActive = new Map<string, number>();
let viaMirror = false;
let mirrorCheckedAt = 0;
function quietNote(p: BInstall): string | null {
  const now = Date.now();
  if (p.speedBps > 0 || !lastActive.has(p.jobId)) lastActive.set(p.jobId, now);
  if (now - mirrorCheckedAt > 15_000 && (p.speedBps === 0 || viaMirror)) {
    mirrorCheckedAt = now;
    void call<{ viaMirror: boolean }>('download_status').then((s) => (viaMirror = s.viaMirror), () => {});
  }
  if (viaMirror) return 'Качаем через зеркало VORDA — сервер Mojang отвечал медленно';
  if (now - (lastActive.get(p.jobId) ?? now) > 8000) return 'Сервер отвечает медленно — лаунчер повторяет сам, уже скачанное сохраняется';
  return null;
}

function progress(p: BInstall): T.InstallProgress {
  const frac = p.bytesTotal ? p.bytesDone / p.bytesTotal : p.total ? p.done / p.total : 0;
  if (p.slug) jobsBySlug.set(p.slug, frac);
  return { id: p.catalogId ?? p.slug ?? p.jobId, jobId: p.jobId, slug: p.slug ?? null, name: p.title, progress: Math.min(1, frac), speedKbs: p.speedBps ? Math.round(p.speedBps / 1024) : null, stage: STAGE[p.stage] ?? p.stage, paused: false, done: p.stage === 'done', error: null, note: quietNote(p) };
}

/* ---------- События ---------- */
type EvMap = { [E in keyof T.Events]: (cb: (p: T.Events[E]) => void) => Promise<() => void> };
const ev: EvMap = {
  'install-progress': async (cb) => {
    const a = await listen<BInstall>('vorda:install-progress', (e) => cb(progress(e.payload)));
    const b = await listen<{ jobId: string; ok: boolean; slug: string | null; catalogId: string | null; error: string | null; canceled: boolean; verify?: { issues: CoreIssue[]; verdict: T.Verdict['level']; checkedAt: string } }>('vorda:install-done', (e) => {
      const d = e.payload;
      if (d.slug) jobsBySlug.delete(d.slug);
      lastActive.delete(d.jobId);
      cb({ id: d.catalogId ?? d.slug ?? d.jobId, jobId: d.jobId, slug: d.slug, name: '', progress: 1, speedKbs: null, stage: 'Готово', paused: false, done: true, error: d.canceled ? 'cancelled' : d.error, note: null, verdict: d.verify ? verdictFromCore(d.verify) : null });
    });
    return () => (a(), b());
  },
  'game-state': async (cb) =>
    listen<BGameEvent>('vorda:game', (e) => {
      const g = e.payload;
      if (g.phase === 'running') {
        running = g.slug;
        // BRIDGE 1.7: сообщение FPS-бустера при запуске («включится со следующего запуска…», «выключен: игра упала…»)
        cb({ state: 'running', slug: g.slug, startedAt: g.since ?? Date.now(), launchId: g.launchId, notice: g.notice ?? null });
      } else if (g.phase === 'closed') {
        running = null;
        cb(g.crash ? { state: 'crashed', slug: g.slug, summary: g.crash.title, launchId: g.launchId } : { state: 'idle' });
      } else if (g.phase === 'failed' && g.reason === 'canceled') {
        // L19: игрок сам отменил запуск — не ошибка и не вылет
        running = null;
        cb({ state: 'idle' });
      } else if (g.phase === 'failed') {
        running = null;
        // reason 'mods' — сборка не стартует из-за набора модов: отдельный экран, а не общий краш
        cb({
          state: 'crashed',
          slug: g.slug,
          summary: g.error ?? (g.issues?.[0]?.detail || 'Игра не запустилась'),
          reason: g.reason === 'mods' || g.reason === 'java' || g.reason === 'opengl' || g.reason === 'download' ? g.reason : 'other',
          verdict: g.issues?.length ? verdictFromCore({ issues: g.issues }) : undefined,
          launchId: g.launchId,
        });
      } else cb({ state: 'preparing', slug: g.slug, stage: STAGE[g.phase] ?? g.phase, progress: g.total ? (g.done ?? 0) / g.total : 0, launchId: g.launchId, phase: g.phase, done: g.done, total: g.total, bytes: g.bytes, bytesTotal: g.bytesTotal });
    }),
  // Пульс сборки: поле pulse в vorda:game (closed) — игра тормозила. Только во внутренней сборке (VITE_VORDA_PULSE=1)
  pulse: async (cb) =>
    import.meta.env.VITE_VORDA_PULSE === '1'
      ? listen<BGameEvent>('vorda:game', (e) => {
          const p = pulseFromGame(e.payload);
          if (p) cb(p);
        })
      : () => {},
  // Приглашения от друзей (сверка с 1.x, 29.11): раньше подписка была пустой — «Позвать» доходило только в игру через Nexus.
  // Приглашение живёт 30 с (site/lib/service.mjs), поэтому опрос GET invites раз в 8 с; каждое показываем один раз.
  // 30.11 (обращение №5): опрашиваем и при скрытом окне (игра идёт, лаунчер в трее) — раньше здесь стоял пропуск «покажет
  // Nexus», а Nexus теперь не у всех. Скрыто — ядро мигает в панели задач и пишет приглашение в чат игры (мод VORDA Link).
  invite: async (cb) => {
    const seen = new Set<string>();
    let busy = false;
    const tick = async () => {
      if (busy) return;
      busy = true;
      try {
        const raw = await api<unknown>('GET', 'invites').catch(() => null);
        // 04.12: просьбы друзей позвать их (asks) — из того же ответа, без второго запроса
        for (const a of asksOf(raw)) {
          const k = a.from.id + ':' + a.at;
          if (seenAsks.has(k)) continue;
          seenAsks.add(k);
          for (const l of askListeners) l(a);
        }
        for (const i of invitesOf(raw)) {
          if (seen.has(i.id)) continue;
          seen.add(i.id);
          cb(i);
          if (document.hidden) void call('invite_notify', { nick: i.from.nick, pack: i.packName ?? null }).catch(() => null);
        }
      } finally {
        busy = false;
      }
    };
    const t = setInterval(() => void tick(), 8000);
    void tick();
    return () => clearInterval(t);
  },
  'invite-ask': async (cb) => {
    askListeners.add(cb);
    return () => void askListeners.delete(cb);
  },
  notification: async () => () => {},
  'library-changed': async (cb) => listen('vorda:library-changed', () => void libraryList().then(cb)),
  update: async (cb) => listen<T.AppUpdate>('vorda:update', (e) => cb(e.payload)),
  // 1.5: прогресс исправления — vorda:job kind 'fix' (done из total шагов плана)
  'fix-progress': async (cb) =>
    listen<BJob>('vorda:job', (e) => {
      const j = e.payload;
      if (j.kind !== 'fix' || !fixRun || j.slug !== fixRun.slug) return;
      fixRun.ids.forEach((id, k) => {
        const state = k < j.done || j.finished ? (j.error && k === j.done ? 'failed' : 'done') : k === j.done ? 'running' : null;
        if (state) cb({ planId: fixRun!.planId, stepId: id, state });
      });
    }),
  'pack-job': async (cb) =>
    listen<BJob>('vorda:job', (e) => {
      const j = e.payload;
      if (j.kind === 'optimize' || j.kind === 'fix') cb({ slug: j.slug, kind: j.kind, step: j.step ?? null, done: j.done, total: j.total, finished: j.finished });
    }),
  party: async (cb) => listen<T.Party | null>('vorda:party', (e) => cb(partyView(e.payload))),
  'deep-link': async (cb) => listen<T.DeepLink>('vorda:deep-link', (e) => cb(e.payload)),
  challenge: async (cb) => listen<T.ChallengeRunState>('vorda:challenge', (e) => cb(e.payload)),
  quest: async (cb) => listen<T.QuestRun>('vorda:quest', (e) => e.payload && cb(e.payload)),
  trial: async (cb) => listen<T.TrialRun>('vorda:trial', (e) => e.payload && cb(e.payload)),
  // баланс вордов поменялся (ядро: vorda:wallet {balance?}); старое ядро событие не шлёт — тогда шапка обновляется
  // по возврату в окно после оплаты и после выхода из игры (state/wallet.svelte.ts)
  wallet: async (cb) => listen<{ balance?: number | null }>('vorda:wallet', (e) => cb({ balance: typeof e.payload?.balance === 'number' ? e.payload.balance : null })),
  'account-changed': async (cb) => listen<{ user: BUser | null }>('vorda:account', (e) => cb(e.payload.user ? account(e.payload.user) : null)),
  'game-accounts': async (cb) => listen<BGameAccounts>('vorda:game-accounts', (e) => cb(gameAccounts(e.payload))),
};

export const tauriBridge: BridgeImpl = {
  async call(name, args) {
    const fn = (h as unknown as Record<string, (a: unknown) => Promise<unknown>>)[name];
    if (!fn) throw new Error(`unknown command ${name}`);
    try {
      return await fn(args);
    } catch (e) {
      // Ядро отклоняет строкой на русском — пробрасываем как есть. 30.11 (обращение №5): и код ошибки — без него
      // «no_pack» терялся, и гость без сборки друга получал отказ вместо сборки по рецепту из приглашения.
      const code = e && typeof e === 'object' && typeof (e as { code?: unknown }).code === 'string' ? (e as { code: string }).code : undefined;
      const pack = e && typeof e === 'object' && (e as { pack?: unknown }).pack ? { pack: (e as { pack: unknown }).pack } : {};
      throw Object.assign(new Error(typeof e === 'string' ? e : e instanceof Error ? e.message : String(e)), code ? { code } : {}, pack);
    }
  },
  on: (event, cb) => (ev as unknown as Record<string, (c: (p: unknown) => void) => Promise<() => void>>)[event]?.(cb) ?? Promise.resolve(() => {}),
};
