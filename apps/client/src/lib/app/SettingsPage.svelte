<script lang="ts">
  import { type Language, LANGUAGES, type Theme, THEMES } from "$lib/backend";
  import Button from "$lib/parts/Button.svelte";
  import Notice from "$lib/parts/Notice.svelte";
  import Segmented from "$lib/parts/Segmented.svelte";
  import { words } from "$lib/texts/index.svelte";
  import type { Companies } from "$lib/data/companies.svelte";
  import StorageList from "./StorageList.svelte";
  import { preferences } from "./preferences.svelte";

  interface Props {
    companies: Companies;
    onkeys: () => void;
  }

  const { companies, onkeys }: Props = $props();

  const t = $derived(words.t.settings);
</script>

<div class="h-full overflow-auto px-6 py-4">
  <h1 class="text-title font-semibold">{words.t.areas.settings}</h1>
  <dl class="mt-6 grid max-w-prose items-center gap-x-8 gap-y-2 sm:grid-cols-[8rem_1fr] sm:gap-y-6">
    <dt class="text-text-2">{t.theme}</dt>
    <dd class="max-sm:mb-4">
      <Segmented
        label={t.theme}
        options={THEMES.map((value) => ({ value, label: t.themes[value] }))}
        value={preferences.theme}
        onselect={(theme: Theme) => void preferences.chooseTheme(theme)}
      />
    </dd>
    <dt class="text-text-2">{t.language}</dt>
    <dd class="max-sm:mb-4">
      <Segmented
        label={t.language}
        options={LANGUAGES.map((value) => ({ value, label: t.languages[value] }))}
        value={words.language}
        onselect={(language: Language) => void preferences.chooseLanguage(language)}
      />
    </dd>
    <dt class="self-start pt-1.5 text-text-2">{t.storage}</dt>
    <dd class="max-sm:mb-4"><StorageList {companies} /></dd>
    <dt class="text-text-2">{t.keyboard}</dt>
    <dd><Button onclick={onkeys}>{t.showKeys}</Button></dd>
  </dl>
  {#if !preferences.kept}
    <div class="mt-8"><Notice>{t.notKept}</Notice></div>
  {/if}
</div>
