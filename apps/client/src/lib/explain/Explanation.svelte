<script lang="ts">
  import type { Attachment } from "svelte/attachments";
  import { float } from "$lib/parts/float";
  import { openLayer } from "$lib/parts/layers";
  import Formula from "$lib/source/Formula.svelte";
  import { words } from "$lib/texts/index.svelte";
  import { explainer } from "./explainer.svelte";

  interface Props {
    /** The surface stands in the same part of the window as its term, which is a landmark for a screen reader. */
    area: "main" | "aside";
  }

  const { area }: Props = $props();
  const id = $props.id();
  const open = $derived(
    explainer.open?.host.closest("main, aside")?.localName === area ? explainer.open : undefined,
  );

  /** Connects the term and its explanation for a screen reader. The term can already have a description. */
  function describe(host: HTMLElement): Attachment<HTMLElement> {
    return () => {
      const others = (): string[] =>
        (host.getAttribute("aria-describedby") ?? "")
          .split(" ")
          .filter((other) => other !== "" && other !== id);
      host.setAttribute("aria-describedby", [...others(), id].join(" "));
      return () => {
        const left = others();
        if (left.length > 0) host.setAttribute("aria-describedby", left.join(" "));
        else host.removeAttribute("aria-describedby");
      };
    };
  }

  /** Stands beside the term, so that the pointer can go on to the terms above and below. */
  function surface(host: HTMLElement): Attachment<HTMLElement> {
    return (element) => {
      const stop = float(element, host, "right-start");
      const leave = openLayer({
        elements: [element, host],
        closesOutside: true,
        close: () => {
          explainer.close();
        },
      });
      // A scroll that began earlier can still report itself, so only a term that moves closes the surface.
      const { x, y } = host.getBoundingClientRect();
      const onscroll = (): void => {
        const now = host.getBoundingClientRect();
        if (now.x !== x || now.y !== y) explainer.close();
      };
      document.addEventListener("scroll", onscroll, { capture: true });
      return () => {
        document.removeEventListener("scroll", onscroll, { capture: true });
        leave();
        stop();
      };
    };
  }
</script>

{#key open}
  {#if open}
    {const { host, topic } = $derived(open)}
    {const example = $derived(explainer.example)}
    <div
      {id}
      role="tooltip"
      hidden={!explainer.isShown}
      class="floating w-88 max-w-[calc(100vw-1rem)] space-y-2 overflow-y-auto px-3 py-2 text-body"
      {@attach describe(host)}
      {@attach explainer.isShown && surface(host)}
      onpointerenter={() => {
        explainer.keep();
      }}
      onpointerleave={() => {
        explainer.leave();
      }}
    >
      <p>{topic.text.what}</p>
      {#if topic.how !== undefined}<p>{topic.how}</p>{/if}
      <p class="text-text-2">{topic.text.beware}</p>
      <!-- It comes last, because it arrives after the words. -->
      {#if example}
        <div class="border-t border-rule pt-2 text-note">
          <p>{words.t.source.formula}</p>
          <p class="text-text-2">{words.format.period(example.figure.period)}</p>
          <Formula figure={example.figure} label={example.label} />
        </div>
      {/if}
    </div>
  {/if}
{/key}
