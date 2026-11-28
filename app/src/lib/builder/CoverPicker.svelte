<script lang="ts">
  // Обложка своей сборки: своя картинка или готовый кинокадр VORDA, «Без обложки» — сгенерированная плашка.
  import Sheet from '../components/Sheet.svelte';
  import Icon from '../icons/Icon.svelte';
  import { sfx } from '../sound/audio';
  import { BAKED, bakedThumb, bakedUrl } from '../backgrounds/baked';
  import { SCENE_BY_ID } from '../backgrounds/scenes';
  import { fileToCover } from '../logic/localCovers';

  let { value, onpick, onclose, resetLabel = 'Без обложки' }: { value: string | null; onpick: (c: string | null) => void; onclose: () => void; resetLabel?: string } = $props();

  let input = $state<HTMLInputElement | null>(null);
  let busy = $state(false);
  let error = $state<string | null>(null);
  const ids = [...BAKED];

  function pick(c: string | null) {
    sfx('select');
    onpick(c);
    onclose();
  }
  async function onFile(f: File | undefined) {
    error = null;
    if (!f) return;
    if (!/^image\/(png|jpe?g|webp|gif|bmp|avif)$/.test(f.type)) return void (error = 'Подходят картинки PNG, JPG, WebP или GIF.');
    if (f.size > 25 * 1024 * 1024) return void (error = 'Картинка больше 25 МБ — выбери поменьше.');
    busy = true;
    try {
      pick(await fileToCover(f));
    } catch {
      error = 'Не получилось открыть картинку. Попробуй другую.';
    } finally {
      busy = false;
      if (input) input.value = '';
    }
  }
</script>

<Sheet title="Обложка сборки" width={520} {onclose}>
  <p class="lead">Так сборка будет выглядеть в «Моих сборках» и на главной. Картинка обрежется под 16:9 по центру.</p>
  <button class="drop fx" disabled={busy} onclick={() => input?.click()} data-autofocus>
    <Icon name="upload" size={22} />
    <span><b>{busy ? 'Открываем…' : 'Своя картинка'}</b><small>PNG, JPG, WebP или GIF, лучше 1280×720 и больше</small></span>
  </button>
  <input bind:this={input} type="file" accept="image/png,image/jpeg,image/webp,image/gif,image/bmp,image/avif" hidden onchange={(e) => onFile((e.currentTarget as HTMLInputElement).files?.[0])} />
  {#if error}<p class="err"><Icon name="alert" size={14} />{error}</p>{/if}
  <h3 class="h">Готовые кадры VORDA</h3>
  <div class="grid">
    {#each ids as id (id)}
      <button class="tile fx" class:on={value === bakedUrl(id)} aria-pressed={value === bakedUrl(id)} title={SCENE_BY_ID[id]?.name} onclick={() => pick(bakedUrl(id))}>
        <img src={bakedThumb(id)} alt={SCENE_BY_ID[id]?.name ?? id} loading="lazy" />
      </button>
    {/each}
  </div>
  {#if value}
    <button class="btn glass fx reset" onclick={() => pick(null)}><Icon name="x" size={14} />{resetLabel}</button>
  {/if}
</Sheet>

<style>
  .lead {
    color: var(--ink-2);
    font-size: 13px;
    margin: 0 0 12px;
  }
  .drop {
    width: 100%;
    display: flex;
    gap: 12px;
    align-items: center;
    padding: 14px 16px;
    border-radius: 14px;
    border: 1px dashed var(--line-2);
    background: rgba(255, 255, 255, 0.02);
    color: inherit;
    text-align: left;
    cursor: pointer;
  }
  .drop span {
    display: grid;
  }
  .drop small {
    color: var(--ink-3);
  }
  .h {
    margin: 18px 0 10px;
    font-size: 13px;
    font-weight: 700;
    color: var(--ink-2);
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 8px;
  }
  .tile {
    padding: 0;
    border-radius: 10px;
    overflow: hidden;
    aspect-ratio: 16 / 9;
    border: 1px solid var(--line-2);
    background: #0b0c10;
    cursor: pointer;
  }
  .tile.on {
    border-color: var(--ac);
    box-shadow: 0 0 0 1px var(--ac) inset;
  }
  .tile img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }
  .err {
    display: flex;
    gap: 6px;
    align-items: center;
    font-size: 12.5px;
    color: var(--danger, #ff6a6a);
    margin: 8px 0 0;
  }
  .reset {
    margin-top: 14px;
  }
</style>
