<script lang="ts">
  import { FILLS, shapeOf, type Slot } from "./chart";

  interface Props {
    slot: Slot;
  }

  const { slot }: Props = $props();
</script>

<!-- The color and the shape of a series, beside its name. -->
<svg width="10" height="10" viewBox="-5 -5 10 10" aria-hidden="true" class="shrink-0">
  <path d={shapeOf(slot)} class={FILLS[slot]} />
</svg>
