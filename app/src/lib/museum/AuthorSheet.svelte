<!-- Автор в Музее: ник, аватар, сколько работ и лайков, медали конкурсов, все его работы, которые тебе можно видеть. -->
<script lang="ts">
  import Sheet from '../components/Sheet.svelte';
  import Avatar from '../components/Avatar.svelte';
  import Icon from '../icons/Icon.svelte';
  import WorkCard from './WorkCard.svelte';
  import { hall, type AuthorPage, type Work } from './hall';
  import type { AvatarId } from '../bridge';

  let { id, onclose, onopen }: { id: string; onclose: () => void; onopen: (w: Work) => void } = $props();
  let page = $state<AuthorPage | null>(null);
  let error = $state('');
  $effect(() => {
    const target = id;
    page = null;
    void hall.author(target).then(
      (p) => (page = p),
      (e) => (error = e instanceof Error ? e.message : String(e)),
    );
  });
  const avatar = (a: string | null) => (['traveler', 'knight', 'mage', 'fox', 'creeper', 'ender'].includes(a ?? '') ? a : 'traveler') as AvatarId;
  const since = (iso: string) => new Date(iso).toLocaleDateString('ru-RU', { month: 'long', year: 'numeric' });
</script>

<Sheet title={page?.author.nickname ?? 'Автор'} width={860} {onclose}>
  {#if error}
    <p class="err"><Icon name="alert" size={18} />{error}</p>
  {:else if page}
    {@const a = page.author}
    <header class="ah">
      <Avatar id={avatar(a.avatar)} src={a.avatarUrl} size={72} />
      <div class="at">
        <h2 class="disp">{a.nickname}</h2>
        <span class="muted">В VORDA с {since(a.since)}{#if a.trusted} · <Icon name="check" size={12} /> проверенный автор{/if}</span>
        <div class="stats">
          <span><b>{a.works}</b> работ</span>
          <span><b>{a.likes}</b> <Icon name="heart" size={13} /></span>
          {#if a.wins.length}<span><b>{a.wins.length}</b> <Icon name="trophy" size={13} /></span>{/if}
        </div>
      </div>
    </header>
    {#if a.wins.length}
      <ul class="wins">
        {#each a.wins as w (w.contest + w.place)}<li class="p{w.place}"><Icon name="trophy" size={14} />{w.place} место — «{w.contest}»</li>{/each}
      </ul>
    {/if}
    {#if page.items.length}
      <div class="grid">
        {#each page.items as w (w.type + w.id)}<WorkCard work={w} {onopen} />{/each}
      </div>
    {:else}
      <p class="muted empty">Пока нет работ, которые тебе можно увидеть.</p>
    {/if}
  {:else}
    <div class="wait"><Icon name="loader" size={22} />Открываем…</div>
  {/if}
</Sheet>

<style>
  .ah {
    display: flex;
    gap: 16px;
    align-items: center;
    margin-bottom: 16px;
  }
  .at {
    display: grid;
    gap: 4px;
  }
  .at h2 {
    margin: 0;
    font-size: 24px;
  }
  .at .muted {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: 13px;
  }
  .stats {
    display: flex;
    gap: 14px;
    color: var(--ink-2);
    font-size: 13px;
  }
  .stats span {
    display: inline-flex;
    align-items: center;
    gap: 4px;
  }
  .wins {
    list-style: none;
    margin: 0 0 16px;
    padding: 0;
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .wins li {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 6px 12px;
    border-radius: 999px;
    background: var(--ac-soft);
    color: var(--ac);
    font-size: 13px;
    font-weight: 600;
  }
  .wins li.p2 {
    background: var(--fill-2);
    color: var(--ink);
  }
  .wins li.p3 {
    background: var(--warn-soft);
    color: var(--warn);
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(220px, 1fr));
    gap: 14px;
  }
  .empty {
    padding: 24px 0;
  }
  .err,
  .wait {
    display: flex;
    gap: 8px;
    align-items: center;
    padding: 24px;
  }
  .err {
    color: var(--bad);
  }
</style>
