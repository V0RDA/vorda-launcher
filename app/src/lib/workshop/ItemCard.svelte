<script lang="ts">
  // Карточка вещи: превью, имя, редкость цветом, состояние (надето, примерка, своё, цена, скоро, награда).
  // Клик — примерить или надеть; звезда — в избранное.
  import Icon from '../icons/Icon.svelte';
  import ItemThumb from './ItemThumb.svelte';
  import VordMark from '../components/VordMark.svelte';
  import { RARITY, STATE_TEXT, type ItemState, type WItem } from './catalog';
  import type { Clip } from './clip';
  import type { VModel } from './vox';

  let { item, st, fav, selected, skin, slim = false, clip = null, model = null, index = 0, onpick, onfav }: { item: WItem; st: ItemState; fav: boolean; selected: boolean; skin?: string; slim?: boolean; clip?: Clip | null; model?: VModel | null; index?: number; onpick: () => void; onfav: () => void } = $props();
  // Появление рядами (220 мс, сдвиг 6 px) — только у первых трёх рядов, дальше без задержки
  const delay = $derived(Math.min(index, 18) * 18);
  const top = $derived(item.rarity === 'legendary' || item.rarity === 'mythic');
  let hover = $state(false);
  const r = $derived(RARITY[item.rarity]);
</script>

