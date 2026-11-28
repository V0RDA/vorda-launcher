<script lang="ts">
  import Sheet from '../components/Sheet.svelte';
  import Icon from '../icons/Icon.svelte';
  import type { IconName } from '../icons/icons';
  import Empty from '../components/Empty.svelte';
  import { ui } from '../state/ui.svelte';
  import { app } from '../state/app.svelte';
  import { go, parseRoute } from '../state/router.svelte';
  import { prefs } from '../state/prefs.svelte';
  import { call, type AppNotification } from '../bridge';
  import { relTime } from '../logic/text';

  const ICON: Record<AppNotification['kind'], IconName> = { system: 'info', friend: 'friends', install: 'download', update: 'refresh', quest: 'quest' };

  function readAll() {
    const ids = app.notifications.filter((n) => !n.read).map((n) => n.id);
    if (!ids.length) return;
    app.notifications = app.notifications.map((n) => ({ ...n, read: true }));
    void call('notifications_read', { ids });
  }
  function open(n: AppNotification) {
    app.notifications = app.notifications.map((x) => (x.id === n.id ? { ...x, read: true } : x));
    void call('notifications_read', { ids: [n.id] });
    if (n.action) {
      ui.close();
      go(parseRoute(n.action.route));
    }
  }
</script>

<Sheet title="Уведомления" onclose={() => ui.close()} width={420}>
  <div class="top">
    <button class="lnk fx tight" disabled={!app.unread} onclick={readAll}><Icon name="check" size={14} />Прочитать все</button>
    <button class="lnk fx tight" onclick={() => prefs.set('dnd', !prefs.v.dnd)}><Icon name={prefs.v.dnd ? 'bellOff' : 'bell'} size={14} />{prefs.v.dnd ? 'Не беспокоить: вкл.' : 'Не беспокоить'}</button>
  </div>
  <div class="list">
    {#each app.notifications as n (n.id)}
      <div class="n" class:unread={!n.read}>
        <span class="ic"><Icon name={ICON[n.kind]} size={18} /></span>
        <div class="t">
          <b>{n.title}</b>
          <span>{n.text}</span>
          <span class="when">{relTime(n.at).replace('ещё не запускалась', '')}</span>
        </div>
        {#if n.action}<button class="btn sm fx tight" onclick={() => open(n)}>{n.action.label}</button>{/if}
      </div>
    {:else}
      <Empty icon="bell" title="Тишина" />
    {/each}
  </div>
</Sheet>

<style>
  .top {
    display: flex;
    justify-content: space-between;
    margin-bottom: 10px;
  }
  .lnk {
    display: inline-flex;
    gap: 6px;
    align-items: center;
    padding: 6px 8px;
    border-radius: 6px;
    font-size: 13px;
    font-weight: 700;
    color: var(--ac);
  }
  .lnk:disabled {
    color: var(--ink-4);
  }
  .list {
    display: grid;
    gap: 8px;
  }
  .n {
    display: flex;
    gap: 12px;
    align-items: flex-start;
    padding: 12px;
    border-radius: var(--r2);
    background: rgba(255, 255, 255, 0.035);
  }
  .n.unread {
    background: rgba(255, 255, 255, 0.07);
    box-shadow: inset 3px 0 0 var(--ac);
  }
  .ic {
    display: grid;
    place-items: center;
    width: 34px;
    height: 34px;
    border-radius: var(--r1);
    background: var(--ac-soft);
    color: var(--ac);
    flex: none;
  }
  .t {
    flex: 1;
    display: grid;
    gap: 2px;
  }
  .t span {
    font-size: 12.5px;
    color: var(--ink-3);
  }
  .when {
    font-size: 11px !important;
    color: var(--ink-4) !important;
  }
</style>
