<script lang="ts">
  import type { Companies } from "$lib/data/companies.svelte";
  import type { DataList } from "$lib/data/list.svelte";
  import ListNotice from "$lib/data/ListNotice.svelte";
  import Button from "$lib/parts/Button.svelte";
  import Notice from "$lib/parts/Notice.svelte";
  import TableShape from "$lib/parts/TableShape.svelte";
  import { words } from "$lib/texts/index.svelte";
  import CompanyRow from "./CompanyRow.svelte";

  interface Props {
    companies: Companies;
    list: DataList;
    onopen: (company: string) => void;
  }

  const { companies, list, onopen }: Props = $props();
</script>

<div class="h-full overflow-auto px-6 py-4">
  <ListNotice {list} />
  {#if companies.isBroken}
    <Notice>
      {words.t.problems.data}
      {#snippet action()}
        <Button onclick={() => void companies.follow()}>{words.t.problems.retry}</Button>
      {/snippet}
    </Notice>
  {:else if companies.all === undefined}
    <TableShape label={words.t.preparing} columns={0} />
  {:else if companies.all.length === 0}
    <p>{words.t.companies.none}</p>
  {:else}
    <ul aria-label={words.t.companies.label} class="max-w-prose">
      {#each companies.all as company (company.id)}
        <CompanyRow
          {company}
          {companies}
          onopen={() => {
            onopen(company.id);
          }}
        />
      {/each}
    </ul>
  {/if}
</div>
