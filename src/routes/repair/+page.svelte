<script lang="ts">
  import { onMount } from "svelte";
  import { open } from "@tauri-apps/plugin-dialog";
  import { Download, FileArchive, HardDrive, RefreshCw, Trash2, Wrench } from "lucide-svelte";
  import {
    clearExpiredTemp,
    errorText,
    exportDiagnosticZip,
    getRepairHealth,
    repairArtifactFromFile
  } from "$lib/api/commands";
  import type { RepairHealth, RepairItemHealth } from "$lib/api/contracts";
  import { formatBytes } from "$lib/format";
  import Notice from "$lib/components/Notice.svelte";
  import PageHeader from "$lib/components/PageHeader.svelte";
  import StatusChip from "$lib/components/StatusChip.svelte";

  let health: RepairHealth | null = null;
  let loading = true;
  let activeAction = "";
  let message = "";
  let error = "";

  async function refresh() {
    loading = true;
    try {
      health = await getRepairHealth();
      error = "";
    } catch (caught) {
      error = errorText(caught, "Repair health check failed.");
    } finally {
      loading = false;
    }
  }

  onMount(refresh);
  async function installTool(item: RepairItemHealth) {
    const selected = await open({
      multiple: false,
      directory: false,
      title: `Select ${item.displayName}`,
      filters: item.id.includes("model")
        ? [{ name: "ONNX model", extensions: ["onnx"] }]
        : [{ name: "Windows executable", extensions: ["exe"] }]
    });
    if (!selected || Array.isArray(selected)) return;
    activeAction = item.id;
    message = "";
    error = "";
    try {
      const result = await repairArtifactFromFile(item.id, selected);
      message = `${item.displayName} installed at ${result.destination}.`;
      await refresh();
    } catch (caught) {
      error = errorText(caught, "Install failed.");
    } finally {
      activeAction = "";
    }
  }

  async function cleanup() {
    activeAction = "cleanup";
    message = "";
    error = "";
    try {
      const result = await clearExpiredTemp();
      message = `Removed ${result.removedFiles} files and freed ${formatBytes(result.freedBytes)}.`;
      await refresh();
    } catch (caught) {
      error = errorText(caught, "Cleanup failed.");
    } finally {
      activeAction = "";
    }
  }

  async function exportDiagnostics() {
    const directory = await open({
      directory: true,
      multiple: false,
      title: "Choose diagnostic ZIP destination"
    });
    if (!directory || Array.isArray(directory)) return;
    activeAction = "diagnostics";
    message = "";
    error = "";
    try {
      const result = await exportDiagnosticZip(directory);
      message = `Diagnostic ZIP created: ${result.path}`;
    } catch (caught) {
      error = errorText(caught, "Diagnostic export failed.");
    } finally {
      activeAction = "";
    }
  }
</script>

