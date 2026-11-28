// «Путеводитель по сборке» (docs/features/guide.md): мост. Сайт собирает путеводитель по составу сборки
// (POST /api/guide через vorda_api, один разбор на состав — для всех игроков), ядро читает квесты сборки и
// прогресс из последнего мира и кладёт .vorda/guide.json для мода. Мир на сайт не уходит.
// Команды ядра guide_quests / guide_progress / guide_save — BRIDGE 1.7 (FTB Quests и BetterQuesting; Heracles
// пока не читается — тогда путеводитель по цепочкам). Старое ядро без них: цепочки и пустой прогресс.
// Мок — готовый путеводитель по цепочкам (ваниль + Create + Botania).
import type { Guide, GuideDone } from '../guide/guide';
import demo from '../guide/demo-guide.json';

export interface GuideCommands {
  guide_get: [{ slug: string; pack: { name: string; minecraft: string; loader: string } }, { key: string; cached: boolean; guide: Guide }];
  /** Прогресс из мира, в котором играли последним: достижения, квесты, предметы-вехи (crafted, picked_up) */
  guide_progress: [{ slug: string }, GuideDone & { world: string | null }];
  /** Положить путеводитель в сборку (.vorda/guide.json) — мод покажет «Что дальше?» в игре без сети */
  guide_save: [{ slug: string; key: string; guide: Guide }, void];
}

type Api = <R>(method: 'GET' | 'POST' | 'PUT' | 'DELETE', route: string, body?: object) => Promise<{ status: number; data: R }>;
type Call = <R>(cmd: string, args?: Record<string, unknown>) => Promise<R>;
type Handlers = { [K in keyof GuideCommands]: (a: GuideCommands[K][0]) => Promise<GuideCommands[K][1]> };
type MockHandlers = { [K in keyof GuideCommands]: (a: GuideCommands[K][0]) => Promise<GuideCommands[K][1]> | GuideCommands[K][1] };

const LOADERS = ['forge', 'neoforge', 'fabric', 'quilt'];

export function guideTauri(call: Call, api: Api): Handlers {
  return {
    async guide_get({ slug, pack }) {
      // моды сборки — команда ядра content_list (kind: 'mods'), с modId и версией из jar
      const content = await call<{ modId?: string | null; version?: string | null; enabled: boolean }[]>('content_list', { slug, kind: 'mods' }).catch(() => []);
      const mods = content.filter((c) => c.enabled && c.modId).map((c) => ({ modId: c.modId!, version: c.version ?? '' }));
      const quests = await call<unknown>('guide_quests', { slug }).catch(() => null);
      const loader = pack.loader.toLowerCase();
      const r = await api<{ key: string; cached: boolean; guide: Guide; error?: string }>('POST', 'guide', {
        pack: { name: pack.name, minecraft: pack.minecraft, loader: LOADERS.includes(loader) ? loader : '' },
        mods,
        ...(quests ? { quests } : {}),
      });
      if (r.status >= 400) throw new Error(r.data?.error ?? 'Путеводитель не собрался — попробуй позже.');
      return r.data;
    },
    guide_progress: ({ slug }) => call<GuideDone & { world: string | null }>('guide_progress', { slug }).catch(() => ({ advancements: [], quests: [], items: [], world: null })),
    guide_save: ({ slug, key, guide }) => call<void>('guide_save', { slug, key, guide }).catch(() => {}),
  };
}

export const guideMock: MockHandlers = {
  guide_get: async ({ pack }) => {
    await new Promise((r) => setTimeout(r, 400));
    return { key: '9c1f'.padEnd(64, '0'), cached: true, guide: { ...(demo as Guide), pack: { name: pack.name, minecraft: pack.minecraft, loader: pack.loader } } };
  },
  // мок: игрок прошёл раннюю игру и выплавил железо — «ты здесь» на этапе материалов
  guide_progress: () => ({
    advancements: ['minecraft:story/root', 'minecraft:story/mine_stone', 'minecraft:story/smelt_iron'],
    quests: [],
    items: ['botania:lexicon'],
    world: 'Бессмертные',
  }),
  guide_save: () => {},
};
