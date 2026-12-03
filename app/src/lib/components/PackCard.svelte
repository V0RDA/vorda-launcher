<script lang="ts">
  // Карточка сборки (ТЗ §5): обложка с параллаксом и мотивом, фраза «что делаешь»,
  // фишки, друзья в игре, прогресс установки, бейдж обновления, свой эффект частиц.
  // Состояния: обычная, наведение (−6 px), фокус (кутики), нажатие (−2 px), установка, ошибка.
  import type { Effect, Fit, FriendRef, Genre } from '../bridge/types';
  import Icon from '../icons/Icon.svelte';
  import Avatar from './Avatar.svelte';
  import { cardFx } from '../fx/particles';
  import { motifFor } from './motif';
  import Cover from './Cover.svelte';
  import { cardStatus, MANUAL_ERROR } from '../logic/cardStatus';
  import { plural } from '../logic/text';
  import { sfx } from '../sound/audio';

  const gbs = (mb: number) => `${Math.round((mb / 1024) * 10) / 10} ГБ`.replace('.', ',');

  let {
    id = null,
    name,
    phrase,
    cover,
    effect,
    genres = null,
    loader,
    version,
    modCount,
    ru = false,
    fit = 'unknown',
    friends = [],
    progress = null,
    status = 'ready',
    error = null,
    meta = null,
    wide = false,
    current = false,
    playLabel = null,
    heavy = null,
    verdict = null,
    verdictText = null,
    crashed = false,
    onfixit,
    onopen,
    onplay,
    onrepair,
    onfocus,
  }: {
    /** id карточки каталога — для обложек из packs/covers.json */
    id?: string | null;
    name: string;
    phrase: string;
    cover: string | null;
    effect: Effect;
    genres?: Genre[] | null;
    loader: string;
    version: string;
    modCount: number | null;
    ru?: boolean;
    fit?: Fit;
    friends?: FriendRef[];
    progress?: number | null;
    status?: 'ready' | 'installing' | 'update' | 'error' | 'running' | 'catalog';
    error?: string | null;
    meta?: string | null;
    wide?: boolean;
    current?: boolean;
    playLabel?: string | null;
    /** Тяжёлая для этого ПК: рекомендуемая и минимальная память (разбор обращений: «нужно 12 ГБ», а у игрока 16) */
    heavy?: { recommended: number; minimum: number; canGive: number } | null;
    /** Вердикт совместимости: fatal — «Не запустится», «Играть» заменяется на «Разобраться» */
    verdict?: 'ok' | 'warning' | 'fatal' | null;
    verdictText?: string | null;
    /** L10: сборка вылетала в последнем запуске — только тогда warning превращается в «Может не запуститься» */
    crashed?: boolean;
    onfixit?: () => void;
    onopen: () => void;
    onplay?: () => void;
    onrepair?: () => void;
    onfocus?: () => void;
  } = $props();

  let el: HTMLElement;
  let coverEl: HTMLElement;
  let hasImg = $state(false);
  const motif = $derived(motifFor(genres, effect));
  // Один статус-чип вместо красной строки: понятно, что со сборкой и что делать
  const chip = $derived(cardStatus({ status, verdict, verdictText, progress, error, fit, crashed }));
  // Кнопка по смыслу: не запустится — «Разобраться», сломана — «Починить», иначе — играть/установить
  const action = $derived(
    status === 'installing'
      ? null
      : status === 'error'
        ? onrepair
          ? error?.startsWith(MANUAL_ERROR)
            ? { label: 'Что скачать', icon: 'download' as const, run: onrepair, danger: true }
            : { label: 'Починить', icon: 'wrench' as const, run: onrepair, danger: true }
          : null
        : verdict === 'fatal' && onfixit
          ? { label: 'Исправить', icon: 'wand' as const, run: onfixit, danger: true }
          : onplay
            ? { label: playLabel ?? 'Играть', icon: status === 'catalog' ? ('download' as const) : ('play' as const), run: onplay, danger: false }
            : null,
  );

  function enter() {
    cardFx.enter(el, effect);
    sfx('move');
    onfocus?.();
  }
  function leave() {
    cardFx.leave(el);
    if (coverEl) coverEl.style.transform = '';
  }
  // Параллакс обложки 2–4 px — прямо в style, без реактивности на каждый кадр
  function move(e: PointerEvent) {
    const r = el.getBoundingClientRect();
    const dx = (e.clientX - r.left) / r.width - 0.5;
    const dy = (e.clientY - r.top) / r.height - 0.5;
    coverEl.style.transform = `translate3d(${(-dx * 7).toFixed(1)}px,${(-dy * 5).toFixed(1)}px,0) scale(1.06)`;
  }
  function key(e: KeyboardEvent) {
    if (e.key === 'Enter' && e.target === el) {
      e.preventDefault();
      sfx('select');
      onopen();
    }
  }
