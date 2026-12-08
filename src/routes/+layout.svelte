<script lang="ts">
  import "../app.css";
  import { onMount } from "svelte";
  import { page } from "$app/stores";
  import {
    Activity,
    Cpu,
    Gauge,
    LayoutDashboard,
    Library,
    ListTodo,
    Plus,
    Settings,
    Wrench
  } from "lucide-svelte";
  import OnboardingModal from "$lib/components/OnboardingModal.svelte";
  import { getSettings } from "$lib/api/commands";
  import { onJobFinished } from "$lib/api/events";

  let onboarding: OnboardingModal;
  let cpuSafeMode = true;
  let activeJobs = 0;

  const navigation = [
    { href: "/", label: "Dashboard", icon: LayoutDashboard },
    { href: "/new-job", label: "New Job", icon: Plus },
    { href: "/library", label: "Library", icon: Library },
    { href: "/queue", label: "Queue", icon: ListTodo },
    { href: "/tools", label: "Tools", icon: Gauge },
    { href: "/repair", label: "Repair Center", icon: Wrench },
    { href: "/settings", label: "Settings", icon: Settings }
  ];

  function isActive(href: string, pathname: string): boolean {
    return href === "/" ? pathname === "/" : pathname.startsWith(href);
  }

  onMount(() => {
    void onboarding.checkOnboarding();
    getSettings()
      .then((settings) => (cpuSafeMode = settings.cpuSafeMode))
      .catch(() => (cpuSafeMode = true));

    let unlisten: (() => void) | undefined;
    onJobFinished(() => {
      activeJobs = Math.max(0, activeJobs - 1);
    }).then((fn) => (unlisten = fn));

    return () => unlisten?.();
  });
</script>

<svelte:head>
  <title>ClipForge Studio</title>
</svelte:head>

<div class="min-h-screen bg-app-bg text-app-text">
  <a
    href="#main-content"
    class="fixed left-4 top-4 z-[100] -translate-y-24 rounded-xl bg-app-primary px-4 py-2 text-sm font-bold text-white transition focus:translate-y-0"
  >
    Skip to content
  </a>

  <aside class="fixed inset-y-0 left-0 z-30 flex w-72 flex-col border-r border-app-border bg-app-panel">
    <div class="border-b border-app-border px-6 py-6">
      <div class="flex items-center gap-3">
        <div
          class="grid h-11 w-11 place-items-center rounded-2xl bg-app-primary text-white shadow-lg shadow-app-primary/25"
        >
          <Activity size={22} />
        </div>
        <div>
          <div class="font-bold">ClipForge Studio</div>
          <div class="mt-0.5 text-xs text-app-muted">Local creator utility</div>
        </div>
      </div>
    </div>

    <nav class="flex-1 space-y-1 overflow-y-auto p-4" aria-label="Primary navigation">
      {#each navigation as item}
        {@const active = isActive(item.href, $page.url.pathname)}
        <a
          href={item.href}
          aria-current={active ? "page" : undefined}
          class={`flex items-center gap-3 rounded-xl px-4 py-3 text-sm font-semibold transition ${
            active
              ? "bg-app-primary/15 text-app-text shadow-[inset_3px_0_0_0_#7C5CFF]"
              : "text-app-subtle hover:bg-app-raised hover:text-app-text"
          }`}
        >
          <svelte:component this={item.icon} size={18} />
          {item.label}
        </a>
      {/each}
    </nav>

    <div class="border-t border-app-border p-4">
      <div
        class={`rounded-2xl border p-4 ${
          cpuSafeMode
            ? "border-app-success/30 bg-app-success/10"
            : "border-app-warning/30 bg-app-warning/10"
        }`}
      >
        <div class="flex items-center gap-2">
          <Cpu size={17} class={cpuSafeMode ? "text-app-success" : "text-app-warning"} />
          <span class="text-sm font-bold">
            {cpuSafeMode ? "CPU-Safe enabled" : "CPU-Safe disabled"}
          </span>
        </div>
        <p class="mb-0 mt-2 text-xs leading-5 text-app-subtle">
          {cpuSafeMode
            ? "One heavy media task runs at a time."
            : "Higher load may affect 8GB systems."}
        </p>
      </div>
    </div>
  </aside>

  <main id="main-content" class="min-h-screen pl-72" tabindex="-1">
    <slot />
  </main>

  <OnboardingModal bind:this={onboarding} />
</div>
