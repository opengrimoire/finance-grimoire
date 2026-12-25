<script lang="ts">
  import { preferences } from "$lib/app/preferences.svelte";
  import Button from "$lib/parts/Button.svelte";
  import { words } from "$lib/texts/index.svelte";

  const t = $derived(words.t.chart);
</script>

<!-- The app remembers it for all tables. -->
<Button kind="quiet" onclick={() => void preferences.chooseCharts(!preferences.hasCharts)}>
  {preferences.hasCharts ? t.hide : t.show}
</Button>
