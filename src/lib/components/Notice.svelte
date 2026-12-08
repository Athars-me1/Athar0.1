<script lang="ts">
  import { AlertTriangle, CheckCircle2, Info, XCircle } from "lucide-svelte";

  export let kind: "success" | "error" | "warning" | "info" = "info";
  export let message = "";

  const styles = {
    success: "border-app-success/40 bg-app-success/10 text-app-success",
    error: "border-app-danger/40 bg-app-danger/10 text-app-danger",
    warning: "border-app-warning/40 bg-app-warning/10 text-app-warning",
    info: "border-app-primary/40 bg-app-primary/10 text-app-primary"
  };

  const icons = { success: CheckCircle2, error: XCircle, warning: AlertTriangle, info: Info };
</script>

{#if message}
  <div
    class={`mt-6 flex items-start gap-3 rounded-2xl border p-4 text-sm ${styles[kind]}`}
    role={kind === "error" ? "alert" : "status"}
  >
    <svelte:component this={icons[kind]} size={18} class="mt-0.5 shrink-0" />
    <div class="min-w-0 flex-1 break-words"><slot>{message}</slot></div>
  </div>
{/if}
