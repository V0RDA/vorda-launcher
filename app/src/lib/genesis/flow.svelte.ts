// Ход раздела «Создать»: идея → вопросы карточками → превью → создание → «Играть / Пригласить / Опубликовать».
import { diffProjects, type Change } from './diff';
import { call } from '../bridge';
import { toasts } from '../state/toasts.svelte';
import type { Answer, ChatReply, Genre, Project, Question, Quota, Warning } from './types';
import { GENESIS_OFFLINE } from './types';
import { renderIcon, renderBlock, hashSeed } from './art.mjs';
import { buildCreature } from './model.mjs';
import { synth, SOUND_PRESETS } from './sound.mjs';

export type Stage = 'idea' | 'ask' | 'preview' | 'build' | 'done';
export interface Line { who: 'me' | 'ai'; text: string }
export interface BuildStep { id: string; label: string; done: number; total: number }

const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));
/** Связь пропала во время опроса: задача на сайте продолжается, «Попробовать снова» её подхватит. */
export const GENESIS_NET = 'Нет связи с сайтом VORDA. Проверь интернет и нажми «Попробовать снова» — проект продолжит собираться и не потеряется.';
/** Шаги работы архитектора на сайте — для полосы прогресса (stage из ответа задачи). */
export const GEN_STEPS: { id: string; label: string }[] = [
  { id: 'think', label: 'Идея' },
  { id: 'plan', label: 'Замысел' },
  { id: 'build', label: 'Предметы и существа' },
  { id: 'check', label: 'Проверка' },
  { id: 'models', label: 'Модели' },
];
const HORROR = /хорр|страш|ужас|жут|крик|тьм|призрак|кошмар|скример|преслед/i;

class Flow {
  stage = $state<Stage>('idea');
  idea = $state('');
  genre = $state<Genre | null>(null);
  answers = $state<Answer[]>([]);
  question = $state.raw<Question | null>(null);
  step = $state(0);
  steps = $state(0);
  lines = $state<Line[]>([]);
  thinking = $state(false);
  project = $state.raw<Project | null>(null);
  warnings = $state.raw<Warning[]>([]);
  quota = $state.raw<Quota | null>(null);
  refused = $state<{ text: string; reason?: string } | null>(null);
  savedId = $state<string | null>(null);
  /** Сайт ещё без Genesis — показываем честное «скоро» вместо ошибок */
  offline = $state(false);
  build = $state<BuildStep[]>([]);
  history = $state<{ rev: number; text: string }[]>([]);
  /** Что поменялось последней правкой (diff.ts) — панель «Что поменялось» и подсветка карточек. */
  changes = $state.raw<Change[]>([]);
  /** Идёт фоновая работа ИИ на сайте: что сейчас делает и сколько готово */
  job = $state<{ stage: string; progress: number; text: string } | null>(null);
  #pay = false;
  #bonus: number | null = null;

  horror = $derived(this.genre === 'horror' || this.project?.genre === 'horror' || (this.stage !== 'idea' && HORROR.test(this.idea)));

  async loadQuota() {
    try {
      this.quota = await call('genesis_quota');
      this.offline = false;
    } catch (e) {
      this.quota = null;
      this.offline = e instanceof Error && e.message === GENESIS_OFFLINE;
    }
  }

  reset() {
    this.stage = 'idea';
    this.idea = '';
    this.answers = [];
    this.question = null;
    this.lines = [];
    this.project = null;
    this.changes = [];
    this.warnings = [];
    this.refused = null;
    this.savedId = null;
    this.history = [];
  }

  async start(idea: string) {
    const text = idea.trim();
    if (!text || this.thinking) return;
    this.idea = text;
    this.answers = [];
    this.lines = [{ who: 'me', text }];
    this.refused = null;
    this.#pay = false;
    this.stage = 'ask';
    if (HORROR.test(text)) this.genre = 'horror';
    await this.#ask();
  }

  async answer(choice: string, label: string, text?: string) {
    if (!this.question || this.thinking) return;
    this.answers = [...this.answers, { question: this.question.id, choice, ...(text ? { text } : {}) }];
    this.lines = [...this.lines, { who: 'me', text: text || label }];
    await this.#ask();
  }

  async edit(text: string) {
    const t = text.trim();
    if (!t || !this.project || this.thinking) return;
    this.thinking = true;
    try {
      const r = await this.#run({ idea: this.idea, answers: this.answers, project: this.project, edit: t });
      if (r.kind === 'project') {
        this.history = [...this.history, { rev: r.project.revision, text: t }];
        this.changes = diffProjects(this.project, r.project);
        this.project = r.project;
        this.warnings = r.warnings;
        toasts.show({ kind: 'ok', title: 'Поправил', text: r.say });
      } else if (r.kind !== 'job') toasts.show({ kind: 'info', title: 'VORDA AI', text: r.say });
    } catch (e) {
      toasts.error('Не получилось', e instanceof Error ? e.message : String(e));
    } finally {
      this.thinking = false;
    }
  }

  /** Бесплатные проекты недели закончились — игрок согласился потратить ворды (bonus — выбор окна подтверждения). */
  async pay(bonus?: number) {
    this.refused = null;
    this.#pay = true;
    this.#bonus = typeof bonus === 'number' ? bonus : null;
    await this.#ask();
  }

  /** «Попробовать снова»: та же просьба — сайт подхватит ту же задачу, если она ещё идёт или уже готова. */
  async retry() {
    this.refused = null;
    await this.#ask();
  }

