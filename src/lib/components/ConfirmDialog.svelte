<script lang="ts">
  import { AlertTriangle, X } from "lucide-svelte";

  export let open = false;
  export let title = "Confirm action";
  export let message = "";
  export let confirmLabel = "Confirm";
  export let cancelLabel = "Cancel";
  export let destructive = false;
  export let onConfirm: () => void = () => {};
  export let onCancel: () => void = () => {};

  function close() {
    open = false;
    onCancel();
  }

  function confirm() {
    open = false;
    onConfirm();
  }

  function handleKeydown(event: KeyboardEvent) {
    if (open && event.key === "Escape") {
      event.preventDefault();
      close();
    }
  }
</script>

<svelte:window on:keydown={handleKeydown} />

{#if open}
  <div
    class="fixed inset-0 z-50 grid place-items-center bg-black/70 p-5 backdrop-blur-sm"
    role="presentation"
    on:click={close}
  >
    <div
      class="w-full max-w-md rounded-3xl border border-app-border bg-app-panel p-6 shadow-2xl"
      role="alertdialog"
      aria-modal="true"
      aria-labelledby="confirm-title"
      aria-describedby="confirm-description"
      on:click|stopPropagation
    >
      <div class="flex items-start justify-between gap-4">
        <div class="flex gap-3">
          <div
            class={`grid h-10 w-10 shrink-0 place-items-center rounded-xl ${
              destructive ? "bg-app-danger/15 text-app-danger" : "bg-app-warning/15 text-app-warning"
            }`}
          >
            <AlertTriangle size={20} />
          </div>
          <div>
            <h2 id="confirm-title" class="m-0 text-xl font-bold">{title}</h2>
            <p id="confirm-description" class="mb-0 mt-2 text-sm leading-6 text-app-subtle">
              {message}
            </p>
          </div>
        </div>
        <button
          type="button"
          class="rounded-lg p-2 text-app-muted hover:bg-app-raised hover:text-app-text"
          aria-label="Close dialog"
          on:click={close}
        >
          <X size={17} />
        </button>
      </div>

      <div class="mt-6 flex justify-end gap-3">
        <button type="button" class="btn-ghost" on:click={close}>{cancelLabel}</button>
        <button
          type="button"
          class={destructive ? "btn bg-app-danger text-white hover:bg-app-danger/90" : "btn-primary"}
          on:click={confirm}
        >
          {confirmLabel}
        </button>
      </div>
    </div>
  </div>
{/if}
