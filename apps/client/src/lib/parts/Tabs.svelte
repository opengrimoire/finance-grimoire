<script lang="ts" generics="T extends string">
  import { move, type Option } from "./options";

  interface Props {
    label: string;
    tabs: readonly Option<T>[];
    value: T;
    onselect: (value: T) => void;
    /** Identifier of the element that shows the content of the selected tab. */
    panel: string;
  }

  const { label, tabs, value, onselect, panel }: Props = $props();

  const id = $props.id();
  let list = $state<HTMLElement>();

  function onkeydown(event: KeyboardEvent): void {
    const from = tabs.findIndex((tab) => tab.value === value);
    const next = move(event.key, from, tabs.length, "x");
    const tab = next === undefined ? undefined : tabs[next];
    if (next === undefined || !tab) return;
    event.preventDefault();
    onselect(tab.value);
    list?.querySelectorAll("button")[next]?.focus();
  }
</script>

<div
  bind:this={list}
  role="tablist"
  tabindex="-1"
  aria-label={label}
  class="flex gap-6 overflow-x-auto border-b border-rule"
  {onkeydown}
>
  {#each tabs as tab (tab.value)}
    <button
      type="button"
      role="tab"
      id="{id}-{tab.value}"
      aria-selected={tab.value === value}
      aria-controls={tab.value === value ? panel : undefined}
      tabindex={tab.value === value ? 0 : -1}
      class={[
        "min-h-control shrink-0 border-b-2 pt-0.5 -outline-offset-2 hover:text-text",
        tab.value === value ? "border-accent font-semibold text-text" : "border-transparent text-text-2",
      ]}
      onclick={() => {
        if (tab.value !== value) onselect(tab.value);
      }}
    >
      {tab.label}
    </button>
  {/each}
</div>
