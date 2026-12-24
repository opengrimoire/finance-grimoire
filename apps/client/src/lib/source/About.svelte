<script lang="ts">
  import type { Figure, Note } from "$lib/backend";
  import CheckButton from "$lib/figure/CheckButton.svelte";
  import { measureLabel } from "$lib/statements/standard";
  import { words } from "$lib/texts/index.svelte";

  interface Props {
    figure: Figure;
    label: string;
    /** Shows where another version comes from. `from` names the button. */
    onenter: (figure: Figure, from: string) => void;
  }

  const { figure, label, onenter }: Props = $props();

  const t = $derived(words.t.source);
  const notes = $derived("notes" in figure ? figure.notes : []);
  const versions = $derived("versions" in figure ? figure.versions : []);

  function textOf(note: Note): string {
    const { notes: texts } = t;
    if (note.name === "without_line")
      return texts.without_line(note.periods.map((period) => words.format.period(period)).join("; "));
    if (note.name === "left_out")
      return texts.left_out(note.measures.map((measure) => measureLabel(measure, words.t)).join("; "));
    return texts[note.name];
  }

  const originOf = (version: Figure): string =>
    version.state === "reported"
      ? t.filed(version.source.filing.form, words.format.date(version.source.filing.filed))
      : t.calculatedFrom;
</script>

<!-- What to know about a number before one trusts it. -->
{#if notes.length > 0}
  <ul class="mt-2 max-w-prose space-y-1 text-note text-text-2">
    {#each notes as note, index (index)}
      <li>{textOf(note)}</li>
    {/each}
  </ul>
{/if}
{#if versions.length > 0}
  <p id="versions" class="mt-2 text-note text-text-2">{t.versions}</p>
  <ul aria-labelledby="versions" class="tabular-nums">
    {#each versions as version, index (index)}
      {const from = $derived(`version-${String(index)}`)}
      <li class="flex min-h-row items-center justify-between gap-2">
        {originOf(version)}
        <CheckButton
          {label}
          figure={version}
          style={words.format.exactStyle(version)}
          marked={false}
          data-step={from}
          oncheck={() => {
            onenter(version, from);
          }}
        />
      </li>
    {/each}
  </ul>
{/if}
