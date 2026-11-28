// «Переезд»: состояние экрана и задачи переноса. Живёт вне листа — перенос идёт и с закрытым окном,
// по окончании — уведомление с «Открыть».
import { call, type MigrateLauncher, type MigrateParts, type MigrateScan, type MigrateStatus, type Verdict } from '../bridge';
import { app } from '../state/app.svelte';
import { toasts } from '../state/toasts.svelte';
import { ui } from '../state/ui.svelte';
import { buildItems, initialSelection, selectedPacks } from './logic';

class MigrateState {
  scan = $state.raw<MigrateScan | null>(null);
  scanning = $state(false);
  error = $state<string | null>(null);
  selected = $state<Record<string, boolean>>({});
  conflicts = $state<Record<string, 'rename' | 'skip'>>({});
  versions = $state<Record<string, string>>({});
  parts = $state<MigrateParts>({ worlds: true, packs: true, screenshots: true });
  status = $state.raw<MigrateStatus | null>(null);
  /** Проверка совместимости перенесённых: slug → вердикт ядра */
  verdicts = $state.raw<Record<string, Verdict>>({});
  starting = $state(false);
  private timer: ReturnType<typeof setInterval> | null = null;
  /** Итог, который игрок уже закрыл («К списку сборок»): не показывать его снова при открытии */
  private dismissed: string | null = null;

  get running() {
    return !!this.status?.running;
  }

  async rescan() {
    this.scanning = true;
    this.error = null;
    try {
      const r = await call('migrate_scan');
      this.scan = r;
      this.selected = { ...initialSelection(r.launchers), ...this.manualSelection() };
    } catch (e) {
      this.error = (e as Error).message;
      this.scan ??= { launchers: [], pending: [], elapsedMs: 0 };
    } finally {
      this.scanning = false;
    }
    // Перенос мог идти, пока окно было закрыто
    if (!this.status) void this.poll();
  }

  /** Сборки, добавленные вручную, переживают «Искать снова». */
  manual = $state.raw<MigrateLauncher[]>([]);
  private manualSelection() {
    return initialSelection(this.manual);
  }

  get launchers(): MigrateLauncher[] {
    const found = this.scan?.launchers ?? [];
    const ids = new Set(found.flatMap((l) => l.packs.map((p) => p.id)));
    return [...this.manual.map((l) => ({ ...l, packs: l.packs.filter((p) => !ids.has(p.id)) })).filter((l) => l.packs.length), ...found];
  }

  async addFolder(path: string) {
    const list = await call('migrate_inspect', { path });
    this.manual = [...list, ...this.manual.filter((m) => !list.some((l) => l.root === m.root))];
    this.selected = { ...this.selected, ...initialSelection(list) };
    this.scan ??= { launchers: [], pending: [], elapsedMs: 0 };
    return list.reduce((n, l) => n + l.packs.length, 0);
  }

  async pickFolder() {
    const path = await call('migrate_pick_folder');
    return path ? this.addFolder(path) : null;
  }

  async start(items = buildItems(selectedPacks(this.launchers, this.selected), this.conflicts, this.versions)) {
    if (!items.length || this.starting) return;
    this.starting = true;
    this.error = null;
    this.verdicts = {};
    try {
      await call('migrate_start', { items, parts: { ...this.parts } });
      await this.poll();
    } catch (e) {
      this.error = (e as Error).message;
    } finally {
      this.starting = false;
    }
  }

  resume(slug: string) {
    return this.start([{ id: `resume:${slug}` }]);
  }

  async discard(slug: string) {
    await call('migrate_discard', { slug });
    if (this.scan) this.scan = { ...this.scan, pending: this.scan.pending.filter((p) => p.slug !== slug) };
  }

  cancel() {
    void call('migrate_cancel');
  }

  /** Закрыть итог и вернуться к списку (найденное пересчитать: часть уже перенесена). */
  reset() {
    this.dismissed = this.status?.jobId ?? null;
    this.status = null;
    this.verdicts = {};
    void this.rescan();
  }

  private async poll() {
    const s = await call('migrate_status').catch(() => null);
    this.status = s && (s.running || s.jobId !== this.dismissed) ? s : null;
    if (s?.running && !this.timer) {
      this.timer = setInterval(() => void this.tick(), 400);
    }
  }

  private async tick() {
    const s = await call('migrate_status').catch(() => null);
    const was = this.status?.running;
    this.status = s;
    if (s?.running) return;
    if (this.timer) clearInterval(this.timer);
    this.timer = null;
    if (was && s) await this.finished(s);
  }

  private async finished(s: MigrateStatus) {
    await app.refreshLibrary();
    const ok = s.results.filter((r) => r.ok && !r.skipped && r.slug);
    // Совместимость модов: та же проверка, что после создания сборки
    const verdicts: Record<string, Verdict> = {};
    await Promise.all(
      ok.map(async (r) => {
        const v = await call('instance_verify', { slug: r.slug! }).catch(() => null);
        if (v) verdicts[r.slug!] = v;
      }),
    );
    this.verdicts = verdicts;
    if (ui.overlay !== 'migrate' && ok.length) {
      toasts.ok(ok.length === 1 ? `«${ok[0].name}» перенесена` : `Перенесено сборок: ${ok.length}`, 'Уже в Библиотеке — можно играть.', { label: 'Итог', run: () => ui.open('migrate') });
    }
  }
}

export const migrate = new MigrateState();

const OFFERED = 'vorda.migrate.offered';

/** Первый запуск: тихо ищем другие лаунчеры и один раз предлагаем перенести сборки. */
export async function offerOnce() {
  try {
    if (localStorage.getItem(OFFERED)) return;
    localStorage.setItem(OFFERED, '1');
  } catch {
    return;
  }
  const r = await call('migrate_scan').catch(() => null);
  const fresh = r?.launchers.flatMap((l) => l.packs.filter((p) => !p.migrated).map(() => l.title)) ?? [];
  if (!r || !fresh.length) return;
  migrate.scan = r;
  migrate.selected = initialSelection(r.launchers);
  const names = [...new Set(fresh)].slice(0, 2).join(' и ');
  toasts.show({ title: `Нашли сборки в ${names}`, text: `${fresh.length} шт. — перенесём с модами, мирами и настройками. Старый лаунчер не тронем.`, icon: 'swap', ms: 15000, action: { label: 'Перенести', run: () => ui.open('migrate') } });
}
