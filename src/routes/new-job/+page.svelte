<script lang="ts">
  import { onMount } from "svelte";
  import { open } from "@tauri-apps/plugin-dialog";
  import { Download, FileAudio, FolderOpen, Link, LoaderCircle, Scissors, ShieldCheck } from "lucide-svelte";
  import { createWorkflow, errorText, getRightsPolicy, inspectSource } from "$lib/api/commands";
  import type {
    AudioFormat,
    RightsPolicy,
    SeparationMode,
    SourcePreview,
    WorkflowType
  } from "$lib/api/contracts";
  import { formatBytes, formatDuration } from "$lib/format";
  import Notice from "$lib/components/Notice.svelte";
  import PageHeader from "$lib/components/PageHeader.svelte";
  import StatusChip from "$lib/components/StatusChip.svelte";

  let policy: RightsPolicy | null = null;
  let preview: SourcePreview | null = null;
  let inspecting = false;
  let creating = false;
  let errorMessage = "";
  let acceptedMessage = "";
  let audioFormat: AudioFormat = "wav";
  let separationMode: SeparationMode = "safe";
  let url = "";
  let rightsConfirmed = false;

  onMount(async () => {
    try {
      policy = await getRightsPolicy();
    } catch {
      errorMessage = "Could not load the rights policy.";
    }
  });

  function reset() {
    errorMessage = "";
    acceptedMessage = "";
    preview = null;
    rightsConfirmed = false;
  }

  async function chooseLocalFile() {
    reset();
    const selected = await open({
      multiple: false,
      directory: false,
      title: "Choose local media",
      filters: [
        { name: "Media", extensions: ["mp4", "mov", "mkv", "webm", "m4v", "mp3", "wav", "m4a", "aac", "flac", "ogg", "opus"] }
      ]
    });
    if (!selected || Array.isArray(selected)) return;
    inspecting = true;
    try {
      preview = await inspectSource({ kind: "local_file", path: selected });
      rightsConfirmed = true;
    } catch (caught) {
      errorMessage = errorText(caught, "Could not inspect the file.");
    } finally {
      inspecting = false;
    }
  }

  async function inspectUrl() {
    reset();
    inspecting = true;
    try {
      preview = await inspectSource({ kind: "url", url: url.trim() });
    } catch (caught) {
      errorMessage = errorText(caught, "Could not inspect the URL.");
    } finally {
      inspecting = false;
    }
  }

  async function start(workflowType: WorkflowType) {
    if (!preview) return;
    creating = true;
    errorMessage = "";
    acceptedMessage = "";
    try {
      const accepted = await createWorkflow({
        sourceId: preview.sourceId,
        workflowType,
        rightsConfirmed,
        options: {
          audioFormat,
          separationMode,
          outputDirectory: null,
          trimStartMs: null,
          trimEndMs: null,
          keepTemporaryWav: false
        }
      });
      acceptedMessage = `Queued ${accepted.initialJobIds.length} job${
        accepted.initialJobIds.length === 1 ? "" : "s"
      }.`;
    } catch (caught) {
      errorMessage = errorText(caught, "The workflow could not be created.");
    } finally {
      creating = false;
    }
  }

  $: isPublicUrl = preview?.kind === "url" && preview.accessStatus === "public";
  $: isBlocked = preview?.kind === "url" && preview.accessStatus !== "public";
  $: canDownload = isPublicUrl && rightsConfirmed && !creating;
  $: isLocal = preview?.kind === "local_file";
</script>

