<script lang="ts">
  // Ошибка запуска с reason 'mods': сборка не стартовала из-за набора модов. Не общий «краш»,
  // а понятный экран: что не так, какой мод, что сделать — и «Запустить», когда всё исправлено.
  import Icon from '../icons/Icon.svelte';
  import { layer } from '../actions/layer';
  import VerdictPanel from '../components/VerdictPanel.svelte';
  import { app } from '../state/app.svelte';
  import { go } from '../state/router.svelte';
  import { ui } from '../state/ui.svelte';
  import { sfx } from '../sound/audio';

  let { slug, summary }: { slug: string; summary: string } = $props();
  const pack = $derived(app.library.find((i) => i.slug === slug));
  const verdict = $derived(app.verdicts[slug]);
  const fixed = $derived(verdict && verdict.level !== 'fatal');

  function close() {
    app.blocked = null;
    sfx('close');
  }
  function retry() {
    app.blocked = null;
    void app.launch(slug);
  }
  function content() {
    app.blocked = null;
    go({ name: 'instance', slug, tab: 'content' });
  }
</script>

<div class="veil" onpointerdown={close} aria-hidden="true"></div>
<div class="mb panel" role="alertdialog" aria-modal="true" aria-labelledby="mb-t" aria-describedby="mb-d" use:layer={{ close, modal: true }}>
  <div class="hd">
    <span class="ic"><Icon name="puzzle" size={22} /></span>
    <div>
      <div class="lbl">Запуск остановлен</div>
      <h2 id="mb-t" class="disp">«{pack?.name ?? slug}» не запустилась из-за модов</h2>
    </div>
    <button class="ibtn x" onclick={close} aria-label="Закрыть"><Icon name="x" size={18} /></button>
  </div>
  <p id="mb-d">
    {summary}.
  </p>

  <VerdictPanel {slug} {verdict} />

  <div class="acts">
    {#if fixed}
      <button class="btn big primary fx" onclick={retry}><Icon name="play" />Запустить</button>
    {/if}
    {#if !fixed}
      <button class="btn big primary fx" onclick={() => ((app.blocked = null), (ui.fix = { slug }))}><Icon name="wand" />Исправить с VORDA AI</button>
    {/if}
    <button class="btn big fx" onclick={content}><Icon name="layers" />Открыть «Содержимое»</button>
    <button class="btn big ghost fx" onclick={close}>Позже</button>
  </div>
</div>

<style>
  .veil {
    position: fixed;
    inset: 0;
    z-index: var(--z-modal);
    background: rgba(3, 4, 6, 0.7);
    animation: fadeIn var(--t-el) both;
  }
  .mb {
    position: fixed;
    z-index: calc(var(--z-modal) + 1);
    top: 50%;
    left: 50%;
    width: min(620px, calc(100vw - 32px));
    max-height: calc(100vh - 64px);
    overflow: auto;
    transform: translate(-50%, -50%);
    display: grid;
    gap: 14px;
    padding: 22px;
    border-color: rgba(255, 107, 107, 0.4);
    box-shadow: 0 40px 100px rgba(0, 0, 0, 0.7);
    animation: mbIn var(--t-panel) var(--ease-in) both;
  }
  .hd {
    display: flex;
    gap: 14px;
    align-items: flex-start;
  }
  .hd > div {
    flex: 1;
    display: grid;
    gap: 4px;
  }
  .ic {
    display: grid;
    place-items: center;
    width: 44px;
    height: 44px;
    border-radius: var(--r2);
    background: var(--bad-soft);
    color: var(--bad);
    flex: none;
  }
  h2 {
    font-size: 20px;
    font-weight: 700;
    line-height: 1.2;
  }
  p {
    color: var(--ink-2);
  }
  .acts {
    display: flex;
    gap: 10px;
    flex-wrap: wrap;
  }
  @keyframes mbIn {
    from {
      opacity: 0;
      transform: translate(-50%, calc(-50% + 16px)) scale(0.98);
    }
    to {
      opacity: 1;
      transform: translate(-50%, -50%);
    }
  }
</style>
