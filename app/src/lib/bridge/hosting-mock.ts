// Мок «Сервера 24/7» для браузера: облака нет, сервер «живёт» по часам. Ворды берутся из мока кошелька.
// Подсказки для ручной проверки:
//   «Разбудить» → стройка: стены 2 с, башни 4 с, ворота 6 с, флаг (в сети) через 8 с; «Усыпить» → спит через 3 с;
//   консоль: list, say <текст>, op <ник>, time set day, weather clear; «stop» сайт не пускает;
//   localStorage['vorda.mock.hosting'] = '"none"' — у игрока ещё нет серверов (пустое состояние),
//   '"off"' — сервер 24/7 ещё закрыт для аккаунта.
import type * as H from './hosting';
import { shopMock } from './shop-mock';
import { HOST_PLANS, TRIAL_PLAN } from './hosting';

const plural = (n: number, f: [string, string, string]) => (n % 10 === 1 && n % 100 !== 11 ? f[0] : n % 10 >= 2 && n % 10 <= 4 && (n % 100 < 10 || n % 100 >= 20) ? f[1] : f[2]);

const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));
const now = () => Date.now();
const mode = (() => {
  try {
    return JSON.parse(localStorage.getItem('vorda.mock.hosting') ?? '"one"') as 'one' | 'none' | 'off';
  } catch {
    return 'one';
  }
})();

interface MockFile {
  dir?: boolean;
  text?: string;
  size?: number;
  mtime: number;
}
interface MockServer {
  view: Omit<H.HostServer, 'state' | 'stage' | 'playMinutes' | 'minutesLeft' | 'agentOnline' | 'perHour'>;
  /** sleeping → starting (wokeAt) → running; stopping (sleepAt) → sleeping */
  phase: 'sleeping' | 'waking' | 'stopping' | 'running';
  wokeAt: number;
  sleepAt: number;
  log: H.ConsoleLine[];
  seq: number;
  lastTick: number;
  files: Map<string, MockFile>;
  jobs: Map<string, H.HostJob & { readyAt: number; apply?: () => void }>;
  uploads: Map<string, H.WorldUpload>;
}

