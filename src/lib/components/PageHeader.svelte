<script lang="ts">
  export let eyebrow: string;
  export let title: string;
  export let subtitle = "";
</script>

<div class="flex items-start justify-between gap-6">
  <div class="min-w-0">
    <p class="eyebrow">{eyebrow}</p>
    <h1 class="m-0 text-4xl font-bold tracking-tight">{title}</h1>
    {#if subtitle}
      <p class="mt-3 max-w-2xl text-app-subtle">{subtitle}</p>
    {/if}
  </div>
  <div class="flex shrink-0 gap-3"><slot /></div>
</div>
