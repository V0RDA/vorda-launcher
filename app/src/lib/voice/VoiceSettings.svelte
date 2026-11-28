<!-- Настройки голосового: микрофон и выход, шумоподавление, режим (открытый микрофон с порогом / push-to-talk),
     проверка микрофона с живым уровнем. Открывается из плашки голосового (sheet) и в Настройках → Звук. -->
<script lang="ts">
  import { onDestroy } from 'svelte';
  import Sheet from '$lib/components/Sheet.svelte';
  import Switch from '$lib/components/Switch.svelte';
  import Slider from '$lib/components/Slider.svelte';
  import Icon from '$lib/icons/Icon.svelte';
  import { voice } from './voice.svelte';
  import { devices } from './audio';
  import { GATE } from './engine';

  let { sheet = false, onclose = () => {} }: { sheet?: boolean; onclose?: () => void } = $props();

  let inputs = $state<MediaDeviceInfo[]>([]);
  let outputs = $state<MediaDeviceInfo[]>([]);
  let testing = $state(false);
  let catching = $state(false);
  const s = $derived(voice.settings);

  async function refresh() {
    const d = await devices();
    inputs = d.inputs;
    outputs = d.outputs;
  }
  void refresh();

  async function test() {
    testing = !testing;
    await voice.testMic(testing);
    if (testing) await refresh(); // после разрешения появляются названия устройств
  }
  onDestroy(() => {
    if (testing) void voice.testMic(false);
    window.removeEventListener('keydown', catchKey, true);
  });

  function catchKey(e: KeyboardEvent) {
    e.preventDefault();
    e.stopPropagation();
    window.removeEventListener('keydown', catchKey, true);
    catching = false;
    if (e.code !== 'Escape') voice.saveSettings({ pttKey: e.code });
  }
  function startCatch() {
    catching = true;
    window.addEventListener('keydown', catchKey, true);
  }
  const keyName = (code: string) => code.replace(/^Key/, '').replace(/^Digit/, '').replace('Space', 'Пробел');
  // −100…0 dBFS → 0…100 % полоски
  const pct = (db: number) => Math.max(0, Math.min(100, ((db + 80) / 80) * 100));
</script>