<div class="card st-{st} r-{item.rarity}" class:sel={selected} class:top style:--rc={r.color} style:--d="{delay}ms" onpointerenter={() => (hover = true)} onpointerleave={() => (hover = false)} role="presentation">
  <button class="pick" onclick={onpick} aria-pressed={selected} aria-label="{item.name}, {r.name}, {STATE_TEXT[st]}{item.price && st === 'buy' ? ` за ${item.price} вордов` : ''}">
    <span class="plinth" aria-hidden="true"></span>
    {#if item.rarity === 'mythic'}<span class="pearl" aria-hidden="true"></span>{/if}
    <span class="th"><ItemThumb {item} size={80} {skin} {slim} {clip} {model} live={hover || selected} /></span>
    <span class="nm">{item.name}</span>
    <span class="meta">
      {#if st === 'buy' && item.price}
        <span class="price"><VordMark size={16} />{item.price}</span>
      {:else if st === 'worn'}
        <span class="badge ok"><Icon name="check" size={12} />Надето</span>
      {:else if st === 'trying'}
        <span class="badge try"><Icon name="eye" size={12} />Примерка</span>
      {:else if st === 'streak'}
        <span class="badge fire"><Icon name="fire" size={12} />{item.streak} дн.</span>
      {:else if st === 'reward'}
        <span class="badge"><Icon name="gift" size={12} />Награда</span>
      {:else if st === 'soon'}
        <span class="badge"><Icon name="clock" size={12} />Скоро{item.price ? ` · ${item.price}` : ''}</span>
      {:else if st === 'closed'}
        <span class="badge"><Icon name="lock" size={12} />{item.price ?? ''}</span>
      {:else if item.source !== 'free'}
        <span class="badge mine"><Icon name="check" size={12} />{item.slot === 'graffiti' ? 'Куплено' : 'Твоё'}</span>
      {:else}
        <span class="badge free">Бесплатно</span>
      {/if}
      {#if item.duo}<span class="badge" title="Парное движение — нужен друг рядом"><Icon name="friends" size={12} /></span>{/if}
    </span>
    <span class="rar"><i class="pip r-{item.rarity}"></i>{r.name}</span>
  </button>
  <button class="star" class:on={fav} aria-pressed={fav} aria-label={fav ? 'Убрать из избранного' : 'В избранное'} onclick={onfav}><Icon name="star" size={14} /></button>
</div>

<style>
  .card {
    position: relative;
    content-visibility: auto;
    contain-intrinsic-size: 140px 172px;
    animation: card-in 220ms var(--ease) var(--d) both;
  }
  @keyframes card-in {
    from {
      opacity: 0;
      transform: translateY(6px);
    }
  }
  .pick {
    position: relative;
    width: 100%;
    display: grid;
    justify-items: center;
    gap: 5px;
    padding: 12px 8px 10px;
    border-radius: 16px;
    background: rgba(17, 18, 25, 0.94);
    border: 1px solid rgba(255, 255, 255, 0.06);
    overflow: hidden;
    transition:
      transform 120ms var(--ease),
      border-color 120ms var(--ease),
      background 120ms var(--ease);
  }
  /* полоска редкости сверху — тонкая, цветом редкости */
  .pick::before {
    content: '';
    position: absolute;
    left: 14px;
    right: 14px;
    top: 0;
    height: 2px;
    border-radius: 0 0 2px 2px;
    background: var(--rc);
    opacity: 0.55;
  }
  .r-base .pick::before,
  .r-common .pick::before {
    opacity: 0.18;
  }
  /* «подиум» под вещью: мягкий круг цвета редкости, вещь стоит на нём */
  .plinth {
    position: absolute;
    left: 50%;
    top: 58px;
    width: 92px;
    height: 22px;
    margin-left: -46px;
    border-radius: 50%;
    background: radial-gradient(closest-side, color-mix(in srgb, var(--rc) 30%, transparent), transparent);
    opacity: 0.7;
    transition: opacity 120ms var(--ease);
  }
  .th {
    position: relative;
    display: grid;
    place-items: center;
    transition: transform 120ms var(--ease);
  }
  .pick:hover {
    transform: translateY(-2px);
    border-color: color-mix(in srgb, var(--rc) 35%, rgba(255, 255, 255, 0.1));
    background: rgba(21, 22, 30, 0.96);
  }
  .pick:hover .th {
    transform: translateY(-2px) scale(1.04);
  }
  .pick:hover .plinth {
    opacity: 1;
  }
  .pick:focus-visible {
    outline: 2px solid var(--ac);
    outline-offset: 2px;
  }
  /* легендарное и мифическое — редкий блик по рамке при наведении */
  .top .pick::after {
    content: '';
    position: absolute;
    inset: 0;
    border-radius: inherit;
    padding: 1px;
    background: linear-gradient(115deg, transparent 35%, color-mix(in srgb, var(--rc) 85%, #fff) 50%, transparent 65%) 200% 0 / 250% 100% no-repeat;
    -webkit-mask: linear-gradient(#000 0 0) content-box, linear-gradient(#000 0 0);
    -webkit-mask-composite: xor;
    mask: linear-gradient(#000 0 0) content-box, linear-gradient(#000 0 0);
    mask-composite: exclude;
    opacity: 0;
    pointer-events: none;
  }
  .top .pick:hover::after {
    opacity: 1;
    animation: glint 900ms var(--ease) both;
  }
  @keyframes glint {
    from {
      background-position: 200% 0;
    }
    to {
      background-position: -60% 0;
    }
  }
  /* ---- язык редкостей (cosmetics-hd, rarityFx.ts / core/Rarity): чем реже, тем больше света ----
     В покое — только статичные градиенты (сотни карточек в сетке ничего не пересчитывают каждый кадр);
     движение — лишь у карточки под мышью или выбранной. */
  .r-rare .pick {
    box-shadow: inset 0 -36px 44px -38px color-mix(in srgb, var(--rc) 40%, transparent);
  }
  .r-epic .pick {
    box-shadow: inset 0 -40px 50px -36px color-mix(in srgb, var(--rc) 55%, transparent);
  }
  .r-legendary .pick,
  .r-mythic .pick {
    box-shadow:
      inset 0 -44px 54px -34px color-mix(in srgb, var(--rc) 62%, transparent),
      0 0 18px -8px color-mix(in srgb, var(--rc) 60%, transparent);
  }
  /* легендарное: лучи за вещью; мифическое: перламутровая рамка */
  .r-legendary .plinth::before,
  .r-mythic .plinth::before {
    content: '';
    position: absolute;
    left: 50%;
    top: 50%;
    width: 120px;
    height: 120px;
    margin: -96px 0 0 -60px;
    border-radius: 50%;
    background: repeating-conic-gradient(from 0deg, color-mix(in srgb, var(--rc) 34%, transparent) 0 6deg, transparent 6deg 22deg);
    -webkit-mask: radial-gradient(closest-side, #000 20%, transparent);
    mask: radial-gradient(closest-side, #000 20%, transparent);
    opacity: 0.55;
    pointer-events: none;
  }
  .r-mythic .pearl {
    content: '';
    position: absolute;
    inset: 0;
    border-radius: inherit;
    padding: 1px;
    background: conic-gradient(from var(--ang, 0deg), #ff6b9a, #b98cff, #5bd0ff, #9dffd0, #ffd36b, #ff6b9a);
    -webkit-mask: linear-gradient(#000 0 0) content-box, linear-gradient(#000 0 0);
    -webkit-mask-composite: xor;
    mask: linear-gradient(#000 0 0) content-box, linear-gradient(#000 0 0);
    mask-composite: exclude;
    opacity: 0.75;
    pointer-events: none;
  }
  .r-epic .pick:hover::after {
    opacity: 1;
    animation: glint 1100ms var(--ease) both;
  }
  .r-epic .pick::after {
    content: '';
    position: absolute;
    inset: 0;
    border-radius: inherit;
    padding: 1px;
    background: linear-gradient(115deg, transparent 35%, color-mix(in srgb, var(--rc) 85%, #fff) 50%, transparent 65%) 200% 0 / 250% 100% no-repeat;
    -webkit-mask: linear-gradient(#000 0 0) content-box, linear-gradient(#000 0 0);
    -webkit-mask-composite: xor;
    mask: linear-gradient(#000 0 0) content-box, linear-gradient(#000 0 0);
    mask-composite: exclude;
    opacity: 0;
    pointer-events: none;
  }
  .r-legendary .pick:hover .plinth::before,
  .r-mythic .pick:hover .plinth::before,
  .r-legendary.sel .plinth::before,
  .r-mythic.sel .plinth::before {
    animation: rays 14s linear infinite;
    opacity: 0.8;
  }
  .r-mythic .pick:hover .pearl,
  .r-mythic.sel .pearl {
    animation: pearl 6s linear infinite;
  }
  @property --ang {
    syntax: '<angle>';
    inherits: false;
    initial-value: 0deg;
  }
  @keyframes rays {
    to {
      transform: rotate(1turn);
    }
  }
  @keyframes pearl {
    to {
      --ang: 360deg;
    }
  }
  .sel .pick {
    border-color: var(--ac);
    box-shadow: 0 0 0 1px var(--ac);
  }
  .st-worn .pick {
    border-color: color-mix(in srgb, var(--ok) 55%, transparent);
  }
  .nm {
    max-width: 100%;
    margin-top: 2px;
    font-size: 13px;
    font-weight: 700;
    line-height: 1.2;
    text-align: center;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .meta {
    display: flex;
    gap: 4px;
    align-items: center;
    min-height: 24px;
  }
  .badge.free {
    background: none;
    color: var(--ink-4);
    font-weight: 700;
  }
  .pip {
    width: 7px;
    height: 7px;
    transform: rotate(45deg);
    background: var(--rc);
    flex: none;
  }
  .pip.r-base,
  .pip.r-common {
    opacity: 0.6;
  }
  .rar {
    display: inline-flex;
    gap: 6px;
    align-items: center;
    font-size: 10.5px;
    color: color-mix(in srgb, var(--rc) 70%, var(--ink-3));
    font-weight: 700;
    letter-spacing: 0.02em;
  }
  .price,
  .badge {
    display: inline-flex;
    gap: 5px;
    align-items: center;
    padding: 2px 9px 2px 3px;
    border-radius: 99px;
    font-size: 12px;
    font-weight: 800;
    background: rgba(255, 255, 255, 0.06);
    color: var(--ink-2);
  }
  .badge {
    padding: 3px 9px;
    font-size: 11px;
  }
  .price {
    color: #fff;
    font-family: var(--f-mono);
    border: 1px solid rgba(255, 255, 255, 0.07);
  }
  .badge.ok {
    background: var(--ok-soft);
    color: var(--ok);
  }
  .badge.try {
    background: var(--ac-soft);
    color: var(--ac);
  }
  .badge.fire {
    background: rgba(255, 138, 76, 0.14);
    color: #ff9a4c;
  }
  .badge.mine {
    color: var(--rc);
  }
  .star {
    position: absolute;
    top: 8px;
    right: 8px;
    display: grid;
    place-items: center;
    width: 26px;
    height: 26px;
    border-radius: 9px;
    color: var(--ink-4);
    background: rgba(8, 9, 13, 0.6);
    opacity: 0;
    transition:
      opacity 120ms var(--ease),
      transform 120ms var(--ease);
  }
  .star:hover {
    transform: scale(1.1);
  }
  .card:hover .star,
  .star:focus-visible,
  .star.on {
    opacity: 1;
  }
  .star.on {
    color: #ffd36b;
  }
  @media (prefers-reduced-motion: reduce) {
    .card,
    .top .pick:hover::after {
      animation: none;
    }
  }
  /* «меньше движения»: лучи и перламутр не выключаются, а еле идут */
  @media (prefers-reduced-motion: reduce) {
    .r-legendary .pick:hover .plinth::before,
    .r-mythic .pick:hover .plinth::before,
    .r-legendary.sel .plinth::before,
    .r-mythic.sel .plinth::before {
      animation-duration: 40s;
    }
    .r-mythic .pick:hover .pearl,
    .r-mythic.sel .pick::before {
      animation-duration: 18s;
    }
  }
</style>
