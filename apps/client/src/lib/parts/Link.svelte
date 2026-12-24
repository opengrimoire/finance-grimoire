<script lang="ts">
  import type { Snippet } from "svelte";

  interface Props {
    /** Address outside the app. */
    href: string;
    /** Opens the address in the browser of the system. The window of the app never leaves its page. */
    onopen: (address: string) => void;
    children: Snippet;
  }

  const { href, onopen, children }: Props = $props();
</script>

<a
  {href}
  rel="noreferrer"
  class="rounded-control text-accent underline decoration-1 underline-offset-2 hover:decoration-2"
  onclick={(event) => {
    event.preventDefault();
    onopen(href);
  }}
>
  {@render children()}
</a>
