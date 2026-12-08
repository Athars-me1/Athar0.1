<script lang="ts">
  import { onMount } from "svelte";
  import { AlertTriangle, Check, Clock, LoaderCircle, Lock, RefreshCw, X } from "lucide-svelte";
  import ConfirmDialog from "$lib/components/ConfirmDialog.svelte";
  import Notice from "$lib/components/Notice.svelte";
  import PageHeader from "$lib/components/PageHeader.svelte";
  import EmptyState from "$lib/components/EmptyState.svelte";
  import StatusChip from "$lib/components/StatusChip.svelte";
  import { cancelJob, errorText, listJobs, retryJob } from "$lib/api/commands";
  import { onJobFinished, onJobProgress } from "$lib/api/events";
  import type { JobProgressEvent, JobRecord } from "$lib/api/contracts";
  import { humanise, relativeTime } from "$lib/format";

  let jobs: JobRecord[] = [];
  let loading = true;
  let actionJobId = "";
  let pageError = "";
  let confirmOpen = false;
  let pendingCancelJobId = "";
  let filter: "all" | "active" | "done" | "failed" = "all";

  async function refresh() {
    try {
      jobs = await listJobs(300);
      pageError = "";
    } catch (caught) {
      pageError = errorText(caught, "Could not load the job queue.");
    } finally {
      loading = false;
    }
  }

  async function retry(jobId: string) {
    actionJobId = jobId;
    try {
      await retryJob(jobId);
      await refresh();
    } catch (caught) {
      pageError = errorText(caught, "Could not retry this job.");
    } finally {
      actionJobId = "";
    }
  }

  async function cancel(jobId: string) {
    actionJobId = jobId;
    try {
      await cancelJob(jobId);
      await refresh();
    } catch (caught) {
      pageError = errorText(caught, "Could not cancel this job.");
    } finally {
      actionJobId = "";
    }
  }

  function requestCancel(jobId: string) {
    pendingCancelJobId = jobId;
    confirmOpen = true;
  }

  async function confirmCancel() {
    const jobId = pendingCancelJobId;
    pendingCancelJobId = "";
    await cancel(jobId);
  }

  const canRetry = (s: string) => ["failed", "cancelled", "interrupted"].includes(s);
  const canCancel = (s: string) => ["queued", "running", "blocked"].includes(s);

  function iconFor(status: string) {
    if (status === "completed") return Check;
    if (status === "failed") return AlertTriangle;
    if (status === "running") return LoaderCircle;
    if (status === "blocked") return Lock;
    return Clock;
  }

  function applyProgress(event: JobProgressEvent) {
    jobs = jobs.map((job) =>
      job.id === event.jobId
        ? { ...job, status: event.status, stageText: event.stage, progress: event.progress }
        : job
    );
  }

  onMount(() => {
    void refresh();
    const cleanups: Array<() => void> = [];
    onJobProgress(applyProgress).then((fn) => cleanups.push(fn));
    onJobFinished(() => void refresh()).then((fn) => cleanups.push(fn));
    const poll = window.setInterval(refresh, 6000);
    return () => {
      cleanups.forEach((fn) => fn());
      window.clearInterval(poll);
    };
  });

  $: visible = jobs.filter((job) => {
    if (filter === "active") return ["blocked", "queued", "running"].includes(job.status);
    if (filter === "done") return job.status === "completed";
    if (filter === "failed") return ["failed", "cancelled", "interrupted"].includes(job.status);
    return true;
  });
</script>

