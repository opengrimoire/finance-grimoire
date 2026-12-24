<script lang="ts">
  import {
    type About as AboutApp,
    type Backend,
    type Language,
    LANGUAGES,
    type Theme,
    THEMES,
  } from "$lib/backend";
  import Button from "$lib/parts/Button.svelte";
  import Notice from "$lib/parts/Notice.svelte";
  import Segmented from "$lib/parts/Segmented.svelte";
  import { words } from "$lib/texts/index.svelte";
  import type { Companies } from "$lib/data/companies.svelte";
  import About from "./About.svelte";
  import StorageList from "./StorageList.svelte";
  import { preferences } from "./preferences.svelte";

  interface Props {
    backend: Backend;
    companies: Companies;
    onkeys: () => void;
  }

  const { backend, companies, onkeys }: Props = $props();

  let about = $state.raw<AboutApp>();

  const t = $derived(words.t.settings);

  async function ask(): Promise<void> {
    try {
      about = await backend.about();
    } catch (error) {
      console.error(error);
    }
  }

  void ask();
</script>

<div class="h-full overflow-auto px-6 py-4">
  <h1 class="text-title font-semibold">{words.t.areas.settings}</h1>
  <dl class="mt-6 grid max-w-2xl items-center gap-x-8 gap-y-2 sm:grid-cols-[8rem_1fr] sm:gap-y-6">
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
    {#if about}
      <dt class="self-start text-text-2">{t.source}</dt>
      <dd class="space-y-1 max-sm:mb-4">
        {#if about.source}
          <p class="break-all">{about.source.address}</p>
          <p>{t.contacts(about.source.hosts)}</p>
        {:else}
          <p>{t.noSource}</p>
        {/if}
      </dd>
    {/if}
    <dt class="text-text-2">{t.keyboard}</dt>
    <dd class="max-sm:mb-4"><Button onclick={onkeys}>{t.showKeys}</Button></dd>
    <dt class="self-start text-text-2">{t.about}</dt>
    <dd><About {about} /></dd>
  </dl>
  {#if !preferences.kept}
    <div class="mt-8"><Notice>{t.notKept}</Notice></div>
  {/if}
</div>
