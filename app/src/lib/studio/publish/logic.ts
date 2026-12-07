// Студия: publish — логика экрана без Svelte (тесты — logic.test.ts).
import type {
  Badge,
  Diagnosis,
  Finding,
  Overview,
  Plan,
  PlanFile,
  Preset,
  Trial,
} from "./types";

export const PRESETS: {
  id: Exclude<Preset, "">;
  title: string;
  hint: string;
}[] = [
  {
    id: "weak",
    title: "Слабый ПК",
    hint: "Дальность 6, быстрая графика, без облаков",
  },
  {
    id: "normal",
    title: "Обычный",
    hint: "Дальность 10, красиво, но не тяжело",
  },
  {
    id: "pretty",
    title: "Красиво",
    hint: "Дальность 16, облака и сглаживание текстур",
  },
  {
    id: "mine",
    title: "Мои",
    hint: "Твои настройки графики и звука как есть (без личного)",
  },
];

/** 612 МБ, 1,4 ГБ, 12 КБ */
export function bytes(n: number): string {
  if (!Number.isFinite(n) || n <= 0) return "0 КБ";
  const kb = n / 1024;
  if (kb < 1024) return `${Math.max(1, Math.round(kb))} КБ`;
  const mb = kb / 1024;
  if (mb < 1024) return `${Math.round(mb)} МБ`;
  return `${(mb / 1024).toFixed(1).replace(".", ",")} ГБ`;
}

export function plural(
  n: number,
  one: string,
  few: string,
  many: string,
): string {
  const a = Math.abs(n) % 100;
  const b = a % 10;
  if (a > 10 && a < 20) return many;
  if (b === 1) return one;
  if (b >= 2 && b <= 4) return few;
  return many;
}

/** 07.12.2026 */
export function dateRu(iso: string | null | undefined): string {
  if (!iso) return "";
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return "";
  const p = (x: number) => String(x).padStart(2, "0");
  return `${p(d.getDate())}.${p(d.getMonth() + 1)}.${d.getFullYear()}`;
}

/** 1 мин 48 с */
export function duration(s: number | null | undefined): string {
  if (s == null || s < 0) return "";
  const m = Math.floor(s / 60);
  const r = Math.round(s % 60);
  return m ? `${m} мин${r ? ` ${r} с` : ""}` : `${r} с`;
}

export function counts(d: Diagnosis | null) {
  const f = d?.findings ?? [];
  return {
    fatal: f.filter((x) => x.severity === "fatal").length,
    warning: f.filter((x) => x.severity === "warning").length,
    info: f.filter((x) => x.severity === "info").length,
  };
}

export type StepState = "done" | "current" | "todo" | "locked";
export interface Step {
  id: "first" | "check" | "version" | "release";
  title: string;
  state: StepState;
  text: string;
}

/** Последний пробный запуск этой же сборки (по отпечатку состава). */
export function trialFor(trials: Trial[], fingerprint: string): Trial | null {
  for (let i = trials.length - 1; i >= 0; i--)
    if (trials[i].fingerprint === fingerprint) return trials[i];
  return null;
}

export function trialText(t: Trial | null): string {
  if (!t) return "Для этой версии сборки ещё не запускали";
  if (t.crashed) return `Вылет${t.crashTitle ? `: ${t.crashTitle}` : ""}`;
  if (!t.reachedMenu) return "Игра не дошла до главного меню";
  return `До меню за ${duration(t.secondsToMenu) || "неизвестное время"} · ${dateRu(t.at)} · лаунчер ${t.launcher}`;
}