<section class="mx-auto max-w-5xl px-8 py-10">
  <PageHeader
    eyebrow="New Job"
    title="Create a media workflow"
    subtitle="Public URL and local-file workflows. Every URL job needs a rights confirmation."
  />

  <div class="mt-8 grid gap-5 lg:grid-cols-2">
    <div class="card rounded-3xl p-6">
      <div class="mb-4 flex items-center gap-3">
        <Link class="text-app-primary" size={22} />
        <h2 class="m-0 text-xl font-bold">Public URL</h2>
      </div>
      <input
        class="field"
        placeholder="Paste a public YouTube, Instagram or Facebook link"
        bind:value={url}
        on:keydown={(e) => e.key === "Enter" && url.trim() && inspectUrl()}
      />
      <button
        type="button"
        class="btn-primary mt-3 w-full py-3"
        on:click={inspectUrl}
        disabled={inspecting || !url.trim()}
      >
        {#if inspecting}
          <LoaderCircle class="animate-spin" size={17} />Checking
        {:else}
          <Download size={17} />Check public source
        {/if}
      </button>
      <p class="mb-0 mt-3 text-xs leading-5 text-app-muted">
        Playlists, channels and anything needing login, payment or DRM are refused.
      </p>
    </div>

    <div class="card rounded-3xl p-6">
      <div class="mb-4 flex items-center gap-3">
        <FolderOpen class="text-app-primary" size={22} />
        <h2 class="m-0 text-xl font-bold">Local media</h2>
      </div>
      <p class="text-sm leading-6 text-app-subtle">
        Pick a video or audio file you already have. ClipForge inspects it and queues processing jobs.
      </p>
      <button
        type="button"
        class="btn-ghost mt-5 w-full py-3.5"
        on:click={chooseLocalFile}
        disabled={inspecting}
      >
        <FolderOpen size={18} />Choose local file
      </button>
    </div>
  </div>

  <Notice kind="error" message={errorMessage} />
  {#if acceptedMessage}
    <Notice kind="success" message={acceptedMessage}>
      {acceptedMessage}
      <a class="ml-2 underline" href="/queue">View queue</a>
    </Notice>
  {/if}

  {#if preview}
    <div class="card mt-6 rounded-3xl p-6">
      <div class="flex items-start justify-between gap-4">
        <div class="min-w-0">
          <h2 class="m-0 truncate text-2xl font-bold">{preview.title}</h2>
          <p class="mt-1 truncate text-sm text-app-subtle">
            {preview.localPath ?? preview.canonicalUrl}
          </p>
        </div>
        <StatusChip status={preview.accessStatus} />
      </div>

      <div class="mt-4 flex flex-wrap gap-2 text-xs text-app-subtle">
        <span class="chip bg-app-raised">{preview.platform}</span>
        <span class="chip bg-app-raised">{formatDuration(preview.durationMs)}</span>
        {#if preview.media.sizeBytes > 0}
          <span class="chip bg-app-raised">{formatBytes(preview.media.sizeBytes)}</span>
        {/if}
        {#if preview.media.hasVideo}<span class="chip bg-app-raised">video</span>{/if}
        {#if preview.media.hasAudio}<span class="chip bg-app-raised">audio</span>{/if}
        {#if preview.duplicateSourceId}
          <span class="chip bg-app-warning/15 text-app-warning">already in library</span>
        {/if}
      </div>

      {#if isBlocked}
        <Notice kind="error" message={preview.blockedReason ?? "Blocked."} />
      {/if}

      {#if isPublicUrl}
        <label class="mt-6 flex gap-3 rounded-2xl border border-app-border bg-app-bg/60 p-4 text-sm leading-6">
          <input type="checkbox" class="mt-1 h-4 w-4 accent-app-primary" bind:checked={rightsConfirmed} />
          <span>
            I own this content, have permission, or the platform and content owner allow me to
            download and process it.
          </span>
        </label>

        <div class="mt-4 flex flex-wrap items-center gap-3">
          <select class="field w-auto" bind:value={audioFormat}>
            <option value="wav">WAV</option>
            <option value="mp3">MP3</option>
            <option value="m4a">M4A</option>
          </select>
          <select class="field w-auto" bind:value={separationMode}>
            <option value="safe">Safe split</option>
            <option value="balanced">Balanced split</option>
            <option value="hq_slow">HQ slow split</option>
          </select>
          <button type="button" class="btn-primary" on:click={() => start("download_video")} disabled={!canDownload}>
            <Download size={16} />Download
          </button>
          <button type="button" class="btn-ghost" on:click={() => start("download_and_extract")} disabled={!canDownload}>
            <FileAudio size={16} />Download + extract
          </button>
          <button type="button" class="btn-ghost" on:click={() => start("download_and_split")} disabled={!canDownload}>
            <Scissors size={16} />Download + split
          </button>
        </div>
      {/if}

      {#if isLocal}
        <div class="mt-5 flex flex-wrap items-center gap-3">
          <select class="field w-auto" bind:value={audioFormat}>
            <option value="wav">WAV</option>
            <option value="mp3">MP3</option>
            <option value="m4a">M4A</option>
          </select>
          <button type="button" class="btn-primary" on:click={() => start("extract_audio")} disabled={creating}>
            <FileAudio size={16} />Extract audio
          </button>
          <a href="/tools" class="btn-ghost">More tools</a>
        </div>
      {/if}
    </div>
  {/if}

  <div class="card mt-6 rounded-3xl p-6">
    <div class="mb-4 flex items-center gap-3">
      <ShieldCheck class="text-app-success" size={22} />
      <h2 class="m-0 text-xl font-bold">Rights policy</h2>
      {#if policy}<span class="chip bg-app-raised text-app-muted">v{policy.version}</span>{/if}
    </div>
    {#if policy}
      <p class="text-sm leading-6 text-app-subtle">{policy.summary}</p>
      <div class="mt-3 grid gap-2 md:grid-cols-2">
        {#each policy.hardLimits as limit}
          <div class="rounded-xl bg-app-bg/70 px-4 py-3 text-sm text-app-subtle">{limit}</div>
        {/each}
      </div>
    {/if}
  </div>
</section>
