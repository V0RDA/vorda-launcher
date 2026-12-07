// «Скачать мир» с Витрины в один клик (docs/features/cloud-worlds.md §4): нужна та же сборка, что у автора.
//   сборка каталога VORDA (pack.catalog) — уже стоит → мир сразу в неё; нет → ставим сборку и, когда она встанет, мир;
//   своя сборка автора — ищем у игрока сборку с той же версией Minecraft и загрузчиком, иначе честно говорим, какую создать.
// Мир всегда ложится новой папкой («Имя», «Имя (2)»…): чужое не перезаписывается.
import { app } from '../state/app.svelte';
import { call } from '../bridge';
import { loaderOf, pickInstance } from './worldPick';
import { hall, type Work } from './hall';

export type InstallStage = { stage: 'pack'; name: string } | { stage: 'world' } | { stage: 'done'; slug: string; folder: string };

const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

export async function installWorld(w: Work, onstage: (s: InstallStage) => void, timeoutMs = 45 * 60_000): Promise<{ slug: string; folder: string }> {
  const pack = w.world?.pack ?? null;
  let inst = pickInstance(app.library, pack, w.mc);
  if (!inst) {
    if (!pack?.catalog) {
      const what = `Minecraft ${pack?.mc || w.mc || '?'}${pack?.loader ? ' · ' + loaderOf(pack.loader) : ''}`;
      throw new Error(`Нужна сборка ${what}${pack?.name ? ` (как «${pack.name}» у автора)` : ''}. Создай её в «Добавить сборку» и нажми ещё раз.`);
    }
    onstage({ stage: 'pack', name: pack.name || pack.catalog });
    if (!app.library.some((i) => i.packId === pack.catalog)) await call('install_pack', { id: pack.catalog });
    const until = Date.now() + timeoutMs;
    while (!(inst = pickInstance(app.library, pack, w.mc))) {
      const broken = app.library.find((i) => i.packId === pack.catalog && i.state === 'error');
      if (broken) throw new Error(`Сборка «${broken.name}» не установилась: ${broken.error ?? 'ошибка установки'}. Мир поставим, когда она встанет.`);
      if (Date.now() > until) throw new Error('Сборка ставится слишком долго — нажми «Скачать мир» ещё раз, когда она будет готова.');
      await sleep(2000);
      await app.refreshLibrary().catch(() => {});
    }
  }
  onstage({ stage: 'world' });
  const folder = await hall.worldInstall(inst.slug, w.id, w.title);
  onstage({ stage: 'done', slug: inst.slug, folder });
  return { slug: inst.slug, folder };
}