const PROPS = `#Minecraft server properties
motd=Остров друзей · VORDA
max-players=10
difficulty=normal
gamemode=survival
pvp=true
spawn-protection=0
view-distance=10
simulation-distance=8
white-list=true
enforce-whitelist=true
allow-flight=false
`;
const T0 = now() - 3 * 86_400_000;
/** имя папки бэкапа, как у агента: 2026-11-02_19-40-05 */
const stamp = (t: number) => {
  const d = new Date(t);
  const p = (n: number) => String(n).padStart(2, '0');
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}_${p(d.getHours())}-${p(d.getMinutes())}-${p(d.getSeconds())}`;
};
function files(): Map<string, MockFile> {
  const m = new Map<string, MockFile>();
  const f = (path: string, x: Omit<MockFile, 'mtime'>) => m.set(path, { mtime: T0, ...x });
  f('', { dir: true });
  f('server.properties', { text: PROPS });
  f('eula.txt', { text: '#Принято владельцем при создании сервера\neula=true\n' });
  f('ops.json', { text: '[\n  {\n    "name": "Steve",\n    "level": 4\n  }\n]\n' });
  f('whitelist.json', { text: '[\n  { "name": "Steve" },\n  { "name": "Alex_Fox" },\n  { "name": "Lumi" }\n]\n' });
  f('banned-players.json', { text: '[]\n' });
  f('server.jar', { size: 52_418_112 });
  f('config', { dir: true });
  f('config/paper-global.yml', { text: 'chunk-loading:\n  autoconfig-send-distance: true\nunsupported-settings:\n  allow-piston-duplication: false\n' });
  f('config/voicechat-server.properties', { text: 'port=24454\nmax_voice_distance=48\n' });
  f('world', { dir: true });
  f('world/level.dat', { size: 3_211 });
  f('world/region', { dir: true });
  f('world/region/r.0.0.mca', { size: 6_291_456 });
  f('world/region/r.-1.0.mca', { size: 4_194_304 });
  f('backups', { dir: true });
  f('backups/' + stamp(T0 + 3 * 3_600_000) + '-auto', { dir: true });
  f('backups/' + stamp(T0 + 30 * 3_600_000), { dir: true });
  f('backups/' + stamp(now() - 2 * 3_600_000) + '-auto', { dir: true });
  f('logs', { dir: true });
  f('logs/latest.log', { text: '[09:14:02] [Server thread/INFO]: Starting minecraft server version 1.21.1\n[09:14:09] [Server thread/INFO]: Done (6.912s)! For help, type "help"\n' });
  return m;
}

const S: MockServer[] =
  mode === 'one'
    ? [
        {
          view: {
            id: '7f2c1d40-5b8e-4c1a-9d2e-0a1b2c3d4e5f',
            name: 'Остров друзей',
            error: null,
            building: false,
            plan: { id: 'start', name: 'Старт', ram: 4, players: 6, perHour: 14, perHourPlus: 11 },
            freeMinutes: 0,
            unbilled: 0,
            address: 'playvorda.ru:25814',
            players: 2,
            access: 'friends',
            minecraft: '1.21.1',
            core: 'paper',
            packName: null,
            suspended: false,
            storageUntil: null,
            storageDays: 30, hoursLeft: 3, paidMinutes: 20, autoRenew: false, renewHours: 0, sleepKeepHours: 24, world: null, archived: false, restoring: false,
            lastStartedAt: new Date(now() - 42 * 60_000).toISOString(),
            createdAt: new Date(T0).toISOString(),
          },
          phase: 'running',
          wokeAt: now() - 42 * 60_000,
          sleepAt: 0,
          log: [],
          seq: 0,
          lastTick: now(),
          files: files(),
          jobs: new Map(),
          uploads: new Map(),
        },
      ]
    : [];

const hhmmss = (t: number) => new Date(t).toTimeString().slice(0, 8);
function say(s: MockServer, text: string, at = now()) {
  s.log.push({ seq: ++s.seq, at: new Date(at).toISOString(), text: `[${hhmmss(at)}] ${text}` });
  if (s.log.length > 400) s.log.splice(0, s.log.length - 400);
}
for (const s of S) {
  const t = s.wokeAt;
  say(s, '[Server thread/INFO]: Starting minecraft server version 1.21.1', t);
  say(s, '[Server thread/INFO]: Loading properties', t + 300);
  say(s, '[Server thread/INFO]: Preparing level "world"', t + 2100);
  say(s, '[Server thread/INFO]: Done (6.912s)! For help, type "help"', t + 6900);
  say(s, '[Server thread/INFO]: Steve joined the game', t + 60_000);
  say(s, '[Server thread/INFO]: <Steve> всем привет, я дома', t + 64_000);
  say(s, '[Server thread/INFO]: Saving the game (this may take a moment!)', now() - 30_000);
}

async function balance() {
  const w = await shopMock.wallet_get();
  return { total: w.balance, spendable: w.spendable, plus: w.plus.active };
}

/** Текущее состояние по часам: стройка при пробуждении, засыпание, редкие строки лога. */
function advance(s: MockServer) {
  const t = now();
  if (s.phase === 'waking') {
    const d = t - s.wokeAt;
    if (d > 8000) {
      s.phase = 'running';
      s.view.building = false;
      s.view.address ??= 'playvorda.ru:' + (25801 + S.indexOf(s) + 13);
      say(s, '[Server thread/INFO]: Done (5.204s)! For help, type "help"');
    }
  }
  if (s.phase === 'stopping' && t - s.sleepAt > 3000) {
    s.phase = 'sleeping';
    s.view.players = 0;
  }
  // живой сервер: раз в ~15 с что-нибудь происходит
  if (s.phase === 'running' && t - s.lastTick > 15_000) {
    s.lastTick = t;
    const events = ['[Server thread/INFO]: Saving the game (this may take a moment!)', '[Server thread/INFO]: Saved the game', '[Server thread/INFO]: <Steve> кто со мной в Незер?', '[Server thread/INFO]: Alex_Fox joined the game', '[Server thread/INFO]: Alex_Fox left the game'];
    say(s, events[Math.floor(t / 15_000) % events.length]);
  }
  // задания «доходят» до агента
  for (const j of s.jobs.values()) {
    if ((j.state === 'queued' || j.state === 'taken') && t >= j.readyAt && (s.phase === 'running' || (j.kind !== 'cmd' && s.phase === 'waking' && t - s.wokeAt > 4000))) {
      j.apply?.();
      if (j.state === 'queued' || j.state === 'taken') j.state = 'done';
    }
  }
}

function stateOf(s: MockServer): { state: H.HostState; stage: H.HostStage } {
  if (s.phase === 'running') return { state: 'running', stage: 'ready' };
  if (s.phase === 'stopping') return { state: 'stopping', stage: null };
  if (s.phase === 'sleeping') return { state: 'sleeping', stage: null };
  const d = now() - s.wokeAt;
  if (s.view.building && d < 1500) return { state: 'creating', stage: 'vm' };
  return { state: 'starting', stage: d < 3000 ? 'boot' : d < 5500 ? 'install' : 'launch' };
}

async function view(s: MockServer): Promise<H.HostServer> {
  advance(s);
  const b = await balance();
  const st = stateOf(s);
  const perHour = b.plus ? s.view.plan.perHourPlus : s.view.plan.perHour;
  const playMinutes = Math.floor((b.spendable * 60) / perHour) + s.view.freeMinutes;
  const on = st.state === 'running' || st.state === 'starting';
  return {
    ...s.view,
    ...st,
    perHour,
    playMinutes,
    minutesLeft: on ? playMinutes : null,
    agentOnline: on && (st.stage === 'install' || st.stage === 'launch' || st.stage === 'ready'),
    players: st.state === 'running' ? s.view.players : 0,
    storageUntil: st.state === 'sleeping' ? new Date(now() + 29 * 86_400_000).toISOString() : null,
    // Мок как с включённым хранилищем миров: уснул — мир сохранён (48 МБ)
    world: st.state === 'sleeping' ? { savedAt: new Date(now() - 60_000).toISOString(), size: 48 * 1024 * 1024 } : s.view.world,
  };
}

const find = (id: string) => {
  const s = S.find((x) => x.view.id === id);
  if (!s) throw new Error('Сервер не найден.');
  return s;
};
let jobN = 0;
function job(s: MockServer, kind: H.JobKind, extra: Partial<H.HostJob>, delay: number, apply?: (j: H.HostJob) => void): H.HostJob {
  const j = { id: `job-${++jobN}`, kind, state: 'queued' as const, error: null, path: null, command: null, result: null, ...extra, readyAt: now() + delay } as H.HostJob & { readyAt: number; apply?: () => void };
  j.apply = apply ? () => apply(j) : undefined;
  s.jobs.set(j.id, j);
  const { readyAt: _r, apply: _a, ...out } = j;
  return out;
}
const pub = (j: H.HostJob & { readyAt?: number; apply?: () => void }): H.HostJob => {
  const { readyAt: _r, apply: _a, ...out } = j;
  return { ...out };
};
const parent = (p: string) => (p.includes('/') ? p.slice(0, p.lastIndexOf('/')) : '');
const no = <T>(message: string, code: 'short' | 'busy' | 'off' | 'error' = 'error'): H.HostResult<T> => ({ ok: false, message, code });

/** Списки игроков в файлах сервера меняются командами, как у настоящего Minecraft */
function roster(s: MockServer, file: string, nick: string, add: boolean) {
  let list: { name: string; level?: number }[] = [];
  try {
    list = JSON.parse(s.files.get(file)?.text ?? '[]');
  } catch {
    list = [];
  }
  list = list.filter((x) => x.name.toLowerCase() !== nick.toLowerCase());
  if (add) list.push(file === 'ops.json' ? { name: nick, level: 4 } : { name: nick });
  s.files.set(file, { text: JSON.stringify(list, null, 2) + '\n', mtime: now() });
}
const ONLINE = ['Steve', 'Alex_Fox', 'Lumi'];
function reply(s: MockServer, cmd: string): string[] {
  const [head, ...rest] = cmd.split(/\s+/);
  const arg = rest.join(' ');
  const who = rest[0] ?? '';
  switch (head.toLowerCase()) {
    case 'list':
      return [`[Server thread/INFO]: There are ${s.view.players} of a max of ${s.view.plan.players} players online: ${ONLINE.slice(0, s.view.players).join(', ')}`];
    case 'kick':
    case 'ban': {
      const i = ONLINE.slice(0, s.view.players).findIndex((x) => x.toLowerCase() === who.toLowerCase());
      if (i >= 0) {
        ONLINE.push(ONLINE.splice(i, 1)[0]);
        s.view.players = Math.max(0, s.view.players - 1);
      }
      if (head.toLowerCase() === 'ban') roster(s, 'banned-players.json', who, true);
      return [head.toLowerCase() === 'ban' ? `[Server thread/INFO]: Banned ${who}` : `[Server thread/INFO]: Kicked ${who}`];
    }
    case 'pardon':
      roster(s, 'banned-players.json', who, false);
      return [`[Server thread/INFO]: Unbanned ${who}`];
    case 'say':
      return [`[Server thread/INFO]: [Server] ${arg}`];
    case 'op':
      if (who) roster(s, 'ops.json', who, true);
      return [`[Server thread/INFO]: Made ${arg || 'игрок'} a server operator`];
    case 'deop':
      roster(s, 'ops.json', who, false);
      return [`[Server thread/INFO]: Made ${arg} no longer a server operator`];
    case 'time':
      return ['[Server thread/INFO]: Set the time to 1000'];
    case 'weather':
      return ['[Server thread/INFO]: Set the weather to clear'];
    case 'whitelist':
      return [`[Server thread/INFO]: ${rest[0] === 'off' ? 'Whitelist is now turned off' : rest[0] === 'on' ? 'Whitelist is now turned on' : 'There are 3 whitelisted player(s): Steve, Alex_Fox, Lumi'}`];
    case 'save-all':
      return ['[Server thread/INFO]: Saving the game (this may take a moment!)', '[Server thread/INFO]: Saved the game'];
    case 'help':
      return ['[Server thread/INFO]: /list, /say, /op, /time, /weather, /gamerule, /whitelist, /kick, /ban, /tp, /give'];
    default:
      return [`[Server thread/INFO]: Выполнено: ${cmd}`];
  }
}

type Handlers = { [K in keyof H.HostingCommands]: (a: H.HostingCommands[K][0]) => Promise<H.HostingCommands[K][1]> };

export const hostingMock: Handlers = {
  async hosting_list() {
    await wait(250);
    if (mode === 'off') return { enabled: false, items: [], balance: 0, plus: false };
    for (const s of S) advance(s);
    const b = await balance();
    // Пробник — один раз: взял (сервер с тарифом «Пробный» есть или был) — плашки нет
    const took = S.some((x) => x.view.plan.id === 'trial');
    return { enabled: true, items: await Promise.all(S.map(view)), balance: b.total, plus: b.plus, trial: { ok: !took, why: took ? 'account' : null, hours: 2 } };
  },
  async hosting_create({ name, plan, minecraft, kind, core: modCore, items, pack, eula, hours, autoRenew, renewHours }) {
    await wait(900);
    if (!eula) return no('Чтобы создать сервер, прими лицензионное соглашение Minecraft (EULA).');
    // «Пробный»: самый слабый, 2 часа бесплатно (один раз)
    const trial = plan === 'trial';
    const p = trial ? TRIAL_PLAN : HOST_PLANS.find((x) => x.id === plan);
    if (!p) return no('Выбери тариф.');
    const b = await balance();
    if (!trial && b.spendable < p.perHour) return no(`Для нового сервера на балансе нужно хотя бы ${p.perHour} вордов — час игры на «${p.name}». Пополни баланс.`, 'short');
    if (S.length >= 3) return no('Пока можно держать до 3 серверов. Удали ненужный, чтобы создать новый.');
    // те же проверки, что spec.mjs на сайте
    if ((kind === 'custom' || kind === 'modpack') && modCore && !['fabric', 'forge', 'neoforge'].includes(modCore)) return no('Для модового сервера выбери Fabric, Forge или NeoForge.');
    if (kind === 'custom' && !modCore) return no('Для модового сервера выбери Fabric, Forge или NeoForge.');
    if (kind === 'modpack' && !pack) return no('Выбери сборку.');
    if ((items?.length ?? 0) > 150) return no('На сервере до 150 модов или плагинов.');
    const s: MockServer = {
      view: { id: crypto.randomUUID(), name: name.trim().slice(0, 40) || 'Мой сервер', error: null, building: true, plan: { id: p.id, name: p.name, ram: p.ram, players: p.players, perHour: p.perHour, perHourPlus: Math.round(p.perHour * 0.8) }, freeMinutes: trial ? 120 : 0, unbilled: 0, address: null, players: 0, access: 'friends', minecraft, core: kind === 'plugins' ? 'paper' : kind === 'custom' || kind === 'modpack' ? (modCore ?? 'forge') : 'vanilla', packName: kind === 'modpack' ? (pack?.name ?? null) : kind === 'custom' ? `${items?.length ?? 0} ${plural(items?.length ?? 0, ['мод', 'мода', 'модов'])}` : null, suspended: false, storageUntil: null, storageDays: 30, lastStartedAt: new Date().toISOString(), createdAt: new Date().toISOString(), hoursLeft: trial ? 0 : (hours ?? 1), paidMinutes: 0, autoRenew: !!autoRenew, renewHours: autoRenew ? (renewHours ?? hours ?? 1) : 0, sleepKeepHours: 24, world: null, archived: false, restoring: false },
      phase: 'waking', wokeAt: now(), sleepAt: 0, log: [], seq: 0, lastTick: now(), files: files(), jobs: new Map(), uploads: new Map(),
    };
    S.push(s);
    say(s, '[VORDA] Сервер создан. Ставим Java и Minecraft ' + minecraft + '…');
    return { ok: true, value: await view(s) };
  },
  async hosting_get({ id }) {
    await wait(120);
    return view(find(id));
  },
  async hosting_start({ id }) {
    await wait(500);
    const s = find(id);
    advance(s);
    if (s.phase !== 'sleeping') return no('Сервер уже не спит.');
    const b = await balance();
    if (b.spendable * 60 < s.view.plan.perHour * 10) return no('На балансе меньше, чем на 10 минут игры. Пополни баланс, и сервер проснётся.', 'short');
    s.phase = 'waking';
    s.wokeAt = now();
    s.view.lastStartedAt = new Date().toISOString();
    say(s, '[Server thread/INFO]: Starting minecraft server version 1.21.1');
    return { ok: true, value: await view(s) };
  },
  async hosting_stop({ id }) {
    await wait(400);
    const s = find(id);
    advance(s);
    if (s.phase === 'sleeping' || s.phase === 'stopping') return no('Сервер уже засыпает.');
    s.phase = 'stopping';
    s.sleepAt = now();
    say(s, '[Server thread/INFO]: Stopping server');
    say(s, '[Server thread/INFO]: Saving worlds');
    return { ok: true, value: await view(s) };
  },
  async hosting_delete({ id }) {
    await wait(600);
    const i = S.findIndex((x) => x.view.id === id);
    if (i < 0) return no('Сервер не найден.');
    S.splice(i, 1);
    return { ok: true, value: true };
  },
  async hosting_hours({ id, hours }) {
    await wait(300);
    const s = find(id);
    if (!Number.isInteger(hours) || hours < 1 || hours > 500) return no('Выбери от 1 до 500 часов.');
    const b = await balance();
    if (b.spendable < s.view.plan.perHour) return no(`На балансе меньше, чем на час игры (${s.view.plan.perHour} вордов). Пополни баланс.`, 'short');
    s.view.hoursLeft = Math.min(500, s.view.hoursLeft + hours);
    return { ok: true, value: await view(s) };
  },
  async hosting_renew({ id, on, hours }) {
    await wait(200);
    const s = find(id);
    s.view.autoRenew = on;
    s.view.renewHours = on ? hours || s.view.renewHours || 1 : 0;
    return { ok: true, value: await view(s) };
  },
  async hosting_access({ id, access }) {
    await wait(300);
    const s = find(id);
    s.view.access = access;
    if (s.phase === 'running') say(s, `[Server thread/INFO]: ${access === 'everyone' ? 'Whitelist is now turned off' : 'Whitelist is now turned on'}`);
    return { ok: true, value: await view(s) };
  },
  async hosting_console({ id, after }) {
    await wait(80);
    const s = find(id);
    advance(s);
    const lines = s.log.filter((l) => l.seq > after);
    const st = stateOf(s);
    return { lines, last: lines.length ? lines[lines.length - 1].seq : after, state: st.state, agentOnline: st.state === 'running' || (st.state === 'starting' && st.stage !== 'boot') };
  },
  async hosting_command({ id, command }) {
    await wait(150);
    const s = find(id);
    advance(s);
    const cmd = command.replace(/[\x00-\x1f\x7f]/g, '').trim().replace(/^\/+/, '');
    if (!cmd) return no('Введи команду.');
    if (/^(stop|end|restart)(\s|$)/i.test(cmd)) return no('Чтобы выключить сервер, нажми «Усыпить»: мир сохранится, оплата остановится.');
    if (s.phase !== 'running') return no('Команды принимает только сервер в сети. Разбуди его и дождись флага.');
    return {
      ok: true,
      value: job(s, 'cmd', { command: cmd }, 700, () => {
        say(s, `[Server thread/INFO]: [Консоль] /${cmd}`);
        for (const l of reply(s, cmd)) say(s, l);
      }),
    };
  },
  async hosting_files(a) {
    await wait(150);
    const s = find(a.id);
    advance(s);
    const st = stateOf(s);
    if (!(st.state === 'running' || (st.state === 'starting' && st.stage !== 'boot'))) return no('Файлы открываются, пока сервер включён. Разбуди его и попробуй снова.');
    const path = a.path.replace(/^\/+|\/+$/g, '');
    if (/(^|\/)\.\.?(\/|$)|^[a-z]:/i.test(path)) return no('Такой путь на сервере не открыть.');
    if (a.op === 'ls')
      return {
        ok: true,
        value: job(s, 'ls', { path }, 450, (j) => {
          const dir = s.files.get(path);
          if (!dir?.dir) return Object.assign(j, { state: 'failed', error: 'Такой папки нет.' });
          const entries = [...s.files.entries()].filter(([p]) => p && parent(p) === path).map(([p, f]) => ({ name: p.slice(p.lastIndexOf('/') + 1), dir: !!f.dir, size: f.dir ? 0 : (f.size ?? new Blob([f.text ?? '']).size), mtime: f.mtime }));
          Object.assign(j, { result: { entries } });
        }),
      };
    if (a.op === 'read')
      return {
        ok: true,
        value: job(s, 'read', { path }, 450, (j) => {
          const f = s.files.get(path);
          if (!f || f.dir) return Object.assign(j, { state: 'failed', error: 'Файла нет.' });
          Object.assign(j, { result: f.text === undefined ? { binary: true, size: f.size ?? 0 } : { content: f.text, size: new Blob([f.text]).size, truncated: false } });
        }),
      };
    if (!/\.(properties|json|json5|toml|ya?ml|txt|cfg|conf|ini|mcmeta|snbt)$/i.test(path)) return no('Менять можно только файлы настроек: .properties, .json, .toml, .yml, .txt, .cfg.');
    if (a.op !== 'write') return no('Неизвестное действие с файлом.');
    if (a.content.length > 64 * 1024) return no('Файл настроек — до 64 КБ текста.');
    const content = a.content;
    return {
      ok: true,
      value: job(s, 'write', { path }, 500, () => {
        s.files.set(path, { text: content, mtime: now() });
        say(s, `[VORDA] Файл ${path} сохранён — изменения применятся после перезапуска сервера.`);
      }),
    };
  },
  async hosting_job({ id, job: jid }) {
    await wait(60);
    const s = find(id);
    advance(s);
    const j = s.jobs.get(jid);
    if (!j) throw new Error('Задание не найдено.');
    return pub(j);
  },
  async hosting_world_last({ id }) {
    const s = find(id);
    advance(s);
    const list = [...s.uploads.values()].filter((u) => u.state !== 'canceled');
    const u = list[list.length - 1];
    if (u?.jobId && s.jobs.get(u.jobId)?.state === 'done') u.state = 'done';
    return u ? { ...u } : null;
  },
  async hosting_world_begin({ id, name, size }) {
    await wait(250);
    const s = find(id);
    if (size > 300 * 1024 * 1024) return no('Мир больше 300 МБ — так его пока не перенести. Удали лишние измерения или напиши в поддержку.');
    for (const u of s.uploads.values()) if (u.state === 'open' || u.state === 'ready') u.state = 'canceled';
    const u: H.WorldUpload = { id: `up-${now()}`, name: name.slice(0, 60) || 'Мир', size, chunks: Math.max(1, Math.ceil(size / (256 * 1024))), chunk: 256 * 1024, received: 0, state: 'open', jobId: null };
    s.uploads.set(u.id, u);
    return { ok: true, value: { ...u } };
  },
  async hosting_world_part({ id, upload, n }) {
    await wait(25);
    const u = find(id).uploads.get(upload);
    if (!u || u.state !== 'open') return no('Загрузка не найдена — начни перенос заново.');
    u.received = Math.max(u.received, n + 1);
    return { ok: true, value: { ...u } };
  },
  async hosting_world_done({ id, upload }) {
    await wait(300);
    const s = find(id);
    const u = s.uploads.get(upload);
    if (!u || u.state !== 'open') return no('Эта загрузка уже закончена.');
    if (u.received < u.chunks) return no(`Пришло ${u.received} из ${u.chunks} частей — продолжи загрузку.`);
    u.state = 'ready';
    const j = job(s, 'world', {}, 2500, () => {
      u.state = 'done';
      say(s, `[VORDA] Мир «${u.name}» перенесён с ПК. Прежний мир сохранён в бэкап.`);
      say(s, '[Server thread/INFO]: Preparing level "world"');
      say(s, '[Server thread/INFO]: Done (4.118s)! For help, type "help"');
    });
    u.jobId = j.id;
    return { ok: true, value: { upload: { ...u }, job: j } };
  },
  async hosting_world_cancel({ id, upload }) {
    const u = find(id).uploads.get(upload);
    if (u && (u.state === 'open' || u.state === 'ready')) u.state = 'canceled';
  },
  async hosting_world_pack({ name }) {
    // ядро упаковывает мир в .zip; в браузере — «упаковали» за секунду
    await wait(900);
    const size = 18_400_000 + Math.floor(Math.random() * 2_000_000);
    return { token: `mock-${now()}`, name, size, sha256: 'a'.repeat(64), chunks: Math.ceil(size / (256 * 1024)) };
  },
  async hosting_world_chunk() {
    return 'AAAA';
  },
  async hosting_world_drop() {},
};