</script>

<!-- Карточка — группа с вложенной кнопкой «Играть», поэтому article, а не button; Enter открывает страницу -->
<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
<article
  bind:this={el}
  class="card fx state-{status}"
  class:fatal={verdict === 'fatal'}
  class:wide
  class:current
  tabindex="0"
  aria-label="{name}. {phrase}"
  onpointerenter={enter}
  onpointerleave={leave}
  onpointermove={move}
  onfocusin={enter}
  onfocusout={(e) => !el.contains(e.relatedTarget as Node) && leave()}
  onkeydown={key}
  onclick={(e) => {
    if ((e.target as HTMLElement).closest('button')) return;
    sfx('select');
    onopen();
  }}
>
  <div class="cover">
    <div class="art" bind:this={coverEl}>
      <!-- L17: превью → полная обложка → covers.json → иконка → сгенерированная плашка -->
      <Cover src={cover} {id} {name} {loader} {version} {modCount} compact={false} bind:shown={hasImg} />
    </div>
    {#if hasImg}
      <svg class="motif" viewBox="0 0 24 24" shape-rendering="crispEdges" aria-hidden="true">
        {#each motif as r, i (i)}<rect x={r[0]} y={r[1]} width={r[2]} height={r[3]} fill={r[4]} />{/each}
      </svg>
    {/if}
    <div class="shade"></div>

    <div class="badges">
      {#if ru}<span class="tag">RU</span>{/if}
    </div>

    {#if heavy}
      <div class="heavy" title="Игре можно отдать {gbs(heavy.canGive)} — остальное нужно системе">
        <Icon name="alert" size={13} />
        <span><b>Тяжёлая для твоего ПК</b><br />Рекомендуем {gbs(heavy.recommended)} · минимум {gbs(heavy.minimum)}</span>
      </div>
    {/if}

    {#if friends.length}
      <div class="friends" title="Сейчас играют: {friends.map((f) => f.nick).join(', ')}">
        {#each friends.slice(0, 3) as f (f.id)}<Avatar id={f.avatar} user={f.id} size={22} ring="ok" />{/each}
        <span class="fl">{friends.length === 1 ? friends[0].nick : `${friends.length} ${plural(friends.length, ['друг', 'друга', 'друзей'])}`} в игре</span>
      </div>
    {/if}

    {#if action}
      <button class="play btn {action.danger ? 'danger' : 'primary'}" onclick={action.run} tabindex="-1" aria-label="{action.label}: {name}">
        <Icon name={action.icon} size={16} />{action.label}
      </button>
    {/if}
    {#if status === 'installing'}
      <span class="pbar" role="progressbar" aria-label="Установка {name}" aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.round((progress ?? 0) * 100)}><i style:transform="scaleX({progress ?? 0})"></i></span>
    {/if}
  </div>

  <div class="body">
    {#if chip}
      <span class="status {chip.kind}" title={chip.hint}><i></i>{chip.label}</span>
    {/if}
    <h3 class="name disp">{name}</h3>
    <p class="phrase">{phrase || (chip && chip.kind !== 'ok' ? chip.hint : `${loader} ${version}`)}</p>
    <div class="chips">
      <span class="tag">{loader} {version}</span>
      {#if modCount}<span class="tag mono">{modCount} {plural(modCount, ['мод', 'мода', 'модов'])}</span>{/if}
      {#if meta}<span class="tag meta">{meta}</span>{/if}
    </div>
  </div>
</article>

<style>
  .card {
    --lift: 0px;
    position: relative;
    display: flex;
    flex-direction: column;
    border-radius: var(--r3);
    background: rgba(14, 15, 21, 0.9);
    border: 1px solid var(--line);
    cursor: pointer;
    transform: translate3d(0, var(--lift), 0);
    box-shadow: 0 6px 18px rgba(0, 0, 0, 0.25);
    transition:
      transform 180ms var(--ease),
      box-shadow 180ms var(--ease),
      border-color 180ms;
    /* без paint — иначе обрежутся кутики фокуса */
    contain: layout style;
    outline: none;
  }
  .card:hover,
  .card:focus-within,
  .card.current {
    --lift: -6px;
    border-color: var(--line-2);
    box-shadow: 0 24px 48px rgba(0, 0, 0, 0.55);
  }
  .card:active {
    --lift: -2px;
    transition-duration: 90ms;
  }
  .card.fatal,
  .card.state-error {
    border-color: rgba(255, 107, 107, 0.45);
  }
  .cover {
    position: relative;
    aspect-ratio: 16 / 10;
    border-radius: var(--r3) var(--r3) 0 0;
    overflow: hidden;
    background: var(--bg-3);
  }
  .wide .cover {
    aspect-ratio: 16 / 9;
  }
  .art {
    position: absolute;
    inset: -6px;
    transition: transform 0.4s var(--ease);
  }
  .art > :global(*) {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .motif {
    position: absolute;
    right: 10px;
    bottom: 10px;
    width: 30px;
    height: 30px;
    filter: drop-shadow(0 2px 6px rgba(0, 0, 0, 0.6));
    transition: transform 180ms var(--ease);
  }
  .card:hover .motif {
    transform: translateY(-3px) rotate(-6deg);
  }
  .shade {
    position: absolute;
    inset: 0;
    background: linear-gradient(180deg, rgba(0, 0, 0, 0.3) 0%, transparent 30%, transparent 60%, rgba(0, 0, 0, 0.5) 100%);
    pointer-events: none;
  }
  .badges {
    position: absolute;
    top: 10px;
    left: 10px;
    display: flex;
    gap: 6px;
  }
  .heavy {
    position: absolute;
    left: 8px;
    right: 8px;
    top: 38px;
    display: flex;
    gap: 6px;
    align-items: flex-start;
    padding: 6px 8px;
    border-radius: 6px;
    background: rgba(52, 14, 14, 0.86);
    color: #ffb3b3;
    font-size: 11.5px;
    line-height: 1.35;
  }
  .heavy b {
    color: #fff;
  }
  .friends {
    position: absolute;
    left: 10px;
    bottom: 10px;
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 3px 8px 3px 3px;
    border-radius: 8px;
    background: rgba(0, 0, 0, 0.55);
    font-size: 11.5px;
    font-weight: 700;
  }
  .friends .fl {
    margin-left: 4px;
  }
  .play {
    position: absolute;
    right: 12px;
    bottom: 12px;
    height: 38px;
    padding: 0 16px;
    font-size: 13.5px;
    opacity: 0;
    transform: translateY(6px);
    transition:
      opacity 180ms var(--ease),
      transform 180ms var(--ease),
      box-shadow 180ms;
  }
  .card:hover .play,
  .card:focus-within .play,
  .card.current .play {
    opacity: 1;
    transform: none;
    box-shadow: 0 0 22px color-mix(in srgb, var(--ac) 55%, transparent);
  }
  .play.danger {
    box-shadow: none !important;
  }
  .pbar {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    height: 4px;
    background: rgba(0, 0, 0, 0.5);
  }
  .pbar i {
    display: block;
    height: 100%;
    background: var(--ac);
    transform-origin: left;
    transition: transform var(--t-panel) var(--ease);
  }
  .body {
    display: grid;
    gap: 7px;
    padding: 14px 16px 16px;
  }
  /* Статус-чип: точка + слово, цвет по смыслу */
  .status {
    justify-self: start;
    display: inline-flex;
    align-items: center;
    gap: 7px;
    height: 24px;
    padding: 0 10px 0 8px;
    border-radius: 12px;
    font-size: 12px;
    font-weight: 800;
    background: var(--fill);
    color: var(--ink-2);
  }
  .status i {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: currentColor;
  }
  .status.ok {
    background: var(--ok-soft);
    color: var(--ok);
  }
  .status.warn {
    background: var(--warn-soft);
    color: var(--warn);
  }
  .status.bad {
    background: var(--bad-soft);
    color: #ff8f8f;
  }
  .status.busy {
    background: var(--ac-soft);
    color: var(--ac);
  }
  .status.busy i {
    animation: pulse 1.2s ease-in-out infinite;
  }
  .status.info {
    background: rgba(156, 211, 255, 0.14);
    color: #9cd3ff;
  }
  .name {
    font-size: 17px;
    font-weight: 700;
    line-height: 1.2;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .phrase {
    font-size: 13.5px;
    line-height: 1.45;
    color: var(--ink-3);
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
    min-height: 2.9em;
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 5px;
    margin-top: 2px;
  }
  .chips .tag {
    height: 24px;
    font-size: 12px;
    background: rgba(255, 255, 255, 0.07);
  }
  .meta {
    color: var(--ink-3);
  }
</style>
