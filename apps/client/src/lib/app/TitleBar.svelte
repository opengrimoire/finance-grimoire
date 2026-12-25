<script lang="ts">
  import type { Snippet } from "svelte";
  import { words } from "$lib/texts/index.svelte";
  import { currentWindow } from "./window";
  import WindowControls from "./WindowControls.svelte";

  interface Props {
    /** Buttons at the start of the bar, for a window without room for the navigation. */
    children?: Snippet;
  }

  const { children }: Props = $props();

  const appWindow = currentWindow();
</script>

<!-- Tauri moves the window with this area, except on its buttons. Two clicks fill the screen. -->
<header data-tauri-drag-region="deep" class="flex min-h-bar shrink-0 items-center gap-1 px-1.5 select-none">
  {@render children?.()}
  <span class="truncate px-1.5 text-text-2">{words.t.window.name}</span>
  {#if appWindow}<WindowControls {appWindow} />{/if}
</header>
