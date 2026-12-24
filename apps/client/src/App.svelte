<script lang="ts">
  import FilingPage from "$lib/filing/FilingPage.svelte";
  import { type Figure, loadBackend, type Place, type ReportedStatement } from "$lib/backend";

  let shown = $state<{ address: string; place: Place }>();

  async function load(): Promise<{ statements: readonly ReportedStatement[]; open: (place: Place) => void }> {
    const backend = await loadBackend();
    const [company] = await backend.companies();
    if (company === undefined) return { statements: [], open: () => undefined };
    return {
      statements: await backend.reportedStatements(company, "income"),
      open: (place) => (shown = { address: backend.pageAddress(company, place), place }),
    };
  }

  function valueOf(figure: Figure): string {
    return figure.state === "reported" ? figure.value : "";
  }
</script>

<main class="grid h-screen grid-cols-2">
  <div class="overflow-auto">
    {#await load() then { statements, open }}
      {#each statements as { filing, title, periods, rows } (filing.accession)}
        <table>
          <caption>{title}</caption>
          <thead>
            <tr>
              <td></td>
              {#each periods as period (JSON.stringify(period))}<th scope="col">
                  {period.end}
                </th>{/each}
            </tr>
          </thead>
          <tbody>
            {#each rows as { label, figures }, index (index)}
              <tr>
                <th scope="row">{label}</th>
                {#each figures as figure (JSON.stringify(figure.period))}
                  <td>
                    {#if figure.state === "reported"}
                      <button
                        type="button"
                        onclick={() => {
                          open(figure.source.place);
                        }}
                      >
                        {valueOf(figure)}
                      </button>
                    {/if}
                  </td>
                {/each}
              </tr>
            {/each}
          </tbody>
        </table>
      {/each}
    {:catch error}
      <p role="alert">{String(error)}</p>
    {/await}
  </div>
  {#if shown}
    <FilingPage address={shown.address} title={shown.place.document} />
  {/if}
</main>
