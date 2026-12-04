// Мок «Заданий» 2.0 для браузера: «Вдвоём» (по умолчанию — выбор напарника; ?duo=week — неделя идёт) и «Испытания»
// (Эндер-дракон на время, таблица, отрезки). На сайт ничего не уходит. Формы ответов — как у site/lib/duo.mjs и trials.mjs.
import type * as Q from './quests2';

type Handlers = { [K in keyof Q.Quests2Commands]: (a: Q.Quests2Commands[K][0]) => Promise<Q.Quests2Commands[K][1]> };
type Emit = (event: 'trial', payload: Q.TrialRun) => void;

const DAY = 864e5;
const person = (id: string, nickname: string, playing = false, hosting = false): Q.DuoPerson => ({ id, nickname, mcName: nickname, avatar: null, playing, hosting });
const CONTRACTS: Q.DuoContract[] = [
  { id: 'home', icon: 'home', title: 'Постройте дом вместе', text: 'Стройте в одном мире: засчитываются блоки каждого, от каждого 150+.', goal: 150, unit: 'блоков', xp: 150 },
  { id: 'boss', icon: 'swords', title: 'Победите босса вдвоём', text: 'Иссушитель, Эндер-дракон, страж или Хранитель — засчитают, если вы оба рядом в момент победы.', goal: 1, unit: 'босс', xp: 200 },
  { id: 'hour', icon: 'clock', title: 'Час в одном мире', text: 'Таймер идёт, только когда вы оба в одном мире VORDA — по очереди не засчитывается.', goal: 60, unit: 'мин', xp: 120 },
  { id: 'gift', icon: 'gift', title: 'Подарите друг другу вещь', text: 'Каждый дарит другу вещь или ворды через «Подарки».', goal: 1, unit: 'подарок', xp: 80 },
  { id: 'dance', icon: 'music', title: 'Станцуйте вместе', text: 'Один и тот же танец рядом друг с другом — мод VORDA Nexus синхронизирует его сам.', goal: 1, unit: 'танец', xp: 80 },
];
const FINAL = { xp: 600, item: 'emote:mirror-duo', title: 'Парный танец «Зеркало»' };
const CANDIDATES: Q.DuoCandidate[] = [
  { ...person('u-lisa', 'Lisa_fox', true, true), looking: true, busy: false, pastWeeks: 1 },
  { ...person('u-kira', 'Kira_mur', true), looking: true, busy: false, pastWeeks: 0 },
  { ...person('u-timka', 'timka'), looking: false, busy: false, pastWeeks: 3 },
  { ...person('u-nastya', 'Nastya_Bee', true), looking: true, busy: false, pastWeeks: 0 },
  { ...person('u-gleb', 'Gleb_Craft', true), looking: false, busy: false, pastWeeks: 0 },
  { ...person('u-max', 'MaxGG'), looking: false, busy: true, pastWeeks: 2 },
];
const week = () => {
  const d = new Date(), dow = (d.getDay() + 6) % 7, monday = new Date(d.getFullYear(), d.getMonth(), d.getDate() - dow);
  const iso = `${monday.getFullYear()}-${String(monday.getMonth() + 1).padStart(2, '0')}-${String(monday.getDate()).padStart(2, '0')}`;
  return { week: iso, end: new Date(monday.getTime() + 7 * DAY).toISOString() };
};
const params = () => (typeof location === 'undefined' ? new URLSearchParams() : new URLSearchParams(location.search));

let paired: string | null = params().get('duo') === 'week' ? 'u-lisa' : null;
let outgoing: string | null = null;
let looking = false;
let claimed = false;
const PROGRESS: Record<Q.DuoContractId, [number, number, boolean]> = { home: [112, 150, false], boss: [0, 0, false], hour: [42, 42, false], gift: [1, 0, false], dance: [1, 1, true] };

