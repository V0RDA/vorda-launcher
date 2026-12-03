// Испытания VORDA на серверах VORDA (docs/quests/CHALLENGES.md): «Начать» → ядро (challenge_start, BRIDGE 1.9) ставит
// сборку «VORDA Испытания», берёт билет и заходит на сервер испытаний → игра → событие vorda:challenge finished с
// результатом сайта (время, место, награда и её статус). Если итог пришёл без результата (у сайта ещё нет маршрута
// попытки или игрок вышел раньше) — запасной путь: перечитать испытания и таблицу недели и сравнить с тем, что было
// до старта. Награду начисляет только сайт.
import { untrack } from 'svelte';
import { call, on, type ChallengeItem, type ChallengeRunState, type ChallengesBoard } from '../bridge';
import { sfx } from '../sound/audio';
import { wallet } from './wallet.svelte';
import { app } from './app.svelte';

export interface ChallengeResult {
  /** improved — новый личный рекорд недели; same — лучший результат не изменился (не уложился или медленнее) */
  kind: 'improved' | 'same';
  timeMs: number | null;
  bestBefore: number | null;
  place: number | null;
  reward: number;
  /** награда за это испытание на этой неделе уже была */
  rewardedBefore: boolean;
  record: { timeMs?: number; nickname?: string } | null;
  /** статус награды от сайта (paid, repeat, review, capped, budget, ineligible, none); нет — сверяли по списку */
  status?: NonNullable<ChallengeRunState['result']>['status'];
}

/** Результат из события ядра (результат сайта) — чистая функция (тест — challenges.test.ts). */
export function fromRun(before: ChallengeItem, r: NonNullable<ChallengeRunState['result']>, after?: ChallengeItem): ChallengeResult {
  const was = before.best?.timeMs ?? null, t = r.completed && r.timeMs != null ? r.timeMs : null;
  return {
    kind: t !== null && (was === null || t < was) ? 'improved' : 'same',
    timeMs: t,
    bestBefore: was,
    place: r.place ?? null,
    reward: r.reward ?? 0,
    rewardedBefore: r.status === 'repeat' || before.rewardThisWeek === 0,
    record: after?.record ?? before.record,
    status: r.status,
  };
}
export type ChallengeRun =
  | { phase: 'starting'; c: ChallengeItem }
  | { phase: 'playing'; c: ChallengeItem; attemptId: string }
  | { phase: 'checking'; c: ChallengeItem }
  | { phase: 'result'; c: ChallengeItem; r: ChallengeResult }
  | { phase: 'error'; c: ChallengeItem; text: string };

/** Результат по снимкам «до» и «после» — чистая функция (тест — challenges.test.ts). */
export function diffResult(before: ChallengeItem, after: ChallengeItem, place: number | null): ChallengeResult | null {
  const was = before.best?.timeMs ?? null, now = after.best?.timeMs ?? null;
  const reward = Math.max(0, before.rewardThisWeek - after.rewardThisWeek);
  const improved = now !== null && (was === null || now < was);
  if (!improved && !reward) return null;
  return { kind: improved ? 'improved' : 'same', timeMs: now, bestBefore: was, place, reward, rewardedBefore: before.rewardThisWeek === 0, record: after.record };
}

const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));

class Challenges {
  board = $state.raw<ChallengesBoard | null>(null);
  run = $state.raw<ChallengeRun | null>(null);
  #off: (() => void) | null = null;
  #unwatch: (() => void) | null = null;

  async load() {
    this.board = await call('challenges_list').catch(() => this.board);
    return this.board;
  }

