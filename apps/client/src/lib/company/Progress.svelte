<script lang="ts">
  import type { CompanyStatus } from "$lib/backend";
  import { nameOf } from "./search";

  interface Props {
    company: CompanyStatus;
  }

  const { company }: Props = $props();
</script>

<!-- How much of the files of a company is here. -->
<div
  role="progressbar"
  aria-label={nameOf(company)}
  aria-valuemin={0}
  aria-valuemax={company.size}
  aria-valuenow={company.done}
  class="h-1 w-20 bg-rule"
>
  <div class="h-full bg-accent" style:width="{(100 * company.done) / Math.max(1, company.size)}%"></div>
</div>