function duoView(): Q.DuoView {
  const w = week();
  const base = { week: w.week, weekEnd: w.end, contracts: CONTRACTS, final: FINAL, history: [{ week: '2026-11-23', partner: person('u-lisa', 'Lisa_fox'), done: 4 }, { week: '2026-11-16', partner: person('u-max', 'MaxGG'), done: 5 }] };
  if (!paired) {
    const to = outgoing ? CANDIDATES.find((c) => c.id === outgoing) : null;
    return { ...base, pair: null, looking, incoming: [], outgoing: to ? { id: 'dp_mock_outgoing_00000', to, expiresAt: new Date(Date.now() + DAY).toISOString() } : null, candidates: CANDIDATES };
  }
  const mate = CANDIDATES.find((c) => c.id === paired) ?? CANDIDATES[0];
  const contracts = CONTRACTS.map((c) => {
    const [me, partner, done] = PROGRESS[c.id];
    return { ...c, me, partner, shared: c.id === 'hour', done, doneAt: done ? new Date(Date.now() - DAY).toISOString() : null };
  });
  const doneN = contracts.filter((c) => c.done).length;
  const ago = (min: number) => new Date(Date.now() - min * 60_000).toISOString();
  return {
    ...base, pair: { id: 'dp_mock_pair_000000000', since: ago(60 * 50), partner: mate, together: false, minutes: PROGRESS.hour[0] }, incoming: [], candidates: [], contracts,
    total: { done: doneN, of: contracts.length }, reward: { ready: doneN === 5 && !claimed, claimed },
    feed: [
      { who: 'partner', kind: 'blocks', value: 38, tag: null, at: ago(25) },
      { who: 'me', kind: 'dance', value: 1, tag: 'mirror-duo', at: ago(60 * 14) },
      { who: 'partner', kind: 'dance', value: 1, tag: 'mirror-duo', at: ago(60 * 14) },
      { who: 'me', kind: 'blocks', value: 64, tag: null, at: ago(60 * 26) },
    ],
  };
}

const T0 = Date.now();
const trial: Q.TrialInfo = {
  id: 'dragon-dec', title: 'Эндер-дракон на время', text: 'Один сид и одна сборка у всех. Играешь у себя, когда удобно; попыток сколько угодно — в таблицу идёт лучшая.',
  start: new Date(T0 - DAY).toISOString(), end: new Date(T0 + 2 * DAY + 3 * 3600_000).toISOString(), phase: 'live', ready: true, seed: '7351902418', mc: '1.20.1', loader: 'fabric',
  pack: 'vorda-speedrun', packName: 'VORDA Speedrun 1.20.1', difficulty: 'normal', goal: 'dragon', limitMs: 90 * 60_000,
  segments: [{ id: 'nether', title: 'Незер', need: true }, { id: 'fortress', title: 'Крепость', need: false }, { id: 'stronghold', title: 'Крепость Края', need: true }, { id: 'end', title: 'Край', need: true }, { id: 'dragon', title: 'Дракон', need: true }],
};
const sp = (a: number[]): Q.TrialSplit[] => ['nether', 'fortress', 'stronghold', 'end', 'dragon'].map((id, i) => ({ id, ms: a[i] }));
const ROWS: [string, number][] = [['Rakushka_', 761_800], ['Sanya_Krot', 785_200], ['MaxGG', 838_000], ['n1ghtfox', 862_600], ['Gleb_Craft', 910_400]];
let mine: Q.TrialSplit[] | null = sp([284_000, 512_000, 990_000, 1_210_000, 1_471_700]);
function trialsView(): Q.TrialsView {
  const myTime = mine?.at(-1)?.ms ?? null;
  const top: Q.TrialRow[] = ROWS.map(([n, t], i) => ({ place: i + 1, nickname: n, mcName: n, timeMs: t, me: false }));
  const place = myTime ? 38 : null;
  return {
    trial, stats: { players: 1284, finished: 611 },
    me: { best: myTime ? { timeMs: myTime, splits: mine!, status: 'checked' } : null, place, attempts: 3, gapAhead: myTime ? 900 : null },
    leader: { nickname: 'Rakushka_', mcName: 'Rakushka_', timeMs: 761_800, splits: sp([148_000, 262_000, 455_000, 590_000, 761_800]) },
    board: {
      top, around: myTime ? [{ place: 37, nickname: 'ArinaSky', mcName: 'ArinaSky', timeMs: myTime - 900, me: false }, { place: 38, nickname: 'Ты', mcName: null, timeMs: myTime, me: true }, { place: 39, nickname: 'Pavlik_2011', mcName: 'Pavlik_2011', timeMs: myTime + 8_700, me: false }] : [],
      friends: [{ place: 1, nickname: 'Sanya_Krot', mcName: 'Sanya_Krot', timeMs: 785_200, me: false, overall: 2 }, { place: 2, nickname: 'MaxGG', mcName: 'MaxGG', timeMs: 838_000, me: false, overall: 3 }, { place: 3, nickname: 'Gleb_Craft', mcName: 'Gleb_Craft', timeMs: 910_400, me: false, overall: 5 },
        ...(myTime ? [{ place: 4, nickname: 'Ты', mcName: null, timeMs: myTime, me: true, overall: 38 }] : []), { place: 5, nickname: 'Lisa_fox', mcName: 'Lisa_fox', timeMs: 1_702_300, me: false, overall: 74 }],
      total: 611, friendsTotal: 8,
    },
    prizes: [{ from: 1, to: 1, vords: 150, title: '150 вордов и место на витрине недели' }, { from: 2, to: 3, vords: 80, title: '80 вордов' }, { from: 4, to: 5, vords: 40, title: '40 вордов' }],
    xp: { finish: 300, top: 700, topShare: 0.1 },
    past: [{ id: 'nov-fortress', title: 'Крепость Незера быстрее всех', nickname: 'MaxGG', mcName: 'MaxGG', timeMs: 400_000, start: '2026-11-27T21:00:00Z', end: '2026-11-30T21:00:00Z' },
      { id: 'nov-diamond', title: 'Первый алмаз', nickname: 'Sanya_Krot', mcName: 'Sanya_Krot', timeMs: 192_000, start: '2026-11-20T21:00:00Z', end: '2026-11-23T21:00:00Z' }],
    next: [{ id: 'endforia-boss', title: 'Endforia: победи Хранителя Пустоты', text: 'Модовое испытание на сборке Endforia — свой мир, быстрее всех.', start: '2026-12-10T21:00:00Z', end: '2026-12-13T21:00:00Z', ready: false, packName: 'Endforia' },
      { id: 'diamonds-10', title: 'Алмазы за 10 минут', text: 'Один сид у всех: найди алмаз быстрее остальных.', start: '2026-12-17T21:00:00Z', end: '2026-12-20T21:00:00Z', ready: true, packName: 'VORDA Speedrun 1.20.1' }],
  };
}