  #stop() {
    this.#unwatch?.();
    this.#unwatch = null;
    const off = this.#off;
    this.#off = null;
    off?.();
  }

  get busy() {
    return !!this.run && this.run.phase !== 'result' && this.run.phase !== 'error';
  }

  async start(c: ChallengeItem) {
    if (this.busy) return;
    this.run = { phase: 'starting', c };
    sfx('launch');
    this.#stop();
    this.#watchGame(c);
    // события ядра по этому испытанию: подготовка → игра → итог
    void on('challenge', (ev) => this.#event(c, ev)).then((off) => {
      // итог мог прийти раньше, чем подписка вернулась — тогда сразу отписаться
      if (this.busy && this.run?.c.id === c.id) this.#off = off;
      else off();
    });
    try {
      await call('challenge_start', { challengeId: c.id });
    } catch (e) {
      this.#stop();
      this.run = { phase: 'error', c, text: (e as Error).message || 'Испытание сейчас недоступно — попробуй чуть позже.' };
    }
  }

  #event(c: ChallengeItem, ev: ChallengeRunState) {
    if (ev.challengeId !== c.id || !this.run || this.run.c.id !== c.id) return;
    if (ev.phase === 'playing' && ev.attemptId) this.run = { phase: 'playing', c, attemptId: ev.attemptId };
    else if (ev.phase === 'failed') {
      this.#stop();
      this.run = { phase: 'error', c, text: ev.error || 'Попытка не засчитана — можно сразу ещё раз.' };
    } else if (ev.phase === 'finished') {
      this.#stop();
      if (ev.result) void this.#finish(c, ev.result);
      else void this.#check(c);
    }
  }

  // 01.12 (владелец: все «Начать» серые): запуск отменили («Закрыть Minecraft») или игра закрылась, а итог от ядра
  // не пришёл — попытка навсегда оставалась «идёт». Страховка: игра была (подготовка/запуск) и стала idle/упала —
  // через 3 с без события ядра: шла игра — сверить результат с сайтом, не дошла до сервера — «запуск отменён».
  #watchGame(c: ChallengeItem) {
    let seen = false;
    let timer: ReturnType<typeof setTimeout> | undefined;
    this.#unwatch = $effect.root(() => {
      $effect(() => {
        const st = app.game.state;
        if (st === 'preparing' || st === 'running') {
          seen = true;
          clearTimeout(timer);
          return;
        }
        if (!seen) return;
        clearTimeout(timer);
        timer = setTimeout(() => untrack(() => this.#gameGone(c)), 3000);
      });
      return () => clearTimeout(timer);
    });
  }

  #gameGone(c: ChallengeItem) {
    if (!this.busy || this.run?.c.id !== c.id) return;
    const phase = this.run.phase;
    this.#stop();
    if (phase === 'playing') void this.#check(c);
    else if (phase === 'starting') this.run = { phase: 'error', c, text: 'Запуск отменён — можно начать снова.' };
  }

  /** Кнопка «Отменить» у идущей попытки: закрыть игру и освободить «Начать» */
  async cancel() {
    const r = this.run;
    if (!r || !this.busy) return;
    await call('game_stop').catch(() => undefined);
    if (this.run !== r) return;
    this.#stop();
    if (r.phase === 'playing') void this.#check(r.c);
    else this.run = { phase: 'error', c: r.c, text: 'Запуск отменён — можно начать снова.' };
  }

  async #finish(before: ChallengeItem, r: NonNullable<ChallengeRunState['result']>) {
    const b = await this.load();
    const after = b?.items.find((x) => x.id === before.id);
    const res = fromRun(before, r, after);
    if (res.place === null && r.completed) res.place = (await call('challenge_leaderboard', { id: before.id }).catch(() => null))?.me?.place ?? null;
    this.run = { phase: 'result', c: after ?? before, r: res };
    sfx('ready');
  }

  async #check(before: ChallengeItem) {
    this.run = { phase: 'checking', c: before };
    // сервер испытаний шлёт результат сайту сразу, но сайт может принять его через пару секунд
    for (const delay of [1500, 2500, 4000, 6000]) {
      await wait(delay);
      const b = await this.load();
      const after = b?.items.find((x) => x.id === before.id);
      if (!after) continue;
      const lb = await call('challenge_leaderboard', { id: before.id }).catch(() => null);
      const r = diffResult(before, after, lb?.me?.place ?? null);
      if (r) {
        this.run = { phase: 'result', c: after, r };
        sfx('ready');
        if (r.reward) void wallet.refresh();
        return;
      }
    }
    // за 14 с ничего не поменялось: не уложился, вышел раньше или медленнее своего лучшего
    const after = this.board?.items.find((x) => x.id === before.id) ?? before;
    const lb = await call('challenge_leaderboard', { id: before.id }).catch(() => null);
    this.run = { phase: 'result', c: after, r: { kind: 'same', timeMs: null, bestBefore: before.best?.timeMs ?? null, place: lb?.me?.place ?? null, reward: 0, rewardedBefore: before.rewardThisWeek === 0, record: after.record } };
  }

  close() {
    this.#stop();
    this.#off = null;
    this.run = null;
  }
}

export const challenges = new Challenges();

/** 4:12 / 1:04:05 */
export function mmss(ms: number): string {
  const s = Math.floor(ms / 1000), h = Math.floor(s / 3600), m = Math.floor((s % 3600) / 60), r = s % 60;
  return h ? `${h}:${String(m).padStart(2, '0')}:${String(r).padStart(2, '0')}` : `${m}:${String(r).padStart(2, '0')}`;
}
