// «Переезд»: чистые функции экрана — размеры, скорость, выбор, заявка ядру (тесты: logic.test.ts).
import type { MigrateItem, MigrateLauncher, MigratePack, MigrateParts, MigrateStatus } from '../bridge/migrate';
import { plural } from '../logic/text';

const KB = 1024;
const MB = KB * 1024;
const GB = MB * 1024;

/** 512 КБ · 37 МБ · 1,4 ГБ */
export function bytes(n: number): string {
  if (n >= GB) return `${(n / GB).toFixed(n >= 100 * GB ? 0 : 1).replace('.', ',')} ГБ`;
  if (n >= MB) return `${Math.round(n / MB)} МБ`;
  if (n >= KB) return `${Math.round(n / KB)} КБ`;
  return `${Math.round(n)} Б`;
}

export function speed(bps: number): string {
  return bps > 0 ? `${bytes(bps)}/с` : '';
}

/** ≈ 40 с · ≈ 3 мин · ≈ 1 ч 5 мин */
export function eta(sec: number | null): string {
  if (sec === null || !Number.isFinite(sec)) return '';
  if (sec < 60) return `≈ ${Math.max(1, Math.round(sec))} с`;
  const min = Math.round(sec / 60);
  if (min < 60) return `≈ ${min} мин`;
  return `≈ ${Math.floor(min / 60)} ч ${min % 60} мин`;
}

/** Сколько займёт сборка с выбранными частями (моды, конфиги и настройки — всегда). */
export function packBytes(p: MigratePack, parts: MigrateParts): number {
  return p.sizes.core + (parts.worlds ? p.sizes.worlds : 0) + (parts.packs ? p.sizes.packs : 0) + (parts.screenshots ? p.sizes.screenshots : 0);
}

/** По умолчанию отмечаем то, чего ещё нет в VORDA; уже перенесённые — нет. */
export function initialSelection(launchers: MigrateLauncher[]): Record<string, boolean> {
  const out: Record<string, boolean> = {};
  for (const l of launchers) for (const p of l.packs) out[p.id] = !p.migrated;
  return out;
}

export function selectedPacks(launchers: MigrateLauncher[], selected: Record<string, boolean>): MigratePack[] {
  return launchers.flatMap((l) => l.packs.filter((p) => selected[p.id]));
}

export function summary(launchers: MigrateLauncher[], selected: Record<string, boolean>, parts: MigrateParts) {
  const packs = selectedPacks(launchers, selected);
  return { count: packs.length, bytes: packs.reduce((n, p) => n + packBytes(p, parts), 0), needVersion: packs.filter((p) => !p.minecraft).length };
}

/** Заявка ядру: конфликт и поправки версии — только там, где игрок их задал или где они нужны. */
export function buildItems(packs: MigratePack[], conflicts: Record<string, 'rename' | 'skip'>, versions: Record<string, string>): MigrateItem[] {
  return packs.map((p) => {
    const it: MigrateItem = { id: p.id, conflict: conflicts[p.id] ?? 'rename' };
    if (!p.minecraft && versions[p.id]) {
      it.minecraft = versions[p.id];
      it.loader = p.loader;
    }
    return it;
  });
}

/** Что сказать о сборке в списке: версия, загрузчик, моды, миры. */
export function packLine(p: MigratePack): string[] {
  const loader = { vanilla: 'Без модов', fabric: 'Fabric', forge: 'Forge', neoforge: 'NeoForge', quilt: 'Quilt' }[p.loader];
  const out = [p.minecraft ? `Minecraft ${p.minecraft}` : 'Версия не определена', p.loader === 'vanilla' ? loader : `${loader}${p.loaderVersion ? ' ' + p.loaderVersion : ''}`];
  if (p.mods) out.push(`${p.mods} ${plural(p.mods, ['мод', 'мода', 'модов'])}`);
  if (p.worlds) out.push(`${p.worlds} ${plural(p.worlds, ['мир', 'мира', 'миров'])}`);
  return out;
}

/** Доля 0–1 для полосы прогресса. */
export function fraction(s: MigrateStatus): number {
  if (s.stage === 'prepare' && s.prepare && s.prepare[1] > 0) return Math.min(1, s.prepare[0] / s.prepare[1]);
  if (s.stage === 'done') return 1;
  return s.bytesTotal > 0 ? Math.min(1, s.bytesDone / s.bytesTotal) : s.filesTotal > 0 ? s.filesDone / s.filesTotal : 0;
}

/** Цвет и буквы значка лаунчера (без логотипов — их права у авторов). */
export function brandMark(brand: string, title: string): { text: string; hue: number } {
  const hues: Record<string, number> = { prism: 150, 'ely-prism': 200, 'multi-mc': 30, 'poly-mc': 270, fjord: 190, 'polly-mc': 300, 'at-launcher': 220, 'gd-launcher': 45, modrinth: 140, 'curse-forge': 20, official: 100, 't-launcher': 210, legacy: 0, 'sk-launcher': 340, folder: 60 };
  const text = title.replace(/[^A-Za-zА-Яа-я0-9 ]/g, '').split(/\s+/).filter(Boolean).slice(0, 2).map((w) => w[0]).join('').toUpperCase() || '?';
  return { text, hue: hues[brand] ?? 230 };
}