let run: Q.TrialRun | null = null;
const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));

export function quests2Mock(emit: Emit): Handlers {
  return {
    duo_get: async () => duoView(),
    duo_invite: async ({ friendId }) => {
      const c = CANDIDATES.find((x) => x.id === friendId);
      if (!c) return { ok: false, code: 'not_friend', message: 'Напарником может быть только друг.' };
      if (c.busy) return { ok: false, code: 'busy', message: 'У друга уже есть напарник на эту неделю.' };
      outgoing = friendId;
      return { ok: true };
    },
    duo_answer: async ({ accept, id }) => ((paired = accept ? id : paired), { ok: true }),
    duo_cancel: async () => ((outgoing = null), { ok: true }),
    duo_looking: async ({ on }) => ((looking = on), { ok: true }),
    duo_claim: async () => (claimed ? { ok: false, code: 'claimed', message: 'Уже забрано.' } : ((claimed = true), { ok: true })),
    trials_get: async () => trialsView(),
    trial_current: async () => run,
    trial_start: async ({ id }) => {
      run = { trialId: id, attemptId: 'ta_mock', title: trial.title, phase: 'preparing', result: null, error: null, packName: trial.packName };
      const r = run;
      void (async () => {
        await wait(1500);
        emit('trial', (run = { ...r, phase: 'playing' }));
        await wait(2500);
        emit('trial', (run = { ...r, phase: 'checking' }));
        await wait(1200);
        const t = 1_402_300;
        mine = sp([270_000, 498_000, 950_000, 1_160_000, t]);
        emit('trial', (run = { ...r, phase: 'finished', result: { completed: true, timeMs: t, place: 31, best: true, status: 'checked' } }));
      })();
      return r;
    },
  };
}
