<script lang="ts">
  // «Поделиться профилем»: ссылка на публичную страницу playvorda.ru/u/<ник> (site/lib/public-profile.mjs) — только внешний
  // вид: баннер, аватар, значки, постройки. Копировать, открыть в браузере, скрыть страницу от всех.
  import Dialog from '../workshop/Dialog.svelte';
  import Icon from '../icons/Icon.svelte';
  import { call } from '../bridge';
  import { toasts } from '../state/toasts.svelte';
  import { sfx } from '../sound/audio';

  let { nick, onclose }: { nick: string; onclose: () => void } = $props();
  const link = $derived(`https://playvorda.ru/u/${encodeURIComponent(nick)}`);
  let visible = $state<boolean | null>(null);
  let busy = $state(false);
  void call('profile_public_get').then((r) => (visible = r ? r.visible : true));

  async function toggle() {
    if (visible === null) return;
    busy = true;
    const r = await call('profile_public_set', { visible: !visible });
    busy = false;
    if (!r.ok) return void toasts.error('Не сохранилось', r.message);
    visible = !visible;
    sfx('select');
  }
  function copy() {
    void navigator.clipboard?.writeText(link);
    sfx('select');
    toasts.ok('Ссылка скопирована');
  }
</script>

<Dialog title="Поделиться профилем" width={460} {onclose}>
  <div class="sh">
    <div class="row">
      <code class="mono grow" class:off={visible === false}>{link.replace('https://', '')}</code>
      <button class="btn primary fx" data-autofocus disabled={visible === false} onclick={copy}><Icon name="copy" size={15} />Копировать</button>
    </div>
    <div class="row">
      <button class="btn ghost fx" disabled={visible === false} onclick={() => call('open_url', { url: link })}><Icon name="external" size={15} />Открыть</button>
      <label class="sw">
        <input type="checkbox" checked={visible !== false} disabled={visible === null || busy} onchange={toggle} />
        <i aria-hidden="true"></i>Виден всем
      </label>
    </div>
  </div>
</Dialog>

<style>
  .sh {
    display: grid;
    gap: 12px;
  }
  .row {
    display: flex;
    gap: 8px;
    align-items: center;
  }
  .grow {
    flex: 1;
    min-width: 0;
  }
  code {
    padding: 10px 12px;
    border-radius: var(--r1);
    background: var(--bg-3);
    font-size: 13px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  code.off {
    opacity: 0.45;
    text-decoration: line-through;
  }
  .sw {
    margin-left: auto;
    display: inline-flex;
    gap: 8px;
    align-items: center;
    font-size: 13px;
    font-weight: 700;
    cursor: pointer;
  }
  .sw input {
    position: absolute;
    opacity: 0;
    pointer-events: none;
  }
  .sw i {
    position: relative;
    width: 34px;
    height: 20px;
    border-radius: 10px;
    background: var(--fill-2);
    transition: background var(--t-el);
  }
  .sw i::after {
    content: '';
    position: absolute;
    left: 3px;
    top: 3px;
    width: 14px;
    height: 14px;
    border-radius: 50%;
    background: #fff;
    transition: transform var(--t-el) var(--ease);
  }
  .sw input:checked + i {
    background: var(--ac);
  }
  .sw input:checked + i::after {
    transform: translateX(14px);
  }
  .sw input:focus-visible + i {
    outline: 2px solid var(--ac);
  }
</style>
