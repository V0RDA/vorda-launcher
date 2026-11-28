// «Путеводитель по сборке» (docs/features/guide.md): этапы → цели → «ты здесь» и «дальше».
// Правило «что дальше» — то же, что у сайта и мода (site/lib/pack-guide.mjs nextSteps, эталон — его тесты):
// считается локально, мир на сайт не уходит. Тест — guide.test.ts.

export type StageId = 'early' | 'materials' | 'machines' | 'bosses' | 'endgame';
export type DoneCond = { advancement: string } | { quest: string } | { item: string };
export interface Goal {
  id: string;
  title: string;
  hint: string;
  items: string[];
  requires: string[];
  done: DoneCond[];
  source: string;
  chain?: string;
  /** заголовок из книги квестов сборки — показать с пометкой «из книги квестов» */
  quote?: boolean;
}
export interface Stage {
  id: StageId;
  title: string;
  intro: string;
  goals: Goal[];
}
export interface Guide {
  v: 1;
  basis: 'quests' | 'chains';
  pack?: { name: string; minecraft: string; loader: string };
  stages: Stage[];
  coverage?: { chains: string[]; quests: number };
}
export interface GuideDone {
  advancements: string[];
  quests: string[];
  items: string[];
}
export type GoalView = Pick<Goal, 'id' | 'title' | 'hint' | 'items'> & { quote?: true };
export interface GuideNext {
  stage: { id: StageId; title: string } | null;
  here: GoalView | null;
  next: GoalView[];
  progress: { done: number; total: number };
  line: string;
  /** id всех выполненных целей (с откатом по зависимостям) — для галочек и свёрнутых этапов */
  doneIds: Set<string>;
}

/** «Что дальше»: выполнено условие или пройдена зависящая цель; here — первая доступная, next — ещё две. */
export function nextSteps(guide: Guide, d: GuideDone): GuideNext {
  const adv = new Set(d.advancements), qs = new Set(d.quests), its = new Set(d.items);
  const all = guide.stages.flatMap((s) => s.goals.map((g) => ({ ...g, stage: s.id })));
  const byId = new Map(all.map((g) => [g.id, g]));
  const doneIds = new Set(
    all
      .filter((g) => g.done.some((c) => ('advancement' in c ? adv.has(c.advancement) : 'quest' in c ? qs.has(c.quest) : 'item' in c ? its.has(c.item) : false)))
      .map((g) => g.id),
  );
  // правило 1: пройдена цель — значит, и всё, от чего она зависит
  const stack = [...doneIds];
  while (stack.length) {
    const g = byId.get(stack.pop()!);
    for (const r of g?.requires ?? [])
      if (!doneIds.has(r) && byId.has(r)) {
        doneIds.add(r);
        stack.push(r);
      }
  }
  const open = all.filter((g) => !doneIds.has(g.id) && g.requires.every((r) => doneIds.has(r) || !byId.has(r)));
  const view = (g: (typeof all)[number]): GoalView => ({ id: g.id, title: g.title, hint: g.hint, items: g.items, ...(g.quote ? { quote: true as const } : {}) });
  const here = open[0] ?? null;
  const stage = here ? (guide.stages.find((s) => s.id === here.stage) ?? null) : null;
  const line = here ? (`Дальше: ${here.title}` + (here.hint ? ` — ${here.hint}` : '')).slice(0, 140) : 'Всё пройдено — сборка твоя.';
  return {
    stage: stage ? { id: stage.id, title: stage.title } : null,
    here: here ? view(here) : null,
    next: open.slice(1, 3).map(view),
    progress: { done: doneIds.size, total: all.length },
    line,
    doneIds,
  };
}

/** Состояние этапа для страницы: пройден (свёрнут), текущий, впереди */
export function stageState(s: Stage, n: GuideNext): 'done' | 'here' | 'ahead' {
  if (s.goals.every((g) => n.doneIds.has(g.id))) return 'done';
  if (n.stage?.id === s.id) return 'here';
  return 'ahead';
}

/** Имя предмета из ключа: «minecraft:iron_ingot» → «iron ingot» (для подписи «Рецепт» и вопроса VORDA AI) */
export function itemName(key: string): string {
  return (key.split(':')[1] ?? key).replace(/_/g, ' ');
}
