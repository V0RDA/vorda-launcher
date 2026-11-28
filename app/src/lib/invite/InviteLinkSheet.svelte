<script lang="ts">
  // «Позвать по ссылке» (docs/features/invite-link.md §7, зовущий): сколько человек (1 / 5 / 10), «Сразу в мой мир»,
  // готовая ссылка крупно — «Скопировать», Telegram, VK — и «Мои ссылки» с местами, сроком и «Отозвать».
  // Ссылка живёт 24 часа; друг без лаунчера скачает VORDA прямо со страницы ссылки.
  import Sheet from '../components/Sheet.svelte';
  import Switch from '../components/Switch.svelte';
  import Icon from '../icons/Icon.svelte';
  import { call, leftText, shareUrls, type InviteLinkMine } from '../bridge';
  import { app } from '../state/app.svelte';
  import { presence } from '../state/presence.svelte';
  import { toasts } from '../state/toasts.svelte';
  import { sfx } from '../sound/audio';

  let { slug = null, onclose }: { slug?: string | null; onclose: () => void } = $props();

  // из «Друзей» сборку выбирают здесь; со страницы сборки она уже известна
  let picked = $state<string | null>(null);
  const cur = $derived(slug ?? picked);
  const inst = $derived(cur ? (app.library.find((i) => i.slug === cur) ?? null) : null);
  const worldOpen = $derived(!!cur && presence.world?.slug === cur);

  let uses = $state<1 | 5 | 10>(5);
  let world = $state(true);
  let busy = $state(false);
  let made = $state<{ code: string; url: string; expiresAt: string; maxUses: number } | null>(null);
  let mine = $state<InviteLinkMine[] | null>(null);
  const live = $derived((mine ?? []).filter((l) => l.state === 'live'));

  async function refresh() {
    mine = await call('invite_link_list').catch(() => []);
  }
  void refresh();

  async function create() {
    if (!cur) return;
    busy = true;
    try {
      made = await call('invite_link_create', { slug: cur, maxUses: uses, world: worldOpen && world, cover: inst?.cover ?? null });
      sfx('ready');
      void refresh();
    } catch (e) {
      toasts.error('Ссылка не создалась', String((e as Error).message ?? e).replace(/^\[[a-z_]+\]\s*/, ''));
    } finally {
      busy = false;
    }
  }
  async function copy(url: string) {
    try {
      await navigator.clipboard.writeText(url);
      toasts.ok('Ссылка скопирована', 'Вставь её в Telegram, VK или Discord — у друга будет превью с обложкой.');
      sfx('select');
    } catch {
      toasts.error('Не получилось скопировать', url);
    }
  }
  const share = (to: 'telegram' | 'vk') => made && void call('open_url', { url: shareUrls(made.url, inst?.name ?? 'сборку', app.account?.nick ?? 'Друг')[to] });
  async function revoke(l: InviteLinkMine) {
    await call('invite_link_revoke', { code: l.code }).catch(() => {});
    if (made?.code === l.code) made = null;
    toasts.show({ title: 'Ссылка отозвана', text: 'По ней больше никто не зайдёт.', icon: 'link' });
    void refresh();
  }
</script>

