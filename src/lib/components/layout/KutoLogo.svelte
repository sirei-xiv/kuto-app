<script lang="ts">
  let { compact = false }: { compact?: boolean } = $props();
</script>

<div class="flex items-center gap-2.5 select-none">
  <svg
    class="h-7 w-7 shrink-0 text-zinc-100"
    viewBox="0 0 120 120"
    fill="none"
    aria-hidden="true"
  >
    <path
      d="M20 12H32V35C32 39 29 40 26 41C23 42 22 44 22 48V72C22 76 23 78 26 79C29 80 32 81 32 85V108H20C16.5 108 14 105.5 14 102V18C14 14.5 16.5 12 20 12Z"
      fill="currentColor"
    />
    <path
      d="M36 12H38C41.5 12 44 14.5 44 18V102C44 105.5 41.5 108 38 108H36V82C36 78 34 77 31 76C28.5 75.2 27.5 74 27.5 71V49C27.5 46 28.5 44.8 31 44C34 43 36 42 36 38V12Z"
      fill="currentColor"
    />
    <path
      d="M74 12H101C105.5 12 107.8 17.4 104.6 20.6L49 76V37L74 12Z"
      fill="#00D1B2"
    />
    <path
      d="M74 12L49 37H69C71.8 37 74 34.8 74 32V12Z"
      fill="#00D8FF"
    />
    <path
      d="M74 71L80 69C82.5 68.5 85 69.5 87 71.5L98 82.5C100 84.5 100.5 87 99.5 89.5L96 95L72 73Z"
      fill="#00D1B2"
    />
    <path
      d="M68 64L78 74L76.5 76.5C75.5 78.5 76 80.5 77.5 82L85.5 90C87 91.5 89.5 92 91.5 91L94.5 89.5L104.5 99.5C107.2 102.2 105.3 108 101.5 108H81C77.5 108 74.5 106.5 72 104L51 81L68 64Z"
      fill="currentColor"
    />
  </svg>

  {#if !compact}
    <div class="flex flex-col leading-none">
      <span class="text-base font-semibold tracking-tight text-zinc-100">Kuto</span>
      <span class="text-[10px] font-mono text-zinc-500">by Katorz Lab</span>
    </div>
  {/if}
</div>