<section class="mx-auto max-w-6xl px-8 py-10">
  <PageHeader
    eyebrow="Repair Center"
    title="Health, repair, and diagnostics"
    subtitle="Verify sidecars, inspect vocal models, clear stale temp files, and export diagnostics."
  >
    <button type="button" class="btn-ghost" on:click={refresh} disabled={loading}>
      <RefreshCw size={16} class={loading ? "animate-spin" : ""} />Check again
    </button>
  </PageHeader>

  <Notice kind="success" message={message} />
  <Notice kind="error" message={error} />

  {#if loading}
    <div class="mt-8 space-y-4">
      <div class="skeleton h-28 rounded-3xl"></div>
      <div class="skeleton h-72 rounded-3xl"></div>
    </div>
  {:else if health}
    <div class="mt-6 grid gap-4 md:grid-cols-4">
      <div class="card rounded-2xl p-5">
        <div class="text-xs text-app-muted">Database</div>
        <div class="mt-1 font-bold">{health.databaseOk ? "Healthy" : "Needs repair"}</div>
      </div>
      <div class="card rounded-2xl p-5">
        <div class="text-xs text-app-muted">Output folder</div>
        <div class="mt-1 font-bold">{health.outputDirectoryOk ? "Writable" : "Not writable"}</div>
      </div>
      <div class="card rounded-2xl p-5">
        <div class="text-xs text-app-muted">Free RAM</div>
        <div class="mt-1 font-bold">{formatBytes(health.freeRamBytes)}</div>
      </div>
      <div class="card rounded-2xl p-5">
        <div class="text-xs text-app-muted">Expired temp</div>
        <div class="mt-1 font-bold">{formatBytes(health.expiredTempBytes)}</div>
      </div>
    </div>

    <div class="card mt-6 rounded-3xl p-6">
      <div class="mb-5 flex items-center gap-3">
        <Wrench class="text-app-primary" size={22} />
        <h2 class="m-0 text-xl font-bold">Managed media tools</h2>
        <span class="chip bg-app-raised text-app-muted">
          manifest {health.releaseManifestPinned ? "pinned" : "dev"}
        </span>
      </div>

      <div class="space-y-3">
        {#each health.tools as item}
          <div class="flex items-center justify-between gap-5 rounded-2xl border border-app-border bg-app-bg/70 p-4">
            <div class="min-w-0">
              <div class="flex items-center gap-2">
                <div class="font-bold">{item.displayName}</div>
                <StatusChip status={item.status} />
              </div>
              <p class="m-0 mt-1 text-sm text-app-subtle">{item.message}</p>
              <p class="m-0 mt-1 truncate text-xs text-app-muted">{item.path}</p>
            </div>
            <button
              type="button"
              class="btn-ghost shrink-0 px-3 py-2 text-xs"
              on:click={() => installTool(item)}
              disabled={activeAction === item.id}
            >
              <Download size={14} />Install file
            </button>
          </div>
        {/each}
      </div>
    </div>

    <div class="card mt-6 rounded-3xl p-6">
      <div class="mb-5 flex items-center gap-3">
        <HardDrive class="text-app-success" size={22} />
        <h2 class="m-0 text-xl font-bold">Vocal models</h2>
      </div>

      <div class="grid gap-3 md:grid-cols-3">
        {#each health.models as item}
          <div class="rounded-2xl border border-app-border bg-app-bg/70 p-4">
            <div class="flex items-start justify-between gap-2">
              <span class="font-bold">{item.displayName}</span>
              <StatusChip status={item.status} />
            </div>
            <p class="mb-0 mt-2 text-sm text-app-subtle">{item.message}</p>
            <button
              type="button"
              class="btn-ghost mt-4 w-full px-3 py-2 text-xs"
              on:click={() => installTool(item)}
              disabled={activeAction === item.id}
            >
              <Download size={14} />Install model
            </button>
          </div>
        {/each}
      </div>
    </div>

    <div class="mt-6 grid gap-4 md:grid-cols-2">
      <div class="card rounded-3xl p-6">
        <Trash2 class="mb-4 text-app-warning" size={24} />
        <h2 class="m-0 text-xl font-bold">Temporary-file cleanup</h2>
        <p class="mt-2 text-sm text-app-subtle">
          Expired temp: {formatBytes(health.expiredTempBytes)}<br />
          Partial downloads: {formatBytes(health.partialDownloadBytes)}
        </p>
        <button type="button" class="btn-primary mt-3" on:click={cleanup} disabled={activeAction === "cleanup"}>
          <Trash2 size={16} />Clear expired files
        </button>
      </div>

      <div class="card rounded-3xl p-6">
        <FileArchive class="mb-4 text-app-primary" size={24} />
        <h2 class="m-0 text-xl font-bold">Diagnostic ZIP</h2>
        <p class="mt-2 text-sm text-app-subtle">
          Export database health, recent logs, and manifest state. No media files are included.
        </p>
        <button
          type="button"
          class="btn-primary mt-3"
          on:click={exportDiagnostics}
          disabled={activeAction === "diagnostics"}
        >
          <FileArchive size={16} />Export diagnostics
        </button>
      </div>
    </div>
  {/if}
</section>
