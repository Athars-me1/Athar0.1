<script lang="ts">
  import { onMount } from "svelte";
  import {
    AlertTriangle,
    CheckCircle2,
    Clock,
    Cpu,
    FileStack,
    HardDrive,
    Plus,
    RefreshCw
  } from "lucide-svelte";
  import { getDashboardSummary } from "$lib/api/commands";
  import { onJobFinished, onJobProgress } from "$lib/api/events";
  import type { DashboardSummary } from "$lib/api/contracts";
  import { basename, formatBytes, humanise, relativeTime } from "$lib/format";
  import StatusChip from "$lib/components/StatusChip.svelte";
  import Notice from "$lib/components/Notice.svelte";
  import PageHeader from "$lib/components/PageHeader.svelte";
  import EmptyState from "$lib/components/EmptyState.svelte";

  let summary: DashboardSummary | null = null;
  let loading = true;
  let error = "";

  async function refresh() {
    error = "";
    try {
      summary = await getDashboardSummary();
    } catch {
      error = "Could not load dashboard activity.";
    } finally {
      loading = false;
    }
  }

  onMount(() => {
    void refresh();
    const cleanups: Array<() => void> = [];
    onJobProgress((event) => {
      if (!summary) return;
      summary = {
        ...summary,
        recentJobs: summary.recentJobs.map((job) =>
          job.id === event.jobId
            ? { ...job, status: event.status, progress: event.progress, stageText: event.stage }
            : job
        )
      };
    }).then((fn) => cleanups.push(fn));
    onJobFinished(() => void refresh()).then((fn) => cleanups.push(fn));
    return () => cleanups.forEach((fn) => fn());
  });

  $: stats = summary
    ? [
        { icon: FileStack, tone: "text-app-primary", value: summary.totalAssets, label: "Creator assets" },
        {
          icon: Clock,
          tone: "text-app-warning",
          value: summary.queuedJobs + summary.runningJobs,
          label: "Active and queued"
        },
        { icon: CheckCircle2, tone: "text-app-success", value: summary.completedJobs, label: "Completed jobs" },
        {
          icon: HardDrive,
          tone: "text-app-primary",
          value: formatBytes(summary.totalAssetBytes),
          label: "Tracked output size"
        }
      ]
    : [];
</script>

<section class="mx-auto max-w-7xl px-8 py-10">
  <PageHeader
    eyebrow="Dashboard"
    title="Creator workspace"
    subtitle="Download allowed public media, process local files, and manage creator assets."
  >
    <button type="button" class="btn-ghost" on:click={refresh} disabled={loading}>
      <RefreshCw size={16} class={loading ? "animate-spin" : ""} />
      Refresh
    </button>
    <a href="/new-job" class="btn-primary"><Plus size={17} />New job</a>
  </PageHeader>

  <Notice kind="error" message={error} />

  {#if loading}
    <div class="mt-8 grid gap-4 md:grid-cols-2 xl:grid-cols-4">
      {#each Array(4) as _}
        <div class="skeleton h-36 rounded-3xl"></div>
      {/each}
    </div>
  {:else if summary}
    <div class="mt-8 grid gap-4 md:grid-cols-2 xl:grid-cols-4">
      {#each stats as stat}
        <div class="card rounded-3xl p-6">
          <svelte:component this={stat.icon} class={stat.tone} size={24} />
          <div class="mt-5 text-3xl font-bold tabular-nums">{stat.value}</div>
          <div class="mt-1 text-sm text-app-subtle">{stat.label}</div>
        </div>
      {/each}
    </div>

    <div
      class={`mt-6 flex items-center gap-4 rounded-3xl border p-5 ${
        summary.cpuSafeMode
          ? "border-app-success/30 bg-app-success/10"
          : "border-app-warning/30 bg-app-warning/10"
      }`}
    >
      <Cpu class={summary.cpuSafeMode ? "text-app-success" : "text-app-warning"} size={24} />
      <div>
        <div class="font-bold">
          CPU-Safe mode is {summary.cpuSafeMode ? "enabled" : "disabled"}
        </div>
        <div class="mt-1 text-sm text-app-subtle">
          {summary.cpuSafeMode
            ? "FFmpeg, separation, and packaging run conservatively for an 8GB laptop."
            : "Heavy workflows may use more CPU and memory."}
        </div>
      </div>
    </div>

    <div class="mt-6 grid gap-5 xl:grid-cols-2">
      <div class="card rounded-3xl p-6">
        <div class="mb-5 flex items-center justify-between">
          <h2 class="m-0 text-xl font-bold">Recent jobs</h2>
          <a href="/queue" class="text-sm font-bold text-app-primary hover:text-app-primaryHover">
            View queue
          </a>
        </div>
        {#if summary.recentJobs.length === 0}
          <EmptyState title="No jobs yet" hint="Start with a local file or a public URL.">
            <a href="/new-job" class="btn-primary">Create a job</a>
          </EmptyState>
        {:else}
          <div class="space-y-3">
            {#each summary.recentJobs as job (job.id)}
              <div class="rounded-2xl bg-app-bg/70 p-4">
                <div class="flex items-center justify-between gap-4">
                  <div class="min-w-0">
                    <div class="truncate font-bold">{humanise(job.jobType)}</div>
                    <div class="mt-1 truncate text-xs text-app-muted">
                      {job.sourceTitle ?? "Untitled"} · {job.stageText ?? "Waiting"} ·
                      {relativeTime(job.createdAt)}
                    </div>
                  </div>
                  <StatusChip status={job.status} />
                </div>
                <div class="mt-3 h-1.5 overflow-hidden rounded-full bg-app-raised">
                  <div
                    class="h-full rounded-full bg-app-primary transition-all"
                    style={`width:${Math.max(0, Math.min(100, job.progress))}%`}
                  ></div>
                </div>
              </div>
            {/each}
          </div>
        {/if}
      </div>

      <div class="card rounded-3xl p-6">
        <div class="mb-5 flex items-center justify-between">
          <h2 class="m-0 text-xl font-bold">Recent assets</h2>
          <a href="/library" class="text-sm font-bold text-app-primary hover:text-app-primaryHover">
            Open library
          </a>
        </div>
        {#if summary.recentAssets.length === 0}
          <EmptyState title="No generated assets yet" hint="Outputs appear here as jobs finish." />
        {:else}
          <div class="space-y-3">
            {#each summary.recentAssets as asset (asset.id)}
              <div class="flex items-center justify-between gap-4 rounded-2xl bg-app-bg/70 p-4">
                <div class="min-w-0">
                  <div class="truncate font-bold">{basename(asset.path)}</div>
                  <div class="mt-1 text-xs text-app-muted">
                    {humanise(asset.assetType)} · {relativeTime(asset.createdAt)}
                  </div>
                </div>
                <span class="shrink-0 text-xs text-app-subtle tabular-nums">
                  {formatBytes(asset.sizeBytes)}
                </span>
              </div>
            {/each}
          </div>
        {/if}
      </div>
    </div>

    {#if summary.failedJobs > 0}
      <a
        href="/queue"
        class="mt-6 flex items-center gap-3 rounded-2xl border border-app-danger/30 bg-app-danger/10 p-4 text-sm text-app-danger hover:bg-app-danger/15"
      >
        <AlertTriangle size={18} />
        {summary.failedJobs} job{summary.failedJobs === 1 ? "" : "s"} need attention.
      </a>
    {/if}
  {/if}
</section>