/** Путь к выпуску: 4 шага. Выпуск заперт, пока в диагностике есть «не запустится». */
/** `catalog` — этап 2 (флаг VITE_VORDA_STUDIO_CATALOG): в шаге «Выпуск» есть заявка в каталог VORDA. */
export function steps(
  o: Overview,
  d: Diagnosis | null,
  catalog = false,
): Step[] {
  const fr = o.firstRun;
  const firstDone = fr.ships.length > 0;
  const c = counts(d);
  const trial = trialFor(o.state.trials, o.fingerprint);
  const checked = d !== null && d.fingerprint === o.fingerprint;
  const checkDone =
    checked && c.fatal === 0 && !!trial?.reachedMenu && !trial.crashed;
  const changed = !o.lastRelease || o.lastRelease.fingerprint !== o.fingerprint;
  const versionDone = !changed;
  const first: Step = {
    id: "first",
    title: "Первое впечатление",
    state: firstDone ? "done" : "todo",
    text: firstDone
      ? `В выпуск уйдут: ${fr.ships.map(shipTitle).join(", ")}`
      : "Настройки и клавиши для новичка, меню, серверы, стартовая книга",
  };
  const checkText = !checked
    ? "Диагностика без запуска и пробный запуск"
    : `${o.mods} ${plural(o.mods, "мод", "мода", "модов")}: ${c.fatal ? `${c.fatal} ${plural(c.fatal, "ошибка", "ошибки", "ошибок")}, ` : "ошибок нет, "}${c.warning} ${plural(c.warning, "предупреждение", "предупреждения", "предупреждений")} · ${trial ? trialText(trial).toLowerCase() : "пробный запуск не делали"}`;
  const check: Step = {
    id: "check",
    title: "Проверка",
    state: checkDone ? "done" : "todo",
    text: checkText,
  };
  const version: Step = {
    id: "version",
    title: "Версия и изменения",
    state: versionDone ? "done" : "todo",
    text: versionDone
      ? `Зафиксирована ${o.lastRelease!.version} · ${dateRu(o.lastRelease!.at)}`
      : o.lastRelease
        ? `С ${o.lastRelease.version}: ${changeLine(o)}`
        : "Первая версия: номер и список изменений",
  };
  const release: Step = {
    id: "release",
    title: "Выпуск",
    state: c.fatal > 0 ? "locked" : "todo",
    text:
      c.fatal > 0
        ? "Сначала исправь ошибки проверки — сборка у игроков не запустится"
        : `${catalog ? "Каталог VORDA (с модерацией), " : ""}.mrpack для Modrinth, .zip для CurseForge, страница проекта`,
  };
  const list = [first, check, version, release];
  const cur = list.find((s) => s.state === "todo");
  if (cur) cur.state = "current";
  return list;
}

export function changeLine(o: Overview): string {
  const ch = o.changes;
  const parts: string[] = [];
  if (ch.added.length)
    parts.push(
      `+${ch.added.length} ${plural(ch.added.length, "мод", "мода", "модов")}`,
    );
  if (ch.removed.length) parts.push(`−${ch.removed.length}`);
  if (ch.updated.length) parts.push(`обновлено ${ch.updated.length}`);
  const files =
    ch.filesAdded.length + ch.filesRemoved.length + ch.filesChanged.length;
  if (files)
    parts.push(`конфиги: ${files} ${plural(files, "файл", "файла", "файлов")}`);
  if (ch.base) parts.push(ch.base);
  return parts.length ? parts.join(", ") : "без изменений";
}

export function shipTitle(path: string): string {
  if (path === "options.txt") return "настройки";
  if (path === "servers.dat") return "серверы";
  if (path.includes("starter_book")) return "книга";
  if (path.includes("vorda_studio_menu")) return "меню";
  return path;
}

export function badgeText(
  b: Badge,
  o: Pick<Overview, "verified">,
): { title: string; text: string } {
  if (b === "verified")
    return {
      title: "Проверено VORDA",
      text: `${dateRu(o.verified?.at)} · лаунчер ${o.verified?.launcher ?? ""} · стенд команды`,
    };
  if (b === "stale")
    return {
      title: `Было проверено${o.verified?.version ? ` · ${o.verified.version}` : ""}`,
      text: "Состав сборки изменился — значок вернётся после проверки командой",
    };
  return {
    title: "«Проверено VORDA»",
    text: "Получит версия, которую команда запустила на стенде",
  };
}

