<script lang="ts">
  import { open } from "@tauri-apps/plugin-dialog";
  import { Box, FileAudio, LoaderCircle, Scissors, Upload, Waves } from "lucide-svelte";
  import { createWorkflow, errorText, inspectSource } from "$lib/api/commands";
  import type { AudioFormat, SeparationMode, SourcePreview, WorkflowType } from "$lib/api/contracts";
  import { formatBytes, formatDuration } from "$lib/format";
  import Notice from "$lib/components/Notice.svelte";
  import PageHeader from "$lib/components/PageHeader.svelte";

  let preview: SourcePreview | null = null;
  let loading = false;
  let running = false;
  let error = "";
  let success = "";
  let audioFormat: AudioFormat = "wav";
  let separationMode: SeparationMode = "safe";
  let trimStart = 0;
  let trimEnd = 15;

  async function chooseFile() {
    error = "";
    success = "";
    preview = null;
    const selected = await open({ multiple: false, directory: false, title: "Choose creator media" });
    if (!selected || Array.isArray(selected)) return;
    loading = true;
    try {
      preview = await inspectSource({ kind: "local_file", path: selected });
      if (preview.durationMs) trimEnd = Math.min(15, Math.floor(preview.durationMs / 1000));
    } catch (caught) {
      error = errorText(caught, "Could not inspect media.");
    } finally {
      loading = false;
    }
  }

  async function start(workflowType: WorkflowType) {
    if (!preview) return;
    running = true;
    error = "";
    success = "";
    try {
      const accepted = await createWorkflow({
        sourceId: preview.sourceId,
        workflowType,
        rightsConfirmed: true,
        options: {
          outputDirectory: null,
          audioFormat,
          separationMode,
          trimStartMs: workflowType === "trim_export" ? Math.round(Number(trimStart) * 1000) : null,
          trimEndMs: workflowType === "trim_export" ? Math.round(Number(trimEnd) * 1000) : null,
          keepTemporaryWav: false
        }
      });
      success = `Workflow queued with ${accepted.initialJobIds.length} job${
        accepted.initialJobIds.length === 1 ? "" : "s"
      }.`;
    } catch (caught) {
      error = errorText(caught, "The workflow could not be created.");
    } finally {
      running = false;
    }
  }

  $: ready = !!preview && !running;
</script>

<section class="mx-auto max-w-6xl px-8 py-10">
  <PageHeader
    eyebrow="Tools"
    title="Creator tools"
    subtitle="Extract audio, trim media, split stems, or collect everything into a Creator Pack."
  />

  <div class="card mt-8 rounded-3xl p-6">
    <div class="flex flex-wrap items-center gap-4">
      <button type="button" class="btn-primary px-5 py-3" on:click={chooseFile} disabled={loading}>
        {#if loading}
          <LoaderCircle class="animate-spin" size={17} />Inspecting
        {:else}
          <Upload size={17} />Choose local media
        {/if}
      </button>
      {#if preview}
        <div class="min-w-0 flex-1 rounded-2xl border border-app-border bg-app-bg/70 px-4 py-3">
          <div class="truncate font-bold">{preview.title}</div>
          <div class="mt-0.5 truncate text-xs text-app-subtle">
            {preview.localPath} · {formatDuration(preview.durationMs)} · {formatBytes(preview.media.sizeBytes)}
          </div>
        </div>
      {:else}
        <p class="m-0 text-sm text-app-subtle">Pick a file once, then run any tool below on it.</p>
      {/if}
    </div>
    <Notice kind="error" message={error} />
    {#if success}
      <Notice kind="success" message={success}>
        {success} <a class="ml-2 underline" href="/queue">View queue</a>
      </Notice>
    {/if}
  </div>

  <div class="mt-6 grid gap-4 lg:grid-cols-4">
    <div class="card rounded-2xl p-6">
      <FileAudio class="mb-4 text-app-primary" size={24} />
      <h2 class="m-0 text-xl font-bold">Audio Extractor</h2>
      <p class="mt-2 text-sm text-app-subtle">WAV, MP3 or M4A at 48 kHz.</p>
      <select class="field mt-4" bind:value={audioFormat}>
        <option value="wav">WAV (lossless)</option>
        <option value="mp3">MP3 192k</option>
        <option value="m4a">M4A 192k</option>
      </select>
      <button type="button" class="btn-primary mt-3 w-full" disabled={!ready} on:click={() => start("extract_audio")}>
        Extract audio
      </button>
    </div>

    <div class="card rounded-2xl p-6">
      <Scissors class="mb-4 text-app-warning" size={24} />
      <h2 class="m-0 text-xl font-bold">Trim Tool</h2>
      <p class="mt-2 text-sm text-app-subtle">Render only the useful segment (seconds).</p>
      <div class="mt-4 grid grid-cols-2 gap-3">
        <label class="text-xs text-app-muted">Start<input class="field mt-1" type="number" min="0" step="0.1" bind:value={trimStart} /></label>
        <label class="text-xs text-app-muted">End<input class="field mt-1" type="number" min="0" step="0.1" bind:value={trimEnd} /></label>
      </div>
      <button type="button" class="btn-primary mt-3 w-full" disabled={!ready || trimEnd <= trimStart} on:click={() => start("trim_export")}>
        Export segment
      </button>
    </div>

    <div class="card rounded-2xl p-6">
      <Waves class="mb-4 text-app-success" size={24} />
      <h2 class="m-0 text-xl font-bold">Vocal Splitter</h2>
      <p class="mt-2 text-sm text-app-subtle">Vocals and instrumental, CPU only.</p>
      <select class="field mt-4" bind:value={separationMode}>
        <option value="safe">Safe (8GB friendly)</option>
        <option value="balanced">Balanced</option>
        <option value="hq_slow">HQ slow</option>
      </select>
      <button type="button" class="btn-primary mt-3 w-full" disabled={!ready} on:click={() => start("split_vocals")}>
        Split vocals
      </button>
    </div>

    <div class="card rounded-2xl p-6">
      <Box class="mb-4 text-app-success" size={24} />
      <h2 class="m-0 text-xl font-bold">Creator Pack</h2>
      <p class="mt-2 text-sm text-app-subtle">
        original_video, audio.wav, vocals.wav, instrumental.wav, metadata.json, notes.txt.
      </p>
      <button type="button" class="btn-primary mt-3 w-full" disabled={!ready} on:click={() => start("creator_pack")}>
        Create pack
      </button>
    </div>
  </div>
</section>