<Sheet title="Позвать по ссылке" {onclose} width={460}>
  <div class="il">

    {#if !slug}
      <div class="pick" role="radiogroup" aria-label="Сборка">
        {#each app.library.slice(0, 6) as i (i.slug)}
          <button class="pk fx" class:on={picked === i.slug} role="radio" aria-checked={picked === i.slug} onclick={() => ((picked = i.slug), (made = null))}>
            <span class="pc" style:background-image={i.cover ? `url(${i.cover})` : undefined}></span>
            <span class="pn">{i.name}</span>
          </button>
        {:else}
          <p class="muted">Сначала поставь сборку</p>
        {/each}
      </div>
    {/if}

    {#if cur && !inst}
      <p class="note"><Icon name="info" size={16} />Сначала поставь сборку</p>
    {:else if inst && !made}
      <div class="fld">
        <span class="lb">Сколько человек</span>
        <div class="seg" role="radiogroup" aria-label="Сколько человек позвать">
          {#each [1, 5, 10] as n (n)}
            <button class="fx" class:on={uses === n} role="radio" aria-checked={uses === n} onclick={() => (uses = n as 1 | 5 | 10)}>{n}</button>
          {/each}
        </div>
      </div>
      {#if worldOpen}
        <Switch bind:checked={world} label="Сразу в мой мир" />
      {:else}
        <p class="note"><Icon name="worlds" size={16} />Открой мир в игре — ссылка поведёт прямо в него</p>
      {/if}
      <button class="btn primary big fx" disabled={busy} onclick={create}><Icon name={busy ? 'loader' : 'link'} />{busy ? 'Создаём…' : 'Создать ссылку'}</button>
    {/if}

    {#if made}
      <div class="made">
        <span class="lb">Ссылка на {made.maxUses} {made.maxUses === 1 ? 'человека' : 'человек'} · {leftText(made.expiresAt)}</span>
        <button class="url mono fx" onclick={() => made && copy(made.url)} title="Скопировать">{made.url.replace(/^https:\/\//, '')}</button>
        <div class="acts">
          <button class="btn primary fx" onclick={() => made && copy(made.url)}><Icon name="copy" size={16} />Скопировать</button>
          <button class="btn glass fx" onclick={() => share('telegram')}><Icon name="send" size={16} />Telegram</button>
          <button class="btn glass fx" onclick={() => share('vk')}><Icon name="share" size={16} />VK</button>
        </div>
      </div>
    {/if}

    {#if live.length}
      <div class="mine">
        <span class="lb">Мои ссылки</span>
        {#each live as l (l.code)}
          <div class="lk">
            <span class="ln"><b>{l.packName}</b><span>{l.uses} из {l.maxUses} мест · {leftText(l.expiresAt)}{l.world ? ' · в мир' : ''}</span></span>
            <button class="btn sm glass fx tight" onclick={() => copy(l.url)} aria-label="Скопировать ссылку {l.packName}"><Icon name="copy" size={14} /></button>
            <button class="btn sm glass fx tight" onclick={() => revoke(l)}>Отозвать</button>
          </div>
        {/each}
      </div>
    {/if}
  </div>
</Sheet>

<style>
  .il {
    display: grid;
    gap: 16px;
  }
  .muted {
    margin: 0;
    color: var(--ink-3);
  }
  .lb {
    font-size: 12px;
    color: var(--ink-3);
    text-transform: uppercase;
    letter-spacing: 0.04em;
  }
  .fld {
    display: grid;
    gap: 8px;
  }
  .seg {
    display: inline-grid;
    grid-auto-flow: column;
    grid-auto-columns: 1fr;
    gap: 4px;
    padding: 4px;
    border-radius: 12px;
    background: var(--bg-3);
    box-shadow: inset 0 0 0 1px var(--line);
  }
  .seg button {
    padding: 8px 0;
    border: 0;
    border-radius: 9px;
    background: none;
    color: var(--ink-2, var(--ink));
    font: inherit;
    font-weight: 600;
    cursor: pointer;
  }
  .seg button.on {
    background: var(--ac-soft);
    color: var(--ac);
    box-shadow: inset 0 0 0 1px var(--ac-line);
  }
  .note {
    display: flex;
    gap: 8px;
    align-items: flex-start;
    margin: 0;
    color: var(--ink-3);
    font-size: 14px;
  }
  .made {
    display: grid;
    gap: 10px;
    padding: 14px;
    border-radius: 14px;
    background: var(--ac-soft);
    box-shadow: inset 0 0 0 1px var(--ac-line);
  }
  .url {
    padding: 12px 14px;
    border: 0;
    border-radius: 10px;
    background: var(--bg);
    color: var(--ink);
    font-size: 17px;
    text-align: left;
    cursor: copy;
    overflow-wrap: anywhere;
  }
  .acts {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
  }
  .made .acts {
    display: grid;
    grid-template-columns: 1fr auto auto;
  }
  .mine {
    display: grid;
    gap: 8px;
  }
  .lk {
    display: flex;
    gap: 8px;
    align-items: center;
    padding: 10px 12px;
    border-radius: 12px;
    background: var(--bg-3);
  }
  .ln {
    flex: 1;
    min-width: 0;
    display: grid;
    gap: 2px;
  }
  .ln span {
    font-size: 13px;
    color: var(--ink-3);
  }
  .pick {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 8px;
  }
  .pk {
    display: grid;
    gap: 6px;
    padding: 6px;
    border: 0;
    border-radius: 12px;
    background: var(--bg-3);
    color: var(--ink);
    font: inherit;
    font-size: 13px;
    text-align: left;
    cursor: pointer;
    box-shadow: inset 0 0 0 1px var(--line);
  }
  .pk.on {
    box-shadow: inset 0 0 0 2px var(--ac);
  }
  .pc {
    aspect-ratio: 16 / 9;
    border-radius: 8px;
    background: var(--bg-2) center / cover no-repeat;
  }
  .pn {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