<section class="mx-auto max-w-6xl px-8 py-10">
  <PageHeader eyebrow="Queue" title="Job queue" subtitle="Persistent workflows with retry and cancellation.">
    <button type="button" class="btn-ghost" on:click={refresh}><RefreshCw size={16} />Refresh</button>
  </PageHeader>

  <Notice kind="error" message={pageError} />

  <div class="mt-8 flex gap-2">
    {#each [["all", "All"], ["active", "Active"], ["done", "Completed"], ["failed", "Needs attention"]] as [key, label]}
      <button
        type="button"
        class={`rounded-full px-4 py-1.5 text-xs font-bold transition ${
          filter === key ? "bg-app-primary text-white" : "bg-app-raised text-app-subtle hover:text-app-text"
        }`}
        on:click={() => (filter = key as typeof filter)}
      >
        {label}
      </button>
    {/each}
  </div>

  <div class="card mt-4 rounded-3xl p-5">
    {#if loading}
      <div class="space-y-3">{#each Array(3) as _}<div class="skeleton h-24 rounded-2xl"></div>{/each}</div>
    {:else if visible.length === 0}
      <EmptyState title="No jobs here" hint="Queued and finished jobs show up in this list." />
    {:else}
      <div class="space-y-3">
        {#each visible as job (job.id)}
          {@const StatusIcon = iconFor(job.status)}
          <div class="rounded-2xl border border-app-border bg-app-bg/70 p-4">
            <div class="flex items-start justify-between gap-5">
              <div class="flex min-w-0 flex-1 gap-3">
                <div class={`mt-0.5 ${job.status === "running" ? "text-app-primary" : "text-app-subtle"}`}>
                  <StatusIcon size={19} class={job.status === "running" ? "animate-spin" : ""} />
                </div>
                <div class="min-w-0 flex-1">
                  <div class="flex flex-wrap items-center gap-2">
                    <span class="font-bold">{humanise(job.jobType)}</span>
                    <StatusChip status={job.status} />
                    <span class="text-xs text-app-muted">{relativeTime(job.createdAt)}</span>
                  </div>
                  <p class="m-0 mt-1 truncate text-sm text-app-subtle">
                    {job.sourceTitle ?? "Untitled source"} · {job.stageText ?? "Waiting"}
                  </p>
                  {#if job.errorMessage}
                    <div class="mt-3 rounded-xl border border-app-danger/30 bg-app-danger/10 p-3">
                      <p class="m-0 text-sm text-app-danger">{job.errorMessage}</p>
                      {#if job.errorCode}<p class="m-0 mt-1 text-xs text-app-muted">{job.errorCode}</p>{/if}
                    </div>
                  {/if}
                </div>
              </div>

              <div class="w-44 shrink-0">
                <div class="mb-1 text-right text-xs text-app-subtle tabular-nums">{Math.round(job.progress)}%</div>
                <div class="h-2 overflow-hidden rounded-full bg-app-raised">
                  <div
                    class={`h-full rounded-full transition-all ${
                      job.status === "failed" ? "bg-app-danger" : job.status === "completed" ? "bg-app-success" : "bg-app-primary"
                    }`}
                    style={`width:${Math.max(0, Math.min(100, job.progress))}%`}
                  ></div>
                </div>
                {#if canCancel(job.status)}
                  <button type="button" class="btn-danger mt-3 w-full px-3 py-2 text-xs" on:click={() => requestCancel(job.id)} disabled={actionJobId === job.id}>
                    <X size={14} />Cancel
                  </button>
                {/if}
                {#if canRetry(job.status)}
                  <button type="button" class="btn-ghost mt-3 w-full px-3 py-2 text-xs" on:click={() => retry(job.id)} disabled={actionJobId === job.id}>
                    <RefreshCw size={14} />Retry
                  </button>
                {/if}
              </div>
            </div>
          </div>
        {/each}
      </div>
    {/if}
  </div>
</section>

<ConfirmDialog
  bind:open={confirmOpen}
  title="Cancel this job?"
  message="The running process and any blocked dependent jobs will be cancelled. Partial temporary files may be retained for diagnostics."
  confirmLabel="Cancel job"
  destructive={true}
  onConfirm={confirmCancel}
  onCancel={() => (pendingCancelJobId = "")}
/>
