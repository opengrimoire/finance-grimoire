<script lang="ts">
  import Button from "$lib/parts/Button.svelte";
  import Notice from "$lib/parts/Notice.svelte";
  import { words } from "$lib/texts/index.svelte";
  import type { DataList } from "./list.svelte";
  import { canRetry, noticeOf } from "./notice";

  interface Props {
    list: DataList;
  }

  const { list }: Props = $props();

  const notice = $derived(list.state && noticeOf(list.state));
  /** Only a list that has expired has a day to show. */
  const day = $derived(list.state?.list?.expired ? list.state.list.expires.slice(0, 10) : undefined);
  const sentence = $derived.by(() => {
    if (notice === undefined) return "";
    if (notice !== "expired") return words.t.list[notice];
    return words.t.list.expired(day === undefined ? undefined : words.format.date(day));
  });
</script>

{#if notice}
  <div class="mb-6">
    <Notice>
      {sentence}
      {#snippet action()}
        {#if canRetry(notice)}
          <Button pending={list.isBusy} onclick={() => void list.refresh()}>{words.t.problems.retry}</Button>
        {/if}
      {/snippet}
    </Notice>
  </div>
{/if}
