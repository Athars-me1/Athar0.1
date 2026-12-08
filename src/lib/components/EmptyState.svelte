<script lang="ts">
  export let title: string;
  export let hint = "";
</script>

<div class="grid place-items-center p-12 text-center">
  <div class="relative mb-5 h-16 w-16">
    <div class="absolute inset-0 rounded-2xl border border-app-border bg-app-raised"></div>
    <div class="absolute inset-3 rounded-xl border border-dashed border-app-primary/50"></div>
    <div class="absolute left-1/2 top-1/2 h-2 w-2 -translate-x-1/2 -translate-y-1/2 rounded-full bg-app-primary"></div>
  </div>
  <div class="font-bold">{title}</div>
  {#if hint}<p class="mt-1 max-w-sm text-sm text-app-subtle">{hint}</p>{/if}
  <div class="mt-4"><slot /></div>
</div>
