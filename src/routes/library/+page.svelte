<script lang="ts">
  import { onMount } from "svelte";
  import { ExternalLink, FileAudio, FileJson, FileVideo, FolderOpen, Search } from "lucide-svelte";
  import { errorText, listAssets, openAsset, revealAsset } from "$lib/api/commands";
  import { onJobFinished } from "$lib/api/events";
  import type { AssetRecord } from "$lib/api/contracts";
  import { basename, formatBytes, formatDuration, humanise, relativeTime } from "$lib/format";
  import Notice from "$lib/components/Notice.svelte";
  import PageHeader from "$lib/components/PageHeader.svelte";
  import EmptyState from "$lib/components/EmptyState.svelte";

  let assets: AssetRecord[] = [];
  let loading = true;
  let error = "";
  let query = "";
  let typeFilter = "all";

  async function refresh() {
    try {
      assets = await listAssets(300);
      error = "";
    } catch (caught) {
      error = errorText(caught, "Could not load assets.");
    } finally {
      loading = false;
    }
  }

  onMount(() => {
    void refresh();
    let unlisten: (() => void) | undefined;
    onJobFinished(() => void refresh()).then((fn) => (unlisten = fn));
    return () => unlisten?.();
  });

  async function act(fn: (id: string) => Promise<void>, id: string) {
    try {
      await fn(id);
    } catch (caught) {
      error = errorText(caught, "Could not open this asset.");
    }
  }

  function iconFor(asset: AssetRecord) {
    if (asset.assetType === "creator_pack") return FolderOpen;
    if (asset.assetType.includes("video")) return FileVideo;
    if (asset.assetType.includes("metadata")) return FileJson;
    return FileAudio;
  }

  $: types = ["all", ...new Set(assets.map((a) => a.assetType))];
  $: visible = assets.filter((asset) => {
    const matchesType = typeFilter === "all" || asset.assetType === typeFilter;
    const q = query.trim().toLowerCase();
    const matchesQuery =
      !q ||
      asset.path.toLowerCase().includes(q) ||
      (asset.sourceTitle ?? "").toLowerCase().includes(q);
    return matchesType && matchesQuery;
  });
</script>

<section class="mx-auto max-w-6xl px-8 py-10">
  <PageHeader
    eyebrow="Library"
    title="Creator asset library"
    subtitle="Downloaded videos, extracted audio, separated stems, metadata, and packs."
  />

  <Notice kind="error" message={error} />

  <div class="mt-8 flex flex-wrap items-center gap-3">
    <div class="relative min-w-[18rem] flex-1">
      <Search size={16} class="pointer-events-none absolute left-4 top-1/2 -translate-y-1/2 text-app-muted" />
      <input class="field pl-11" placeholder="Search by file or source title" bind:value={query} />
    </div>
    <select class="field w-auto" bind:value={typeFilter}>
      {#each types as type}
        <option value={type}>{type === "all" ? "All types" : humanise(type)}</option>
      {/each}
    </select>
    <span class="text-sm text-app-muted tabular-nums">{visible.length} of {assets.length}</span>
  </div>

  <div class="card mt-5 rounded-3xl p-5">
    {#if loading}
      <div class="grid gap-4 md:grid-cols-2">
        {#each Array(4) as _}<div class="skeleton h-40 rounded-2xl"></div>{/each}
      </div>
    {:else if visible.length === 0}
      <EmptyState
        title={assets.length === 0 ? "No assets yet" : "Nothing matches that filter"}
        hint={assets.length === 0 ? "Finished jobs drop their outputs here." : "Try a different search or type."}
      >
        {#if assets.length === 0}<a href="/new-job" class="btn-primary">Create a job</a>{/if}
      </EmptyState>
    {:else}
      <div class="grid gap-4 md:grid-cols-2">
        {#each visible as asset (asset.id)}
          {@const Icon = iconFor(asset)}
          <div class="rounded-2xl border border-app-border bg-app-bg/70 p-5 transition hover:border-app-primary/40">
            <div class="mb-3 flex items-start gap-3">
              <div class="grid h-10 w-10 shrink-0 place-items-center rounded-xl bg-app-primary/15 text-app-primary">
                <Icon size={20} />
              </div>
              <div class="min-w-0 flex-1">
                <div class="mb-2 flex items-center justify-between gap-3">
                  <span class="chip bg-app-primary/15 text-app-primary">{humanise(asset.assetType)}</span>
                  <span class="text-xs text-app-muted tabular-nums">{formatBytes(asset.sizeBytes)}</span>
                </div>
                <p class="m-0 truncate font-bold">{basename(asset.path)}</p>
                <p class="m-0 mt-1 truncate text-xs text-app-subtle">
                  {asset.sourceTitle ?? "Untitled source"} · {formatDuration(asset.durationMs)} ·
                  {relativeTime(asset.createdAt)}
                </p>
              </div>
            </div>
            <div class="flex gap-2">
              <button type="button" class="btn-primary px-3 py-2 text-xs" on:click={() => act(openAsset, asset.id)}>
                <ExternalLink size={14} />Open
              </button>
              <button type="button" class="btn-ghost px-3 py-2 text-xs" on:click={() => act(revealAsset, asset.id)}>
                <FolderOpen size={14} />Reveal
              </button>
            </div>
          </div>
        {/each}
      </div>
    {/if}
  </div>
</section>
