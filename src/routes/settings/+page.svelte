<script lang="ts">
  import { onMount } from "svelte";
  import { open } from "@tauri-apps/plugin-dialog";
  import { FolderOpen, LoaderCircle, Save, ShieldCheck } from "lucide-svelte";
  import { errorText, getSettings, updateSettings } from "$lib/api/commands";
  import type { AppSettings } from "$lib/api/contracts";
  import Notice from "$lib/components/Notice.svelte";
  import PageHeader from "$lib/components/PageHeader.svelte";

  let settings: AppSettings | null = null;
  let loading = true;
  let saving = false;
  let message = "";
  let error = "";

  onMount(load);

  async function load() {
    loading = true;
    error = "";
    try {
      settings = await getSettings();
    } catch (caught) {
      error = errorText(caught, "Could not load settings.");
    } finally {
      loading = false;
    }
  }

  async function chooseOutput() {
    const selected = await open({ directory: true, multiple: false, title: "Choose output folder" });
    if (settings && selected && !Array.isArray(selected)) {
      settings = { ...settings, outputDirectory: selected };
    }
  }

  async function chooseTemp() {
    const selected = await open({ directory: true, multiple: false, title: "Choose temporary folder" });
    if (settings && selected && !Array.isArray(selected)) {
      settings = { ...settings, tempDirectory: selected };
    }
  }

  async function save() {
    if (!settings) return;
    saving = true;
    message = "";
    error = "";
    try {
      settings = await updateSettings(settings);
      message = "Settings saved.";
    } catch (caught) {
      error = errorText(caught, "Could not save settings.");
    } finally {
      saving = false;
    }
  }
</script>

<section class="mx-auto max-w-5xl px-8 py-10">
  <PageHeader
    eyebrow="Settings"
    title="Local processing settings"
    subtitle="Configure output storage and conservative processing limits."
  />

  <Notice kind="error" message={error} />
  <Notice kind="success" message={message} />

  {#if loading}
    <div class="card mt-8 flex items-center gap-3 rounded-3xl p-8 text-app-subtle">
      <LoaderCircle class="animate-spin" size={20} />Loading settings...
    </div>
  {:else if settings}
    <div class="card mt-8 rounded-3xl p-6">
      <h2 class="m-0 text-xl font-bold">Storage</h2>

      <div class="mt-5 space-y-5">
        <label class="block">
          <span class="mb-2 block text-sm font-bold">Output directory</span>
          <div class="flex gap-3">
            <input class="field min-w-0 flex-1" bind:value={settings.outputDirectory} />
            <button type="button" class="btn-ghost" on:click={chooseOutput}>
              <FolderOpen size={16} />Browse
            </button>
          </div>
        </label>

        <label class="block">
          <span class="mb-2 block text-sm font-bold">Temporary directory</span>
          <div class="flex gap-3">
            <input class="field min-w-0 flex-1" bind:value={settings.tempDirectory} />
            <button type="button" class="btn-ghost" on:click={chooseTemp}>
              <FolderOpen size={16} />Browse
            </button>
          </div>
        </label>
      </div>
    </div>

    <div class="card mt-6 rounded-3xl p-6">
      <div class="flex items-center gap-3">
        <ShieldCheck class="text-app-success" size={22} />
        <h2 class="m-0 text-xl font-bold">CPU-Safe processing</h2>
      </div>

      <label class="mt-5 flex cursor-pointer items-start gap-3 rounded-2xl border border-app-border bg-app-bg/70 p-4">
        <input type="checkbox" class="mt-1 h-4 w-4 accent-app-primary" bind:checked={settings.cpuSafeMode} />
        <span>
          <span class="block font-bold">Enable CPU-Safe mode</span>
          <span class="mt-1 block text-sm leading-6 text-app-subtle">
            Recommended for 8GB RAM and integrated graphics. Heavy FFmpeg, separation and packaging jobs
            run conservatively.
          </span>
        </span>
      </label>

      <div class="mt-5 grid gap-4 md:grid-cols-3">
        <label>
          <span class="mb-2 block text-sm font-bold">Downloads</span>
          <input class="field" type="number" min="1" max="3" bind:value={settings.maxDownloads} />
        </label>
        <label>
          <span class="mb-2 block text-sm font-bold">FFmpeg jobs</span>
          <input class="field" type="number" min="1" max="2" bind:value={settings.maxMediaJobs} />
        </label>
        <label>
          <span class="mb-2 block text-sm font-bold">Separation jobs</span>
          <input class="field" type="number" min="1" max="1" bind:value={settings.maxSeparationJobs} />
        </label>
      </div>

      <label class="mt-5 flex items-start gap-3 rounded-2xl bg-app-bg/70 p-4">
        <input
          type="checkbox"
          class="mt-1 h-4 w-4 accent-app-primary"
          bind:checked={settings.showRightsConfirmationEveryTime}
        />
        <span class="text-sm leading-6">
          Require rights confirmation for every public URL workflow.
        </span>
      </label>
    </div>

    <button type="button" class="btn-primary mt-6 px-5 py-3" disabled={saving} on:click={save}>
      {#if saving}<LoaderCircle class="animate-spin" size={17} />{:else}<Save size={17} />{/if}
      {saving ? "Saving..." : "Save settings"}
    </button>
  {/if}
</section>
