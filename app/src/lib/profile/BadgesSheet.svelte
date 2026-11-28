<script lang="ts">
  // Все значки: полученные (по редкости) и остальные с прогрессом «ещё N». Витрина в шапке профиля — до 5 полученных:
  // отмечаешь звёздочкой, порядок — порядок отметок. Выдаёт значки только сайт (site/lib/profile-badges.mjs).
  import Sheet from '../components/Sheet.svelte';
  import Icon from '../icons/Icon.svelte';
  import Badge from './Badge.svelte';
  import { RARITY, type BadgeRow } from './badges';
  import { call } from '../bridge';
  import { toasts } from '../state/toasts.svelte';
  import { sfx } from '../sound/audio';

  let { rows, showcase, onclose, onshowcase }: { rows: BadgeRow[]; showcase: string[]; onclose: () => void; onshowcase: (ids: string[]) => void } = $props();

  let busy = $state(false);
  async function pin(id: string) {
    if (busy) return;
    const next = showcase.includes(id) ? showcase.filter((x) => x !== id) : showcase.length >= 5 ? null : [...showcase, id];
    if (!next) return void toasts.error('Витрина — до 5 значков');
    busy = true;
    const r = await call('profile_badges_showcase', { showcase: next });
    busy = false;
    if (!r.ok) return void toasts.error('Не сохранилось', r.message);
    sfx('select');
    onshowcase(next);
  }
  const got = $derived(rows.filter((r) => r.got));
  const rest = $derived(rows.filter((r) => !r.got));
</script>

<Sheet title="Значки" width={480} {onclose}>
  <div class="bs">
    {#if got.length}
      <div class="lbl">Получены · {got.length}</div>
      {#each got as r (r.def.id)}
        {@const pos = showcase.indexOf(r.def.id)}
        <div class="row r-{r.rarity}">
          <Badge def={r.def} rarity={r.rarity} size={44} />
          <span class="t">
            <b>{r.def.title}</b>
            <span class="rr">{RARITY[r.rarity]}{r.got?.at ? ' · ' + new Date(r.got.at).toLocaleDateString('ru-RU') : ''}</span>
          </span>
          <button class="ibtn pin" class:on={pos >= 0} disabled={busy} onclick={() => pin(r.def.id)} title={pos >= 0 ? 'Убрать с витрины' : 'На витрину'} aria-label={pos >= 0 ? `Убрать «${r.def.title}» с витрины` : `«${r.def.title}» на витрину`} aria-pressed={pos >= 0}>
            {#if pos >= 0}<b class="mono">{pos + 1}</b>{:else}<Icon name="star" size={16} />{/if}
          </button>
        </div>
      {/each}
    {/if}
    {#if rest.length}
      <div class="lbl">Ещё не получены</div>
      {#each rest as r (r.def.id)}
        {@const left = r.need !== undefined && r.have !== undefined ? Math.max(0, r.need - r.have) : null}
        <div class="row off">
          <Badge def={r.def} got={false} size={44} />
          <span class="t">
            <b>{r.def.title}</b>
            <span class="rr">{r.soon ? 'Скоро' : r.def.how}</span>
            {#if !r.soon && left !== null && r.need && r.need > 1}
              <span class="bar"><i style:transform="scaleX({Math.min(1, (r.have ?? 0) / r.need)})"></i></span>
              <span class="left mono">ещё {left}</span>
            {/if}
          </span>
        </div>
      {/each}
    {/if}
  </div>
</Sheet>

<style>
  .bs {
    display: grid;
    gap: 8px;
  }
  .lbl {
    margin-top: 6px;
  }
  .row {
    display: flex;
    gap: 12px;
    align-items: center;
    padding: 8px 10px;
    border-radius: var(--r2);
    background: rgba(255, 255, 255, 0.03);
  }
  .row.r-legendary {
    background: linear-gradient(90deg, rgba(197, 155, 255, 0.12), rgba(255, 255, 255, 0.02));
  }
  .row.r-epic {
    background: linear-gradient(90deg, rgba(255, 207, 90, 0.08), rgba(255, 255, 255, 0.02));
  }
  .t {
    flex: 1;
    min-width: 0;
    display: grid;
    gap: 3px;
    font-size: 13px;
  }
  .rr {
    font-size: 11.5px;
    color: var(--ink-3);
  }
  .off .t b {
    color: var(--ink-2);
  }
  .bar {
    display: block;
    height: 4px;
    border-radius: 2px;
    background: var(--fill-2);
    overflow: hidden;
  }
  .bar i {
    display: block;
    height: 100%;
    background: var(--ac);
    transform-origin: left;
  }
  .left {
    font-size: 11px;
    color: var(--ink-3);
  }
  .pin {
    width: 34px;
    height: 34px;
    color: var(--ink-4);
  }
  .pin.on {
    color: var(--ac-ink);
    background: var(--ac);
  }
</style>