/** «key.keyboard.z» → «Z», «key.mouse.left» → «ЛКМ», старые числовые коды → как есть. */
export function keyLabel(value: string): string {
  const v = value.trim();
  const mouse: Record<string, string> = {
    "key.mouse.left": "ЛКМ",
    "key.mouse.right": "ПКМ",
    "key.mouse.middle": "СКМ",
  };
  if (mouse[v]) return mouse[v];
  if (v === "key.keyboard.unknown" || v === "") return "—";
  const m = /^key\.keyboard\.(.+)$/.exec(v);
  if (!m) return v;
  const k = m[1];
  const named: Record<string, string> = {
    space: "Пробел",
    "left.shift": "Shift",
    "left.control": "Ctrl",
    "left.alt": "Alt",
    tab: "Tab",
    escape: "Esc",
    enter: "Enter",
    backspace: "⌫",
    "grave.accent": "`",
  };
  if (named[k]) return named[k];
  if (/^keypad\./.test(k)) return "Num " + k.slice(7);
  return k.length <= 3 ? k.toUpperCase() : k.replace(/\./g, " ");
}

/** «key_key.jump» → «прыжок»; моды — «key.jei.showRecipe» → «jei: showRecipe». */
export function actionLabel(key: string): string {
  const id = key.replace(/^key_/, "");
  const known: Record<string, string> = {
    "key.jump": "Прыжок",
    "key.sneak": "Присесть",
    "key.sprint": "Бег",
    "key.inventory": "Инвентарь",
    "key.drop": "Выбросить",
    "key.chat": "Чат",
    "key.attack": "Атака",
    "key.use": "Использовать",
    "key.forward": "Вперёд",
    "key.back": "Назад",
    "key.left": "Влево",
    "key.right": "Вправо",
    "key.swapOffhand": "Сменить руку",
    "key.playerlist": "Список игроков",
    "key.command": "Команда",
    "key.screenshot": "Скриншот",
    "key.togglePerspective": "Вид",
    "key.advancements": "Достижения",
    "key.pickItem": "Выбрать блок",
    "key.fullscreen": "Полный экран",
    "key.socialInteractions": "Игроки рядом",
  };
  if (known[id]) return known[id];
  const parts = id.replace(/^key\./, "").split(".");
  return parts.length > 1
    ? `${parts[0]}: ${parts.slice(1).join(" ")}`
    : parts[0];
}

/** Клавиши автора, которые не стоят по умолчанию у игры, — их и показываем (остальное шум). */
const VANILLA: Record<string, string> = {
  "key_key.jump": "key.keyboard.space",
  "key_key.sneak": "key.keyboard.left.shift",
  "key_key.sprint": "key.keyboard.left.control",
  "key_key.inventory": "key.keyboard.e",
  "key_key.drop": "key.keyboard.q",
  "key_key.chat": "key.keyboard.t",
  "key_key.attack": "key.mouse.left",
  "key_key.use": "key.mouse.right",
  "key_key.forward": "key.keyboard.w",
  "key_key.back": "key.keyboard.s",
  "key_key.left": "key.keyboard.a",
  "key_key.right": "key.keyboard.d",
  "key_key.swapOffhand": "key.keyboard.f",
  "key_key.playerlist": "key.keyboard.tab",
  "key_key.command": "key.keyboard.slash",
  "key_key.screenshot": "key.keyboard.f2",
  "key_key.togglePerspective": "key.keyboard.f5",
  "key_key.advancements": "key.keyboard.l",
  "key_key.pickItem": "key.mouse.middle",
  "key_key.fullscreen": "key.keyboard.f11",
  "key_key.socialInteractions": "key.keyboard.p",
  "key_key.saveToolbarActivator": "key.keyboard.c",
  "key_key.loadToolbarActivator": "key.keyboard.x",
  "key_key.spectatorOutlines": "key.keyboard.unknown",
  "key_key.smoothCamera": "key.keyboard.unknown",
};
export function changedKeys(keys: [string, string][]): [string, string][] {
  return keys.filter(
    ([k, v]) =>
      !/^key_key\.hotbar\.\d$/.test(k) &&
      VANILLA[k] !== v &&
      v !== "key.keyboard.unknown",
  );
}

export function planGroups(
  plan: Plan,
): { decision: PlanFile["decision"]; title: string; files: PlanFile[] }[] {
  const order: [PlanFile["decision"], string][] = [
    ["blocked", "Мешают выпуску"],
    ["embed", "Внутри архива"],
    ["link", "Ссылкой на площадку"],
    ["skip", "Не входят в выпуск"],
  ];
  return order
    .map(([decision, title]) => ({
      decision,
      title,
      files: plan.files.filter((f) => f.decision === decision),
    }))
    .filter((g) => g.files.length);
}

