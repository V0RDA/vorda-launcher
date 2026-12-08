<!-- Значок формы квеста FTB (круг, квадрат, шестиугольник…) для кнопок выбора формы. -->
<script lang="ts">
  let { shape, size = 15 }: { shape: string; size?: number } = $props();
</script>

<i class="g {shape}" style:width="{size}px" style:height="{size}px" aria-hidden="true"></i>

<style>
  .g {
    display: inline-block;
    flex: none;
    background: currentColor;
    border-radius: 50%;
  }
  .square {
    border-radius: 2px;
  }
  .rsquare,
  .heart {
    border-radius: 4px;
  }
  .hexagon {
    border-radius: 0;
    clip-path: polygon(25% 4%, 75% 4%, 100% 50%, 75% 96%, 25% 96%, 0 50%);
  }
  .diamond {
    border-radius: 0;
    clip-path: polygon(50% 0, 100% 50%, 50% 100%, 0 50%);
  }
  .pentagon {
    border-radius: 0;
    clip-path: polygon(50% 0, 100% 38%, 82% 100%, 18% 100%, 0 38%);
  }
  .octagon {
    border-radius: 0;
    clip-path: polygon(30% 0, 70% 0, 100% 30%, 100% 70%, 70% 100%, 30% 100%, 0 70%, 0 30%);
  }
  .gear {
    box-shadow:
      0 0 0 2px var(--bg-2),
      0 0 0 3px currentColor;
    transform: scale(0.8);
  }
  .none {
    background: none;
    box-shadow: inset 0 0 0 1.5px currentColor;
    border-radius: 3px;
  }
</style>