{#snippet body()}
  <div class="vs">
    {#if !voice.available}<p class="hint">Звонки друзьям включатся вместе с обновлением сайта VORDA — настройки можно подготовить заранее.</p>{/if}
    <section>
      <h4>Как говорить</h4>
      <div class="seg" role="radiogroup" aria-label="Режим микрофона">
        <button role="radio" aria-checked={s.mode === 'open'} class:on={s.mode === 'open'} onclick={() => voice.saveSettings({ mode: 'open' })}>
          <Icon name="mic" size={16} /><b>Открытый микрофон</b><small>Звук идёт, когда ты говоришь громче порога</small>
        </button>
        <button role="radio" aria-checked={s.mode === 'ptt'} class:on={s.mode === 'ptt'} onclick={() => voice.saveSettings({ mode: 'ptt' })}>
          <Icon name="keyboard" size={16} /><b>Нажми и говори</b><small>Пока держишь клавишу — в лаунчере или в игре</small>
        </button>
      </div>
      {#if s.mode === 'ptt'}
        <div class="line">
          <span>Клавиша в лаунчере</span>
          <button class="btn sm glass fx" onclick={startCatch}>{catching ? 'Нажми клавишу… (Esc — отмена)' : keyName(s.pttKey)}</button>
        </div>
        <p class="hint">В игре — клавиша N (VORDA Nexus, меняется в настройках управления: «Голосовой: говорить»).</p>
      {/if}
    </section>

    <section>
      <h4>Микрофон</h4>
      <label class="sel">
        <span>Микрофон</span>
        <select value={s.inputId ?? ''} onchange={(e) => voice.saveSettings({ inputId: e.currentTarget.value || null })}>
          <option value="">Как в Windows</option>
          {#each inputs as d (d.deviceId)}{#if d.deviceId && d.deviceId !== 'default'}<option value={d.deviceId}>{d.label || 'Микрофон'}</option>{/if}{/each}
        </select>
      </label>
      <div class="meter" aria-hidden="true">
        <i style="width:{pct(voice.micDb)}%" class:loud={voice.micDb >= s.gateDb}></i>
        {#if s.mode === 'open'}<b style="left:{pct(s.gateDb)}%" title="Порог"></b>{/if}
      </div>
      <button class="btn sm fx" class:primary={!testing} class:glass={testing} onclick={test}><Icon name={testing ? 'stop' : 'mic'} size={14} />{testing ? 'Остановить проверку' : 'Проверить микрофон'}</button>
      {#if voice.micError}<p class="err">{voice.micError}</p>{/if}
      {#if s.mode === 'open'}
        <Slider label="Порог: тише — не передаём" min={GATE.min} max={GATE.max} step={1} value={s.gateDb} format={(v) => `${v} дБ`} onchange={(v) => voice.saveSettings({ gateDb: v })} />
      {/if}
      <Slider label="Громкость собеседников" min={0} max={200} step={5} value={s.volume} format={(v) => `${v} %`} onchange={(v) => voice.saveSettings({ volume: v })} />
      <Slider label="Громкость микрофона" min={0} max={200} step={5} value={s.micGain} format={(v) => `${v} %`} onchange={(v) => voice.saveSettings({ micGain: v })} />
      <Switch label="Шумоподавление" hint="Убирает вентилятор, клавиатуру и гул" checked={s.noiseSuppression} onchange={(v) => voice.saveSettings({ noiseSuppression: v })} />
      <Switch label="Подавление эха" hint="Нужно, если играешь без наушников" checked={s.echoCancellation} onchange={(v) => voice.saveSettings({ echoCancellation: v })} />
      <Switch label="Авто-громкость" hint="Выравнивает тихий и громкий голос" checked={s.autoGain} onchange={(v) => voice.saveSettings({ autoGain: v })} />
    </section>

    <section>
      <h4>Звук</h4>
      {#if outputs.length > 1}
        <label class="sel">
          <span>Куда выводить</span>
          <select value={s.outputId ?? ''} onchange={(e) => voice.saveSettings({ outputId: e.currentTarget.value || null })}>
            <option value="">Как в Windows</option>
            {#each outputs as d (d.deviceId)}{#if d.deviceId && d.deviceId !== 'default'}<option value={d.deviceId}>{d.label || 'Устройство'}</option>{/if}{/each}
          </select>
        </label>
      {/if}
      <Switch label="Звук входящего звонка" checked={s.ringSound} onchange={(v) => voice.saveSettings({ ringSound: v })} />
      <Switch label="Звонки во время игры" hint="Лаунчер не засыпает, пока идёт игра (+~100 МБ памяти), и звонок придёт прямо в игру" checked={s.ringInGame} onchange={(v) => voice.saveSettings({ ringInGame: v })} />
      <p class="hint">Громкость каждого собеседника — нажми на его имя в голосовом. Звук идёт напрямую между вами, через сервер VORDA — только если сеть не пускает напрямую; разговоры не записываются.</p>
    </section>
  </div>
{/snippet}

{#if sheet}
  <Sheet title="Голосовой" width={420} {onclose}>{@render body()}</Sheet>
{:else}
  {@render body()}
{/if}

<style>
  .vs {
    display: grid;
    gap: 18px;
  }
  section {
    display: grid;
    gap: 10px;
  }
  h4 {
    margin: 0;
    font-family: var(--f-disp);
    font-size: 15px;
  }
  .seg {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
  }
  .seg button {
    display: grid;
    gap: 4px;
    justify-items: start;
    padding: 12px;
    border-radius: 14px;
    background: var(--fill);
    border: 1px solid var(--line);
    color: inherit;
    text-align: left;
    cursor: pointer;
  }
  .seg button.on {
    border-color: var(--ac);
    background: var(--ac-soft);
  }
  .seg small,
  .hint {
    color: var(--ink-3);
    font-size: 12.5px;
    margin: 0;
  }
  .line,
  .sel {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
  }
  .sel select {
    max-width: 230px;
    padding: 7px 10px;
    border-radius: 10px;
    background: var(--fill-2);
    border: 1px solid var(--line);
    color: inherit;
    font: inherit;
  }
  .meter {
    position: relative;
    height: 10px;
    border-radius: 6px;
    background: var(--fill-2);
    overflow: hidden;
  }
  .meter i {
    position: absolute;
    inset: 0 auto 0 0;
    background: var(--ink-4);
  }
  .meter i.loud {
    background: var(--ok);
  }
  .meter b {
    position: absolute;
    top: 0;
    bottom: 0;
    width: 2px;
    background: var(--warn);
  }
  .err {
    margin: 0;
    color: var(--bad);
    font-size: 13px;
  }
</style>
