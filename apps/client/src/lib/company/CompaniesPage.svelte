<script lang="ts">
  import type { Backend } from "$lib/backend";
  import type { DataList } from "$lib/data/list.svelte";
  import ListNotice from "$lib/data/ListNotice.svelte";
  import Button from "$lib/parts/Button.svelte";
  import Notice from "$lib/parts/Notice.svelte";
  import TableShape from "$lib/parts/TableShape.svelte";
  import { words } from "$lib/texts/index.svelte";

  interface Props {
    backend: Backend;
    list: DataList;
    onopen: (company: string) => void;
  }

  const { backend, list, onopen }: Props = $props();

  let companies = $derived(backend.companies());
</script>

<div class="h-full overflow-auto px-6 py-4">
  <ListNotice {list} />
  {#await companies}
    <TableShape label={words.t.preparing} columns={0} />
  {:then found}
    {#if found.length === 0}
      <p>{words.t.companies.none}</p>
    {:else}
      <ul aria-label={words.t.companies.label} class="max-w-prose">
        {#each found as company (company)}
          <li class="border-b border-rule">
            <button
              type="button"
              class="h-control w-full px-2 text-left -outline-offset-2 hover:bg-hover"
              onclick={() => {
                onopen(company);
              }}
            >
              {company.toUpperCase()}
            </button>
          </li>
        {/each}
      </ul>
    {/if}
  {:catch}
    <Notice>
      {words.t.problems.data}
      {#snippet action()}
        <Button onclick={() => (companies = backend.companies())}>{words.t.problems.retry}</Button>
      {/snippet}
    </Notice>
  {/await}
</div>
