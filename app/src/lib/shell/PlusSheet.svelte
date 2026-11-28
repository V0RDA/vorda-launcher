<script lang="ts">
  // Окно VORDA+ из шапки: подписка на видном месте (22.11). Внутри — общий PlusPanel; оплата картой и нехватка
  // вордов передаются наверх (TopBar откроет «Ворды» с пополнением).
  import Sheet from '../components/Sheet.svelte';
  import PlusPanel from './PlusPanel.svelte';
  import { wallet } from '../state/wallet.svelte';

  let { onclose, ontopup, onshort }: { onclose: () => void; ontopup: (months: number, rub: number) => void; onshort: (need: number) => void } = $props();
  void wallet.refresh();
</script>

<Sheet title="VORDA+" width={640} {onclose}>
  <PlusPanel {ontopup} {onshort} />
</Sheet>
