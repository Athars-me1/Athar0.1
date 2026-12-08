<script lang="ts">
  export let status: string;

  const styles: Record<string, string> = {
    completed: "bg-app-success/15 text-app-success",
    running: "bg-app-primary/15 text-app-primary",
    queued: "bg-app-warning/15 text-app-warning",
    blocked: "bg-app-raised text-app-subtle",
    failed: "bg-app-danger/15 text-app-danger",
    cancelled: "bg-app-raised text-app-muted",
    interrupted: "bg-app-warning/15 text-app-warning",
    ok: "bg-app-success/15 text-app-success",
    unverified: "bg-app-warning/15 text-app-warning",
    missing: "bg-app-danger/15 text-app-danger",
    corrupt: "bg-app-danger/15 text-app-danger",
    public: "bg-app-success/15 text-app-success",
    local: "bg-app-primary/15 text-app-primary"
  };
</script>

<span class={`chip ${styles[status] ?? "bg-app-danger/15 text-app-danger"}`}>
  {status.replaceAll("_", " ")}
</span>