  /**
   * Запрос к архитектору фоновой задачей: сайт отвечает сразу {kind:'job'}, дальше — опрос раз в 1,5 с с честным
   * этапом и процентом. Сбой связи при опросе — до 6 повторов подряд, затем GENESIS_NET (задача на сайте живёт дальше).
   */
  async #run(args: { idea: string; answers: Answer[]; project?: Project; edit?: string; pay?: boolean; bonus?: number }): Promise<ChatReply> {
    let r: ChatReply = await call('genesis_chat', { ...args, async: true });
    let misses = 0;
    while (r.kind === 'job') {
      const job = r.job;
      this.job = { stage: r.stage, progress: r.progress, text: r.text };
      await wait(1500);
      try {
        r = await call('genesis_chat', { idea: '', answers: [], job });
        misses = 0;
      } catch (e) {
        const text = e instanceof Error ? e.message : String(e);
        if (text === GENESIS_OFFLINE || /не найдена/.test(text)) throw e;
        if (++misses > 6) throw new Error(GENESIS_NET);
        this.job = { ...this.job, text: 'Связь прерывается — жду сайт VORDA…' };
      }
    }
    return r;
  }

  async #ask() {
    this.thinking = true;
    this.job = null;
    try {
      const r: ChatReply = await this.#run({ idea: this.idea, answers: this.answers, ...(this.#pay ? { pay: true, ...(this.#bonus !== null ? { bonus: this.#bonus } : {}) } : {}) });
      if (r.kind === 'question') {
        this.question = r.question;
        this.step = r.step;
        this.steps = r.steps;
        if (r.genre) this.genre = r.genre;
        this.lines = [...this.lines, { who: 'ai', text: r.say }];
      } else if (r.kind === 'project') {
        this.question = null;
        this.project = r.project;
        this.warnings = r.warnings;
        if (r.quota) this.quota = r.quota;
        if (r.project.genre) this.genre = r.project.genre;
        this.lines = [...this.lines, { who: 'ai', text: r.say }];
        this.stage = 'preview';
      } else if (r.kind === 'refuse') {
        this.question = null;
        this.refused = { text: r.say, reason: r.reason };
        if (r.quota) this.quota = r.quota;
        this.lines = [...this.lines, { who: 'ai', text: r.say }];
      }
    } catch (e) {
      const text = e instanceof Error ? e.message : String(e);
      if (text === GENESIS_OFFLINE) this.offline = true;
      this.refused = { text, reason: text === GENESIS_OFFLINE ? 'offline' : text === GENESIS_NET ? 'net' : undefined };
    } finally {
      this.thinking = false;
      this.job = null;
    }
  }

  /** «Создать»: настоящая работа по шагам — иконки, модели, звуки рисуются и синтезируются здесь же (тот же код, что в моде),
   *  затем проект сохраняется на сайте. Прогресс честный: шаг закрывается, когда сделан. */
  async create() {
    const p = this.project;
    if (!p) return;
    this.stage = 'build';
    const icons = [...(p.weapons ?? []), ...(p.tools ?? []), ...(p.items ?? []), ...(p.armor ?? []).flatMap((a) => a.pieces.map(() => a)), ...(p.potions ?? [])];
    const models = [...(p.creatures ?? []), ...(p.npcs ?? []), ...(p.vehicles ?? [])];
    const sounds = p.sounds ?? [];
    this.build = [
      { id: 'icons', label: 'Рисуем иконки', done: 0, total: icons.length + (p.blocks?.length ?? 0) },
      { id: 'models', label: 'Собираем модели и анимации', done: 0, total: models.length },
      { id: 'sounds', label: 'Синтезируем звуки', done: 0, total: sounds.length },
      { id: 'check', label: 'Проверяем баланс и безопасность', done: 0, total: 1 },
      { id: 'save', label: 'Сохраняем проект', done: 0, total: 1 },
    ].filter((s) => s.total > 0);
    const tick = (id: string) => { const s = this.build.find((x) => x.id === id); if (s) s.done++; };
    for (const it of icons) { renderIcon({ shape: (it as { texture?: { shape?: string } }).texture?.shape }); tick('icons'); await wait(90); }
    for (const b of p.blocks ?? []) { renderBlock({ kind: b.texture?.kind, color: b.texture?.color, seed: hashSeed(b.id) }); tick('icons'); await wait(90); }
    for (const m of models) { buildCreature({ template: m.model.template, colors: m.model.colors, features: m.model.features }); tick('models'); await wait(260); }
    for (const s of sounds) { if (s.preset && SOUND_PRESETS[s.preset]) synth(SOUND_PRESETS[s.preset], { rate: 11025 }); tick('sounds'); await wait(160); }
    await wait(500);
    tick('check');
    try {
      const r = await call('genesis_save', { project: p });
      this.savedId = r.id;
      tick('save');
      await wait(400);
      this.stage = 'done';
    } catch (e) {
      toasts.error('Не сохранилось', e instanceof Error ? e.message : String(e));
      this.stage = 'preview';
    }
  }

  async open(id: string) {
    try {
      const p = await call('genesis_project', { id });
      this.project = p;
      this.idea = p.description ?? p.name;
      this.genre = p.genre ?? null;
      this.warnings = [];
      this.savedId = id;
      this.lines = [];
      this.stage = 'preview';
    } catch (e) {
      toasts.error('Проект не открылся', e instanceof Error ? e.message : String(e));
    }
  }
}

export const flow = new Flow();
