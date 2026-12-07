<!-- Копии мира в облаке (концепт 2A «лента копий»): когда, с какого ПК, сколько весит и сколько ушло нового.
     Любую — вернуть поверх (прежний мир — в Машину времени) или новым миром рядом; до трёх — закрепить, чтобы не ушли
     при смене копий. Восстановление не требует действующей VORDA+ в льготные дни. -->
<script lang="ts">
  import Sheet from '../components/Sheet.svelte';
  import Icon from '../icons/Icon.svelte';
  import { toasts } from '../state/toasts.svelte';
  import { cloud, cloudApi, bytes, type CloudWorld, type VersionView } from './cloud.svelte';

  let { slug, folder, world, canWrite, onclose }: { slug: string; folder: string; world: CloudWorld; canWrite: boolean; onclose: () => void } = $props();

  let list = $state<VersionView[] | null>(null);
  let error = $state('');
  let busy = $state<string | null>(null);
  let sure = $state<string | null>(null);

  async function load() {
    try {
      list = (await cloudApi.world(world.id)).history.filter((v) => v.state === 'ready');
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }
  $effect(() => {
    void world.id;
    void load();
  });

  async function act(id: string, run: () => Promise<unknown>) {
    busy = id;
    try {
      await run();
      await load();
    } catch (e) {
      toasts.error('Облако', e instanceof Error ? e.message : String(e));
    } finally {
      busy = null;
      sure = null;
    }
  }
  const when = (iso: string) => new Date(iso).toLocaleString('ru-RU', { day: 'numeric', month: 'long', hour: '2-digit', minute: '2-digit' });
  const pinned = $derived(list?.filter((v) => v.pinned).length ?? 0);
</script>

<Sheet title="Копии «{world.name}»" width={640} {onclose}>
  {#if error}
    <p class="err"><Icon name="alert" size={16} />{error}</p>
  {:else if !list}
    <p class="muted"><Icon name="loader" size={16} />Читаем облако…</p>
  {:else}
    <ol class="tl">
      {#each list as v (v.id)}
        <li class:head={v.head}>
          <span class="dot" aria-hidden="true"></span>
          <div class="card">
            <div class="top">
              <b>{when(v.createdAt)}</b>
              {#if v.head}<span class="tag">сейчас в облаке</span>{/if}
              {#if v.pinned}<span class="tag pin"><Icon name="star" size={12} />закреплена</span>{/if}
              {#if v.keptUntil && !v.head}<span class="tag">хранится до {new Date(v.keptUntil).toLocaleDateString('ru-RU', { day: 'numeric', month: 'long' })}</span>{/if}
            </div>
            <span class="meta mono">{v.device.name ?? 'ПК'} · {v.files} файлов · мир {bytes(v.rawBytes)} · новое {bytes(v.newBytes)}</span>
            <div class="acts">
              {#if sure === v.id}
                <span class="muted">Мир «{folder}» станет таким. Нынешний — в Машину времени.</span>
                <button class="btn sm ghost" onclick={() => (sure = null)}>Нет</button>
                <button class="btn sm primary" disabled={!!busy} onclick={() => act(v.id, () => cloud.restore(slug, folder, v.id, null))}>Вернуть</button>
              {:else}
                <button class="btn sm fx" disabled={!!busy} onclick={() => (sure = v.id)}><Icon name="history" size={14} />Вернуть эту</button>
                <button class="btn sm ghost fx" disabled={!!busy} onclick={() => act(v.id, () => cloud.restore(slug, folder, v.id, `${folder} — ${new Date(v.createdAt).toLocaleDateString('ru-RU')}`))}>Новым миром</button>
                {#if canWrite}
                  <button class="btn sm ghost fx" disabled={!!busy || (!v.pinned && pinned >= 3)} title={!v.pinned && pinned >= 3 ? 'Закрепить можно до трёх копий' : ''} onclick={() => act(v.id, () => cloudApi.pin(v.id, !v.pinned))}><Icon name="star" size={14} />{v.pinned ? 'Открепить' : 'Закрепить'}</button>
                {/if}
              {/if}
              {#if busy === v.id}<Icon name="loader" size={16} />{/if}
            </div>
          </div>
        </li>
      {/each}
    </ol>
    <p class="note">Храним последние копии; закреплённые и копию, которую заменил выбор «Оставить эту», не удаляем раньше срока.</p>
  {/if}
</Sheet>

<style>
  .tl {
    list-style: none;
    margin: 0;
    padding: 0 0 0 14px;
    display: grid;
    gap: 10px;
    border-left: 2px solid var(--line);
  }
  li {
    position: relative;
  }
  .dot {
    position: absolute;
    left: -21px;
    top: 14px;
    width: 12px;
    height: 12px;
    border-radius: 50%;
    background: var(--fill);
    border: 2px solid var(--line);
  }
  li.head .dot {
    background: var(--ac);
    border-color: var(--ac);
  }
  .card {
    display: grid;
    gap: 6px;
    padding: 12px 14px;
    border-radius: 12px;
    background: var(--fill);
  }
  .top,
  .acts {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }
  .tag {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 1px 8px;
    border-radius: 999px;
    background: var(--ac-soft);
    color: var(--ac);
    font-size: 11.5px;
  }
  .tag.pin {
    background: rgba(255, 194, 122, 0.14);
    color: #ffc27a;
  }
  .meta,
  .note,
  .muted {
    color: var(--ink-3);
    font-size: 12.5px;
  }
  .err,
  .muted {
    display: flex;
    gap: 8px;
    align-items: center;
  }
  .err {
    color: var(--bad);
  }
</style>
