<script lang="ts">
  import type { Snippet } from "svelte";
  import { currentWindow } from "$lib/app/window";
  import WindowControls from "$lib/app/WindowControls.svelte";
  import { openLayer, returnFocus } from "./layers";

  interface Props {
    title: string;
    onclose: () => void;
    children: Snippet;
    /** Buttons, with the main one last. */
    actions: Snippet;
  }

  const { title, onclose, children, actions }: Props = $props();

  const id = $props.id();
  const appWindow = currentWindow();

  function show(element: HTMLDialogElement): () => void {
    const before = document.activeElement;
    element.showModal();
    const leave = openLayer({
      elements: [element],
      closesOutside: false,
      close: () => {
        onclose();
      },
    });
    return () => {
      leave();
      if (before instanceof HTMLElement) returnFocus(before);
    };
  }
</script>

<dialog
  {@attach show}
  aria-labelledby="{id}-title"
  class="m-auto rounded-float border border-rule bg-raised text-text shadow-[0_0_0_200vmax_var(--color-scrim)] max-h-[calc(100dvh-5rem)] w-[min(32rem,calc(100vw-2rem))] flex-col p-6 open:flex"
  oncancel={(event) => {
    event.preventDefault();
    onclose();
  }}
>
  <h2 id="{id}-title" class="text-section font-semibold">{title}</h2>
  <div class="mt-3 min-h-0 overflow-auto">{@render children()}</div>
  <div class="mt-6 flex flex-wrap justify-end gap-2">{@render actions()}</div>
  {#if appWindow}
    <!-- The page and its title bar do not answer now, but the window still does. It is last, so the focus starts
         in the dialog. -->
    <div data-tauri-drag-region="deep" class="fixed inset-x-0 top-0 flex min-h-bar items-center px-1.5">
      <WindowControls {appWindow} />
    </div>
  {/if}
</dialog>
