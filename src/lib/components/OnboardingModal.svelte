<script lang="ts">
  import { Check, Cpu, HardDrive, ShieldCheck } from "lucide-svelte";
  import { completeOnboarding, getOnboardingState } from "$lib/api/commands";

  let visible = false;
  let loading = true;
  let saving = false;
  let rightsAccepted = false;
  let error = "";

  export async function checkOnboarding() {
    loading = true;
    try {
      const state = await getOnboardingState();
      visible = !state.completed;
    } catch {
      error = "Could not read first-run state.";
      visible = true;
    } finally {
      loading = false;
    }
  }

  async function finish() {
    if (!rightsAccepted) return;
    saving = true;
    error = "";
    try {
      await completeOnboarding();
      visible = false;
    } catch {
      error = "Could not save onboarding state.";
    } finally {
      saving = false;
    }
  }

  const cards = [
    {
      icon: Cpu,
      tone: "text-app-primary",
      title: "CPU-Safe defaults",
      body: "Heavy media work runs one job at a time, tuned for 8GB laptops without a GPU."
    },
    {
      icon: HardDrive,
      tone: "text-app-success",
      title: "Local-first",
      body: "Jobs, assets, settings and diagnostics stay on this PC. No accounts, no cloud."
    },
    {
      icon: ShieldCheck,
      tone: "text-app-warning",
      title: "Rights-aware",
      body: "Every URL workflow needs your confirmation that processing is permitted."
    }
  ];
</script>

{#if visible && !loading}
  <div class="fixed inset-0 z-50 grid place-items-center overflow-y-auto bg-black/80 p-5 backdrop-blur-sm">
    <section
      class="w-full max-w-3xl rounded-[2rem] border border-app-border bg-app-panel p-8 shadow-glow"
      role="dialog"
      aria-modal="true"
      aria-labelledby="onboarding-title"
    >
      <p class="eyebrow">ClipForge Studio</p>
      <h1 id="onboarding-title" class="m-0 text-3xl font-bold tracking-tight">
        Local creator tools, with clear limits
      </h1>
      <p class="mt-3 max-w-2xl text-sm leading-6 text-app-subtle">
        ClipForge processes supported public or local media on this computer. It does not bypass
        DRM, login, private access, paid access, cookies, or platform restrictions.
      </p>

      <div class="mt-6 grid gap-3 md:grid-cols-3">
        {#each cards as card}
          <div class="rounded-2xl border border-app-border bg-app-bg/70 p-5">
            <svelte:component this={card.icon} class={card.tone} size={23} />
            <h2 class="mb-0 mt-3 text-base font-bold">{card.title}</h2>
            <p class="mb-0 mt-2 text-xs leading-5 text-app-subtle">{card.body}</p>
          </div>
        {/each}
      </div>

      <label
        class="mt-6 flex cursor-pointer gap-3 rounded-2xl border border-app-border bg-app-bg/70 p-4 text-sm leading-6"
      >
        <input type="checkbox" class="mt-1 h-4 w-4 accent-app-primary" bind:checked={rightsAccepted} />
        <span>
          I understand that I must own the content, have permission, or otherwise be allowed to
          download and process it.
        </span>
      </label>

      {#if error}
        <p class="mt-4 text-sm text-app-danger" role="alert">{error}</p>
      {/if}

      <button
        type="button"
        class="btn-primary mt-6 px-5 py-3"
        disabled={!rightsAccepted || saving}
        on:click={finish}
      >
        <Check size={17} />
        {saving ? "Saving..." : "Continue to ClipForge"}
      </button>
    </section>
  </div>
{/if}