export function licenseText(f: PlanFile): string {
  if (f.license) return f.license;
  return f.licenseClass === "unknown"
    ? "не указана"
    : f.licenseClass === "open"
      ? "открытая"
      : "закрытая";
}

export function foundText(f: PlanFile): string {
  return {
    modrinth: "Modrinth",
    curseforge: "CurseForge",
    both: "Modrinth и CurseForge",
    none: "нигде не найден",
  }[f.foundOn];
}

/** Тон замечания → цвет */
export function tone(f: Pick<Finding, "severity">): "bad" | "warn" | "mut" {
  return f.severity === "fatal"
    ? "bad"
    : f.severity === "warning"
      ? "warn"
      : "mut";
}

/** Строки книги ↔ текст: страницы разделяются строкой «---». */
export function pagesFromText(text: string): string[] {
  return text
    .split(/\n-{3,}\n/)
    .map((p) => p.trim())
    .filter(Boolean)
    .slice(0, 50);
}

export function pagesToText(pages: string[]): string {
  return pages.join("\n---\n");
}

/** Адрес сервера: host или host:port, только безопасные символы (как в ядре). */
export function validAddress(a: string): boolean {
  const t = a.trim();
  return t.length > 0 && t.length <= 255 && /^[A-Za-z0-9.\-:_[\]]+$/.test(t);
}

export function validVersion(v: string): boolean {
  const t = v.trim();
  return t.length > 0 && t.length <= 24 && /^\d[0-9A-Za-z.+-]*$/.test(t);
}

/** options.txt новичка → строки «как увидит игрок» (для вкладки «Глазами игрока»). */
export function optionsSummary(txt: string): [string, string][] {
  const v = new Map<string, string>();
  for (const line of txt.split(/\r?\n/)) {
    const i = line.indexOf(":");
    if (i > 0) v.set(line.slice(0, i), line.slice(i + 1));
  }
  const out: [string, string][] = [];
  const rd = v.get("renderDistance");
  const sd = v.get("simulationDistance");
  if (rd)
    out.push([
      "Дальность",
      `${rd} ${plural(Number(rd), "чанк", "чанка", "чанков")}${sd ? ` · симуляция ${sd}` : ""}`,
    ]);
  const gm = v.get("graphicsMode");
  const fancy = v.get("fancyGraphics");
  if (gm !== undefined)
    out.push([
      "Графика",
      (
        { "0": "Быстрая", "1": "Детальная", "2": "Сверхдетальная" } as Record<
          string,
          string
        >
      )[gm] ?? gm,
    ]);
  else if (fancy !== undefined)
    out.push(["Графика", fancy === "true" ? "Детальная" : "Быстрая"]);
  const lang = v.get("lang");
  out.push([
    "Язык",
    !lang
      ? "как в игре — английский"
      : /^ru_ru$/i.test(lang)
        ? "Русский"
        : /^en_us$/i.test(lang)
          ? "English"
          : lang,
  ]);
  const jump = v.get("autoJump");
  if (jump !== undefined)
    out.push(["Автопрыжок", jump === "true" ? "вкл." : "выкл."]);
  const music = v.get("soundCategory_music");
  if (music !== undefined && !Number.isNaN(Number(music)))
    out.push(["Музыка", `${Math.round(Number(music) * 100)} %`]);
  const keys = [...v.keys()].filter((k) => k.startsWith("key_")).length;
  if (keys) out.push(["Клавиши", `${keys} — как у автора`]);
  try {
    const packs = (JSON.parse(v.get("resourcePacks") ?? "[]") as string[])
      .filter((p) => p.startsWith("file/"))
      .map((p) => p.slice(5).replace(/.zip$/i, ""));
    if (packs.length)
      out.push([
        "Ресурспаки",
        packs
          .map((p) => (p === "vorda_studio_menu" ? "меню сборки" : p))
          .join(", "),
      ]);
  } catch {
    /* список ресурспаков не JSON — не показываем */
  }
  return out;
}
