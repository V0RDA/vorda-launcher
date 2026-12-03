<script lang="ts">
  // «Ставить VORDA Nexus в сборку?» — перед первым запуском сборки, куда подходит мод (22.11, просьба владельца:
  // у игрока Nexus мешал, а убрать его было нельзя). Честно о том, что будет без него: друг без лицензии не зайдёт
  // в твой мир (до 30.11; теперь друзей пускает обязательный мод VORDA Link, Nexus — визуал и скины). Ответ запоминается для сборки; поменять — «Настройки сборки» → «VORDA Nexus».
  import Icon from '../icons/Icon.svelte';
  import { app } from '../state/app.svelte';
  import { layer } from '../actions/layer';

  const o = $derived(app.nexusAsk!);
  let busy = $state(false);
  async function answer(use: boolean | null) {
    busy = true;
    await app.nexusAnswer(use);
    busy = false;
  }
</script>

<div class="scrim" aria-hidden="true"></div>
<div class="na" role="dialog" aria-modal="true" aria-labelledby="na-t" use:layer={{ close: () => void answer(null), modal: true }}>
  <span class="ic"><Icon name="sparkles" size={26} /></span>
  <h2 id="na-t" class="disp">Ставить VORDA Nexus в «{o.name}»?</h2>
  <div class="cols">
    <div class="col yes">
      <b><Icon name="check" size={14} />С ним</b>
      <span>Видно эмоции, танцы, образы и объёмные скины друзей</span>
      <span>Вещи Мастерской и панель VORDA в игре</span>
      <span>Shift Tab — друзья и приглашения прямо в игре</span>
    </div>
    <div class="col no">
      <b><Icon name="x" size={14} />Без него</b>
      <span>Не будет эмоций, образов и вещей Мастерской</span>
      <span>Пригласить друзей в мир можно и так — это делает VORDA Link</span>
      <span>Если с модом сборка вылетает или тормозит — играй так</span>
    </div>
  </div>
  <div class="acts">
    <button class="btn primary big fx" disabled={busy} onclick={() => answer(true)} data-autofocus><Icon name="sparkles" size={18} />С VORDA Nexus</button>
    <button class="btn glass big fx" disabled={busy} onclick={() => answer(false)}>Без него</button>
  </div>
  <p class="muted small">Запомним для этой сборки. Поменять — «Настройки сборки» → «VORDA Nexus».</p>
</div>

<style>
  .scrim {
    position: fixed;
    inset: 0;
    z-index: 80;
    background: rgba(5, 6, 9, 0.6);
    animation: fade 180ms var(--ease) both;
  }
  .na {
    position: fixed;
    z-index: 81;
    left: 50%;
    top: 50%;
    width: min(540px, calc(100vw - 32px));
    transform: translate(-50%, -50%);
    display: grid;
    gap: 12px;
    padding: 24px;
    border-radius: 22px;
    background: rgba(16, 17, 23, 0.98);
    border: 1px solid rgba(255, 255, 255, 0.09);
    box-shadow: 0 30px 80px rgba(0, 0, 0, 0.6);
    animation: na-in 220ms var(--ease) both;
  }
  @keyframes na-in {
    from {
      opacity: 0;
      transform: translate(-50%, calc(-50% + 6px));
    }
  }
  .ic {
    display: grid;
    place-items: center;
    width: 52px;
    height: 52px;
    border-radius: 16px;
    background: var(--ac-soft);
    color: var(--ac);
    box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--ac) 35%, transparent);
  }
  h2 {
    font-size: 20px;
  }
  p {
    font-size: 13.5px;
    line-height: 1.5;
    color: var(--ink-2);
  }
  .cols {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(200px, 1fr));
    gap: 8px;
  }
  .col {
    display: grid;
    align-content: start;
    gap: 6px;
    padding: 12px;
    border-radius: 14px;
    font-size: 12.5px;
    color: var(--ink-2);
    background: rgba(255, 255, 255, 0.035);
    border: 1px solid var(--line);
  }
  .col b {
    display: flex;
    gap: 6px;
    align-items: center;
    font-size: 13px;
    color: var(--ink);
  }
  .yes b :global(svg) {
    color: var(--ok);
  }
  .no b :global(svg) {
    color: var(--warn);
  }
  .acts {
    display: flex;
    gap: 8px;
    margin-top: 4px;
  }
  .acts .primary {
    flex: 1;
  }
  .small {
    font-size: 12px;
  }
</style>
