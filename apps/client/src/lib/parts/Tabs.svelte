<script lang="ts" generics="T extends string">
  import { move, type Option } from "./options";
  import { tooltip } from "./tooltip";

  interface Tab extends Option<T> {
    /** Why the tab cannot be chosen yet. It keeps its place, and the keyboard can reach it. */
    readonly unavailable?: string | undefined;
  }

  interface Props {
    label: string;
    tabs: readonly Tab[];
    value: T;
    onselect: (value: T) => void;
    /** Identifier of the element that shows the content of the selected tab. */
    panel: string;
  }

  const { label, tabs, value, onselect, panel }: Props = $props();

  const id = $props.id();
  let list = $state<HTMLElement>();

  /** Chooses a tab by its position and moves the keyboard to it. */
  export function choose(position: number): void {
    const tab = tabs[position];
    if (!tab) return;
    if (tab.unavailable === undefined && tab.value !== value) onselect(tab.value);
    const button = list?.querySelectorAll("button")[position];
    button?.focus();
    // A press shows why the tab cannot be chosen. The focus alone does not after a key with Ctrl.
    if (tab.unavailable !== undefined) button?.click();
  }

  function onkeydown(event: KeyboardEvent): void {
    const buttons = [...(list?.querySelectorAll("button") ?? [])];
    const from = buttons.findIndex((button) => button === document.activeElement);
    const next = move(event.key, from, tabs.length, "x");
    if (next === undefined || event.altKey) return;
    event.preventDefault();
    choose(next);
  }
</script>

<!-- Without room for all tabs in one line, they come closer and then use another line. None is ever cut. -->
<div class="@container">
  <div
    bind:this={list}
    role="tablist"
    tabindex="-1"
    aria-label={label}
    class="flex flex-wrap gap-x-6 border-b border-rule @max-md:gap-x-4"
    {onkeydown}
  >
    {#each tabs as tab (tab.value)}
      <button
        {@attach tab.unavailable === undefined ? undefined : tooltip(tab.unavailable)}
        type="button"
        role="tab"
        id="{id}-{tab.value}"
        aria-disabled={tab.unavailable === undefined ? undefined : true}
        aria-selected={tab.value === value}
        aria-controls={tab.value === value ? panel : undefined}
        tabindex={tab.value === value ? 0 : -1}
        class={[
          "min-h-control -mx-1 shrink-0 border-b-2 px-1 pt-0.5 -outline-offset-2",
          tab.value === value ? "border-accent font-semibold text-text" : "border-transparent",
          tab.unavailable !== undefined && "cursor-default text-text-3",
          tab.value !== value && tab.unavailable === undefined && "text-text-2 hover:text-text",
        ]}
        onclick={() => {
          if (tab.value !== value && tab.unavailable === undefined) onselect(tab.value);
        }}
      >
        {tab.label}
      </button>
    {/each}
  </div>
</div>
