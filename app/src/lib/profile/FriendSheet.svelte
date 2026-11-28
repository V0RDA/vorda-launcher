<script lang="ts">
  // Профиль друга (виден только друзьям): баннер, аватар, уровень, значки-награды, «Костёр», любимые сборки,
  // общие действия — подкинуть полено и написать.
  import Sheet from '../components/Sheet.svelte';
  import Avatar from '../components/Avatar.svelte';
  import Icon from '../icons/Icon.svelte';
  import { call, type ProfileFull } from '../bridge';
  import { go } from '../state/router.svelte';
  import { toasts } from '../state/toasts.svelte';
  import { agoText, hoursText, levelOf, mastery, sinceText, xpOf } from './level';
  import { plural } from '../workshop/catalog';
  import Badge from './Badge.svelte';
  import { badgeList } from './badges';

  let { id, nick, onclose, woodGiven = false, onwood }: { id: string; nick: string; onclose: () => void; woodGiven?: boolean; onwood?: () => void } = $props();

  let p = $state<ProfileFull | null>(null);
  let err = $state<string | null>(null);
  $effect(() => {
    void call('profile_full', { id }).then((r) => (p = r)).catch((e) => (err = e instanceof Error ? e.message : String(e)));
  });
  const badges = $derived(p ? badgeList(p, false) : []);
  const lv = $derived(p ? levelOf(xpOf(p.achievements, p.playtime, p.streak.best)) : null);
  let busy = $state(false);
  async function wood() {
    busy = true;
    const r = await call('streak_wood', { userId: id });
    busy = false;
    if (r.ok) {
      toasts.ok(`Полено для ${nick}`, r.message);
      onwood?.();
    } else toasts.error('Не получилось', r.message);
  }
</script>

<Sheet title={nick} width={420} {onclose}>
  {#if err}
    <p class="muted">{err}</p>
  {:else if !p}
    <p class="muted">Загружаем профиль…</p>
  {:else if p.banned}
    <p class="ban"><Icon name="lock" size={16} />{p.banned}</p>
  {:else}
    <div class="fr">
      {#if p.bannerUrl}<div class="banner" style:background-image={`url("${p.bannerUrl}")`} aria-hidden="true"></div>{/if}
      <div class="head">
        <Avatar id={p.avatar} src={p.avatarUrl} size={72} />
        <div>
          <b class="disp nick">{p.nick}</b>
          {#if lv}<span class="muted">Уровень {lv.level} · {lv.rank}</span>{/if}
          {#if p.joinedAt}<span class="muted small">В VORDA с {sinceText(p.joinedAt)}</span>{/if}
        </div>
      </div>
      {#if p.about}<p class="about">«{p.about}»</p>{/if}
      {#if badges.length}
        <div class="badges">
          {#each badges as b (b.def.id)}
            <span title={b.def.title + ' — ' + b.def.how}><Badge def={b.def} rarity={b.rarity} size={36} /></span>
          {/each}
        </div>
      {/if}

      <div class="nums">
        <div><Icon name="fire" size={16} /><b class="mono">{p.streak.days}</b><span>{plural(p.streak.days, ['день', 'дня', 'дней'])} костра · рекорд {p.streak.best}</span></div>
        <div><Icon name="clock" size={16} /><b class="mono">{Math.floor(p.playtime.reduce((s, x) => s + x.seconds, 0) / 3600)}</b><span>часов в игре</span></div>
      </div>

      <div class="acts">
        <button class="btn primary fx" disabled={woodGiven || busy} onclick={wood} title="Раз в день">
          <Icon name="fire" size={16} />{woodGiven ? 'Полено уже подкинуто' : 'Подкинуть полено'}
        </button>
        <button class="btn fx" onclick={() => (onclose(), go({ name: 'friends' }))}><Icon name="message" size={16} />Написать</button>
      </div>

      {#if p.playtime.length}
        <div class="lbl">Любимые сборки</div>
        {#each p.playtime.slice(0, 4) as g (g.packId)}
          {@const m = mastery(g.seconds)}
          <div class="g"><span class="gi" class:has={!!m.tier}><Icon name={m.tier ? 'trophy' : 'gamepad'} size={16} /></span><span><b>{g.packName}</b><span class="muted small">{hoursText(g.seconds)} · {agoText(g.lastAt)}{m.tier ? ` · ${m.tier.title}` : ''}</span></span></div>
        {/each}
      {/if}
    </div>
  {/if}
</Sheet>

<style>
  .fr {
    display: grid;
    gap: 14px;
  }
  .banner {
    aspect-ratio: 4 / 1;
    margin: -4px 0 -4px;
    border-radius: var(--r2);
    background: center / cover no-repeat;
  }
  .badges {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .head {
    display: flex;
    gap: 14px;
    align-items: center;
  }
  .head > div {
    display: grid;
    gap: 2px;
  }
  .nick {
    font-size: 22px;
  }
  .small {
    font-size: 12px;
  }
  .about {
    font-size: 14px;
    color: var(--ink-2);
  }
  .nums {
    display: grid;
    gap: 8px;
  }
  .nums div {
    display: flex;
    gap: 8px;
    align-items: center;
    padding: 10px 12px;
    border-radius: var(--r2);
    background: var(--fill);
    font-size: 13px;
  }
  .nums :global(svg) {
    color: #ffb36b;
  }
  .nums b {
    font-size: 18px;
  }
  .acts {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
  }
  .g {
    display: flex;
    gap: 10px;
    align-items: center;
  }
  .g > span:last-child {
    display: grid;
    font-size: 13px;
  }
  .gi {
    display: grid;
    place-items: center;
    width: 34px;
    height: 34px;
    border-radius: 10px;
    background: var(--fill);
    color: var(--ink-3);
  }
  .gi.has {
    background: var(--warn-soft);
    color: var(--warn);
  }
  .ban {
    display: flex;
    gap: 8px;
    align-items: center;
    color: var(--bad);
  }
</style>
