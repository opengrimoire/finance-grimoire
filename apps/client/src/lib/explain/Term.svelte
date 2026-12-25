<script lang="ts">
  import { explained, type Topic } from "./explainer.svelte";

  interface Props {
    label: string;
    topic: Topic;
  }

  const { label, topic }: Props = $props();
</script>

<!-- A word that the app explains. It is a button, so that the keyboard reaches it. -->
<button type="button" class="term text-left" {@attach explained(topic, true)}>{label}</button>
