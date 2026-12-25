<script lang="ts">
  interface Props {
    /** Names of the keys that are pressed together, for example `Ctrl` and `K`. */
    keys: readonly string[];
  }

  const { keys }: Props = $props();
</script>

<span class="inline-flex gap-1 whitespace-nowrap">
  {#each keys as key (key)}
    <kbd class="rounded-control border border-rule bg-frame px-1.5 text-note text-text-2">{key}</kbd>
  {/each}
</span>
