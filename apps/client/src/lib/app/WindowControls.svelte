<script lang="ts">
  import Minimize2 from "@lucide/svelte/icons/minimize-2";
  import Minus from "@lucide/svelte/icons/minus";
  import Square from "@lucide/svelte/icons/square";
  import X from "@lucide/svelte/icons/x";
  import type { Component } from "svelte";
  import type { AppWindow } from "$lib/backend";
  import { words } from "$lib/texts/index.svelte";

  interface Props {
    appWindow: AppWindow;
  }

  const { appWindow }: Props = $props();

  const t = $derived(words.t.window);
  let isMaximized = $state(false);

  async function readSize(): Promise<void> {
    isMaximized = await appWindow.isMaximized();
  }

  /** The window stays as it is when the system refuses, so the console is the only place for the reason. */
  function run(action: () => Promise<void>): void {
    action().catch((error: unknown) => {
      console.error("The window did not change.", error);
    });
  }

  $effect(() => {
    run(readSize);
  });
</script>

<svelte:window
  onresize={() => {
    run(readSize);
  }}
/>

{#snippet control(
  label: string,
  Icon: Component<{ size?: string; strokeWidth?: number }>,
  hover: string,
  action: () => Promise<void>,
)}
  <!-- The system has its own keys for the window. A press keeps the focus where it is. -->
  <button
    type="button"
    tabindex="-1"
    aria-label={label}
    class={["inline-flex size-7 items-center justify-center rounded-control text-text-2", hover]}
    onmousedown={(event) => {
      event.preventDefault();
    }}
    onclick={() => {
      run(action);
    }}
  >
    <Icon size="0.875rem" strokeWidth={1.5} />
  </button>
{/snippet}

<div class="ml-auto flex shrink-0 gap-0.5">
  {@render control(t.minimize, Minus, "hover:bg-frame-hover hover:text-text", () => appWindow.minimize())}
  {@render control(
    isMaximized ? t.restore : t.maximize,
    isMaximized ? Minimize2 : Square,
    "hover:bg-frame-hover hover:text-text",
    () => appWindow.toggleMaximize(),
  )}
  {@render control(t.close, X, "hover:bg-close hover:text-on-close", () => appWindow.close())}
</div>
