<script lang="ts" generics="T extends string">
  import Check from "@lucide/svelte/icons/check";
  import ChevronDown from "@lucide/svelte/icons/chevron-down";
  import { FirstLetters, move, type Option } from "./options";
  import Popover from "./Popover.svelte";

  interface Props {
    /** Name of the list. The field shows it, because the values can be too many for it. */
    label: string;
    options: readonly Option<T>[];
    values: readonly T[];
    /** Why no other value can be chosen now. */
    full?: string | undefined;
    /** Adds a value, or removes it. The list stays open. */
    ontoggle: (value: T) => void;
  }

  const { label, options, values, full, ontoggle }: Props = $props();

  const id = $props.id();
  const letters = new FirstLetters();
  let field = $state<HTMLButtonElement>();
  let open = $state(false);
  let active = $state(0);

  const isUnavailable = (value: T): boolean => full !== undefined && !values.includes(value);

  function show(): void {
    active = Math.max(
      options.findIndex(({ value }) => values.includes(value)),
      0,
    );
    open = true;
  }

  function toggle(index: number): void {
    const option = options[index];
    if (option && !isUnavailable(option.value)) ontoggle(option.value);
  }

  function onkeydown(event: KeyboardEvent): void {
    const { key } = event;
    if (letters.accepts(event)) {
      const found = letters.find(
        event,
        options.map((option) => option.label),
        active,
      );
      if (!open) show();
      active = found ?? active;
    } else if (!open) {
      if (!["ArrowDown", "ArrowUp", "Enter", " "].includes(key)) return;
      show();
    } else if (key === "Enter" || key === " ") {
      toggle(active);
    } else if (key === "Tab") {
      open = false;
      return;
    } else {
      const next = move(key, active, options.length, "y");
      if (next === undefined) return;
      active = next;
    }
    event.preventDefault();
  }

  /** Keeps the active option in view. */
  function follow(element: HTMLElement): void {
    if (element.dataset["active"] === "true") element.scrollIntoView({ block: "nearest" });
  }
</script>

<button
  bind:this={field}
  type="button"
  role="combobox"
  aria-haspopup="listbox"
  aria-expanded={open}
  aria-controls="{id}-list"
  aria-label={label}
  aria-activedescendant={open ? `${id}-${String(active)}` : undefined}
  class="flex min-h-control items-center justify-between gap-2 rounded-control border border-rule-strong px-2 text-left hover:bg-hover"
  onclick={() => {
    if (open) open = false;
    else show();
  }}
  {onkeydown}
>
  {label}
  <ChevronDown size="0.875rem" class="shrink-0 text-text-2" />
</button>

{#if open && field}
  <Popover anchor={field} {label} takesFocus={false} onclose={() => (open = false)}>
    <ul
      id="{id}-list"
      role="listbox"
      aria-multiselectable="true"
      aria-label={label}
      class="min-w-[calc(var(--anchor-width)-10px)]"
    >
      {#each options as option, index (option.value)}
        {const isChosen = $derived(values.includes(option.value))}
        <!-- The field keeps the focus and handles the keys. -->
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <li
          {@attach follow}
          id="{id}-{index}"
          role="option"
          aria-selected={isChosen}
          aria-disabled={isUnavailable(option.value) ? true : undefined}
          data-active={index === active}
          class="flex min-h-row cursor-pointer items-center gap-2 rounded-control py-1 pr-3 pl-1 aria-disabled:cursor-default aria-disabled:text-text-3 data-[active=true]:bg-hover"
          onpointermove={() => (active = index)}
          onpointerdown={(event) => {
            event.preventDefault();
          }}
          onclick={() => {
            toggle(index);
          }}
        >
          <span class="w-4 shrink-0 text-accent">
            {#if isChosen}<Check size="0.875rem" />{/if}
          </span>
          {option.label}
        </li>
      {/each}
    </ul>
    {#if full !== undefined}
      <p class="px-2 py-1 text-note text-text-2" role="status">{full}</p>
    {/if}
  </Popover>
{/if}
