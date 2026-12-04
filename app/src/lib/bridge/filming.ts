// «VORDA Съёмка» (app/src-tauri/src/filming.rs, журнал docs/handoff/filming-kit.md): файл VORDA-Съёмка.cmd открывает
// vorda://filming — лаунчер ставит обычную сборку «VORDA Съёмка» (Fabric 1.21.1, Sodium, Iris, шейдеры, Nexus, Link)
// и мир-сцену для ролика «Зовёшь друга». Состояние — опросом filming_status (ядро держит его в памяти).

export type FilmingPartStatus = 'pending' | 'running' | 'ok' | 'fail';

export interface FilmingPart {
  id: string;
  title: string;
  status: FilmingPartStatus;
  detail: string;
}

export interface FilmingStatus {
  state: 'running' | 'done' | 'failed' | 'canceled';
  /** Второй ПК (vorda://filming/friend): лёгкие шейдеры, ждёт приглашения */
  friend: boolean;
  slug: string;
  /** Папка мира-сцены в saves/ */
  world: string;
  parts: FilmingPart[];
  /** Включённые шейдеры (имя файла) */
  shader: string;
  error: string | null;
}

/** Как в ядре (filming.rs) */
export const FILMING_SLUG = 'vorda-filming';
export const FILMING_WORLD = 'VORDA-Semka';

export interface FilmingCommands {
  /** Поставить или доставить сборку (повтор безопасен: мир и настройки игрока не стираются) */
  filming_start: [{ friend: boolean }, FilmingStatus];
  filming_status: [void, FilmingStatus | null];
  filming_cancel: [void, boolean];
}

type Call = <R>(cmd: string, args?: Record<string, unknown>) => Promise<R>;
type Handlers = { [K in keyof FilmingCommands]: (a: FilmingCommands[K][0]) => Promise<FilmingCommands[K][1]> };

export function filmingTauri(call: Call): Handlers {
  return {
    filming_start: ({ friend }) => call('filming_start', { friend }),
    filming_status: () => call('filming_status'),
    filming_cancel: () => call('filming_cancel'),
  };
}

/* ---------- Мок для браузерного превью: установка за ~6 секунд ---------- */

const PARTS: [string, string][] = [
  ['pack', 'Сборка Fabric 1.21.1 + VORDA Nexus и Link'],
  ['P7dR8mSH', 'Fabric API'],
  ['AANobbMI', 'Sodium'],
  ['YL57xq9U', 'Iris'],
  ['HVnmMxH1', 'Шейдеры Complementary Reimagined'],
  ['izsIPI7a', 'Шейдеры MakeUp Ultra Fast'],
  ['world', 'Мир-сцена «VORDA Съёмка»: дом друга, поляна, закат'],
];

export function filmingMock(step = 700): Handlers {
  let st: FilmingStatus | null = null;
  let cancel = false;
  const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));
  async function drive(s: FilmingStatus) {
    for (const p of s.parts) {
      if (cancel) {
        s.state = 'canceled';
        return;
      }
      p.status = 'running';
      p.detail = p.id === 'world' ? 'Создаём мир и пакет данных сцены' : 'Скачиваем с Modrinth';
      await sleep(step);
      p.status = 'ok';
      p.detail = p.id === 'pack' ? 'Сборка создана' : p.id === 'world' ? 'Мир создан — сцена построится сама при первом входе' : 'Установлен, файл сверен';
    }
    s.shader = s.friend ? 'MakeUp-UltraFast-9.3.zip' : 'ComplementaryReimagined_r5.4.zip';
    s.state = 'done';
  }
  return {
    async filming_start({ friend }) {
      if (st?.state === 'running') return structuredClone(st);
      cancel = false;
      st = {
        state: 'running',
        friend,
        slug: FILMING_SLUG,
        world: FILMING_WORLD,
        parts: PARTS.map(([id, title]) => ({ id, title: id === 'world' && friend ? 'Мир-сцена (на случай, если позовёшь сам)' : title, status: 'pending', detail: '' })),
        shader: '',
        error: null,
      };
      void drive(st);
      return structuredClone(st);
    },
    async filming_status() {
      return st ? structuredClone(st) : null;
    },
    async filming_cancel() {
      if (st?.state !== 'running') return false;
      cancel = true;
      return true;
    },
  };
}
