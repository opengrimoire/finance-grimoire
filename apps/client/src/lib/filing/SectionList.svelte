<script lang="ts">
  import { explained } from "$lib/explain/explainer.svelte";
  import { sectionTopic } from "$lib/explain/topics";
  import { move, type Option } from "$lib/parts/options";
  import { words } from "$lib/texts/index.svelte";
  import { isPart } from "./names";

  interface Props {
    /** Places of the document, each with the words of the company. */
    sections: readonly Option<string>[];
    /** Section that the user chose last. */
    value: string;
    onselect: (value: string) => void;
  }

  const { sections, value, onselect }: Props = $props();

  let list = $state<HTMLElement>();

  /** The arrow keys move through the sections. Only one of them is a stop for the Tab key. */
  function onkeydown(event: KeyboardEvent): void {
    if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return;
    const buttons = [...(list?.querySelectorAll("button") ?? [])];
    const from = buttons.findIndex((button) => button === event.target);
    const next = move(event.key, from, buttons.length, "y");
    if (next === undefined) return;
    event.preventDefault();
    buttons[next]?.focus();
  }
</script>

<nav aria-label={words.t.filings.sections}>
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <ul bind:this={list} {onkeydown}>
    {#each sections as section (section.value)}
      {const isCurrent = $derived(section.value === value)}
      <li>
        <button
          type="button"
          aria-current={isCurrent ? "location" : undefined}
          tabindex={isCurrent ? 0 : -1}
          class={[
            "min-h-row w-full border-l-2 px-3 py-1 text-left -outline-offset-2 hover:bg-hover",
            isCurrent ? "border-accent" : "border-transparent",
            isPart(section.label) && "mt-2 font-semibold",
          ]}
          onclick={() => {
            onselect(section.value);
          }}
        >
          {const topic = $derived(sectionTopic(section.label, words.t))}
          <span class={topic && "term"} {@attach explained(topic, false)}>{section.label}</span>
        </button>
      </li>
    {/each}
  </ul>
</nav>
