<script lang="ts">
  // «Поделиться сборкой» (29.11, жалоба 23d1dc22). Раньше кнопка пряталась на вкладке «Обслуживание» сборки и давала
  // только ссылку. Теперь лист открывается отовсюду (главная «…», библиотека, страница сборки): ссылка playvorda.ru/p/<код>
  // сразу в буфере, «Отправить другу» — сообщением в чат VORDA (у друга в чате — кнопка «Открыть сборку»).
  import Sheet from '../components/Sheet.svelte';
  import Avatar from '../components/Avatar.svelte';
  import Icon from '../icons/Icon.svelte';
  import { app } from '../state/app.svelte';
  import { ui } from '../state/ui.svelte';
  import { go } from '../state/router.svelte';
  import { toasts } from '../state/toasts.svelte';
  import { call, type Friend, type ShareResult } from '../bridge';
  import { plural } from '../logic/text';
  import { sfx } from '../sound/audio';

  let { slug }: { slug: string } = $props();
  const pack = $derived(app.library.find((i) => i.slug === slug));
  let shared = $state.raw<ShareResult | null>(null);
  let error = $state<string | null>(null);
  let friends = $state.raw<Friend[]>([]);
  let sent = $state<Set<string>>(new Set());
  let sending = $state<string | null>(null);
  let attempt = $state(0);

  $effect(() => {
    const s = slug;
    void attempt;
    shared = null;
    error = null;
    call('instance_share', { slug: s })
      .then(async (r) => {
        shared = r;
        await navigator.clipboard?.writeText(r.url).catch(() => {});
        sfx('copy');
      })
      .catch((e) => (error = (e as Error).message ?? String(e)));
    void call('friends_list')
      .then((f) => (friends = f.slice().sort((a, b) => Number(b.presence !== 'offline') - Number(a.presence !== 'offline'))))
      .catch(() => {});
  });

  function close() {
    ui.sharePack = null;
    sfx('close');
  }
  async function send(f: Friend) {
    if (!shared) return;
    sending = f.id;
    try {
      await call('chat_send', { friendId: f.id, text: `Лови сборку «${pack?.name ?? 'сборка'}»: ${shared.url}` });
      sent = new Set([...sent, f.id]);
      sfx('ready');
      toasts.ok(`Отправили ${f.nick}`, 'В чате у друга будет кнопка «Открыть сборку» — поставит одной кнопкой.');
    } catch (e) {
      toasts.error('Не отправилось', (e as Error).message);
    } finally {
      sending = null;
    }
  }
</script>

<Sheet title="Поделиться сборкой" onclose={close} width={480}>
  <div class="share">
    {#if error}
      <p class="err"><Icon name="alert" size={16} />{error}</p>
      <button class="btn fx" onclick={() => attempt++}>Попробовать ещё раз</button>
    {:else if !shared}
      <p class="muted load"><span class="spin"></span>Готовим ссылку на «{pack?.name ?? slug}»…</p>
    {:else}
      <p class="ok"><Icon name="check" size={16} />Ссылка скопирована — друг откроет её, и лаунчер поставит ту же сборку</p>
      <div class="url mono">{shared.url.replace(/^https:\/\//, '')}</div>
      <button class="btn fx" onclick={() => (navigator.clipboard?.writeText(shared!.url), sfx('copy'))}><Icon name="copy" size={16} />Скопировать ещё раз</button>
      {#if shared.manual.length}
        <div class="manual">
          <b>{shared.manual.length} {plural(shared.manual.length, ['мод добавлен', 'мода добавлены', 'модов добавлены'])} файлом — их друг поставит сам:</b>
          <span>{shared.manual.slice(0, 12).join(', ')}{shared.manual.length > 12 ? ` и ещё ${shared.manual.length - 12}` : ''}</span>
        </div>
      {/if}
      {#if friends.length}
        <div class="lbl">Отправить другу</div>
        <ul class="fr">
          {#each friends.slice(0, 8) as f (f.id)}
            <li>
              <Avatar id={f.avatar} src={f.avatarUrl ?? null} size={30} ring={f.presence !== 'offline' ? 'ok' : null} />
              <span class="fn">{f.nick}<small class="muted">{f.presence === 'offline' ? 'не в сети — увидит в чате' : 'в сети'}</small></span>
              <button class="btn sm fx" disabled={sending !== null || sent.has(f.id)} onclick={() => send(f)}>
                {#if sent.has(f.id)}<Icon name="check" size={14} />Отправлено{:else}<Icon name="send" size={14} />{sending === f.id ? 'Отправляем…' : 'Отправить'}{/if}
              </button>
            </li>
          {/each}
        </ul>
      {:else}
        <button class="btn big primary fx" onclick={() => ((ui.sharePack = null), go({ name: 'friends' }))}><Icon name="userPlus" />Добавить друга</button>
      {/if}
    {/if}
  </div>
</Sheet>

<style>
  .share {
    display: grid;
    gap: 12px;
  }
  .ok,
  .err {
    display: flex;
    gap: 8px;
    align-items: flex-start;
    font-weight: 700;
    line-height: 1.35;
  }
  .ok {
    color: var(--ok);
  }
  .err {
    color: var(--bad);
  }
  .ok :global(svg),
  .err :global(svg) {
    flex: none;
    margin-top: 2px;
  }
  .url {
    padding: 12px 14px;
    border-radius: var(--r1);
    background: var(--fill);
    font-size: 14px;
    word-break: break-all;
  }
  .manual {
    display: grid;
    gap: 4px;
    padding: 10px 12px;
    border-radius: var(--r1);
    background: var(--warn-soft);
    font-size: 13px;
  }
  .manual span {
    color: var(--ink-2);
  }
  .fr {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 6px;
  }
  .fr li {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 6px 8px;
    border-radius: var(--r1);
    background: var(--fill);
  }
  .fn {
    flex: 1;
    min-width: 0;
    display: grid;
    font-weight: 700;
    overflow-wrap: anywhere;
  }
  .fn small {
    font-weight: 400;
    font-size: 11.5px;
  }
  .load {
    display: flex;
    gap: 10px;
    align-items: center;
    padding: 20px 0;
  }
  .spin {
    width: 16px;
    height: 16px;
    border-radius: 50%;
    border: 2px solid var(--fill-3);
    border-top-color: var(--ac);
    animation: spin 0.8s linear infinite;
  }
</style>
